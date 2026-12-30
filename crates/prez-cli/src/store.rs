// PREZ: token-saving output compression for AI coding agents.
// Copyright (c) 2026 Hadi Sarhangi Fard
// GitHub: https://github.com/Hadifard · LinkedIn: https://www.linkedin.com/in/hadi-sarhangi-fard-mech-eng
// Project: https://github.com/Hadifard/prez-ai · SPDX-License-Identifier: MIT

//! Local storage: full outputs (content-addressed) and savings stats.
//! Everything stays on this machine.

use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::fs::{self, OpenOptions};
use std::io::{BufRead, BufReader, Write};
use std::time::{SystemTime, UNIX_EPOCH};

pub use prez_core::settings::home;

/// Save `content` and return its id.
pub fn save_blob(content: &str) -> std::io::Result<String> {
    let id = format!("{:016x}", fnv1a(content.as_bytes()))[..12].to_string();
    let dir = home().join("blobs");
    fs::create_dir_all(&dir)?;
    let path = dir.join(format!("{id}.txt"));
    if !path.exists() {
        fs::write(path, content)?;
    }
    Ok(id)
}

pub fn load_blob(id: &str) -> std::io::Result<String> {
    if id.is_empty() || !id.chars().all(|c| c.is_ascii_hexdigit()) {
        return Err(std::io::Error::new(std::io::ErrorKind::InvalidInput, "invalid id"));
    }
    fs::read_to_string(home().join("blobs").join(format!("{id}.txt")))
}

#[derive(Serialize, Deserialize)]
pub struct Record {
    pub ts: u64,
    pub cmd: String,
    pub before: usize,
    pub after: usize,
    /// Milliseconds since the epoch (newer records only).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ts_ms: Option<u64>,
    /// "hook", "run" or "compress".
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub source: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub project: String,
    /// The agent whose tool produced the output, when not Claude Code ("codex", "copilot", "antigravity").
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub agent: String,
    /// The account the agent was signed in with (e-mail, login, "API key …1a2b"), when known.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub account: String,
    /// Tokens saved per compression stage.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub stages: BTreeMap<String, usize>,
}

pub struct Extra<'a> {
    pub source: &'a str,
    pub project: &'a str,
    pub stages: &'a [(&'static str, usize)],
}

pub fn record(cmd: &str, before: usize, after: usize, extra: Extra) {
    record_as("", cmd, before, after, extra)
}

pub fn record_as(agent: &str, cmd: &str, before: usize, after: usize, extra: Extra) {
    let now = SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default();
    let mut stages = BTreeMap::new();
    for (name, n) in extra.stages {
        *stages.entry(name.to_string()).or_insert(0) += n;
    }
    let rec = Record {
        ts: now.as_secs(),
        cmd: cmd.to_string(),
        before,
        after,
        ts_ms: Some(now.as_millis() as u64),
        source: extra.source.to_string(),
        project: extra.project.to_string(),
        agent: agent.to_string(),
        account: account_of(agent, extra.source),
        stages,
    };
    let dir = home();
    if fs::create_dir_all(&dir).is_err() {
        return;
    }
    if let (Ok(mut f), Ok(line)) = (
        OpenOptions::new().create(true).append(true).open(dir.join("stats.jsonl")),
        serde_json::to_string(&rec),
    ) {
        // Line and line end go out in a single write: hooks of parallel sessions append at the same
        // moment, and two writes let their lines run into each other.
        let _ = f.write_all(format!("{line}\n").as_bytes());
    }
}

/// `prez run` and `prez compress` can be called by any agent or by hand; only Claude Code marks its commands.
fn account_of(agent: &str, source: &str) -> String {
    if agent.is_empty() && matches!(source, "run" | "compress") && std::env::var_os("CLAUDECODE").is_none() {
        return String::new();
    }
    prez_core::account::current(agent).name
}

pub fn records() -> Vec<Record> {
    let Ok(f) = fs::File::open(home().join("stats.jsonl")) else {
        return Vec::new();
    };
    BufReader::new(f)
        .lines()
        .map_while(Result::ok)
        // Before 0.2.8 two events could end up on one line.
        .flat_map(|l| serde_json::Deserializer::from_str(&l).into_iter().map_while(Result::ok).collect::<Vec<_>>())
        .collect()
}

pub fn fnv1a(bytes: &[u8]) -> u64 {
    let mut h: u64 = 0xcbf29ce484222325;
    for b in bytes {
        h ^= *b as u64;
        h = h.wrapping_mul(0x100000001b3);
    }
    h
}

/// Outputs already shown in a Claude session, by content key → blob id, so a
/// repeat of the very same output can be replaced by a short note.
fn seen_path(session: &str) -> Option<std::path::PathBuf> {
    let clean: String = session.chars().filter(|c| c.is_ascii_alphanumeric() || *c == '-').take(80).collect();
    (!clean.is_empty()).then(|| home().join("seen").join(format!("{clean}.txt")))
}

pub fn seen(session: &str, key: u64) -> Option<String> {
    let text = fs::read_to_string(seen_path(session)?).ok()?;
    let k = format!("{key:016x} ");
    text.lines().find_map(|l| l.strip_prefix(&k).map(str::to_string))
}

pub fn remember(session: &str, key: u64, id: &str) {
    let Some(path) = seen_path(session) else { return };
    let Some(dir) = path.parent() else { return };
    if fs::create_dir_all(dir).is_err() {
        return;
    }
    if key % 64 == 0 {
        // Now and then, forget sessions untouched for three days.
        if let Ok(rd) = fs::read_dir(dir) {
            for e in rd.flatten() {
                let old = e.metadata().and_then(|m| m.modified()).ok().and_then(|t| t.elapsed().ok()).is_some_and(|d| d.as_secs() > 3 * 86400);
                if old {
                    let _ = fs::remove_file(e.path());
                }
            }
        }
    }
    if let Ok(mut f) = OpenOptions::new().create(true).append(true).open(path) {
        let _ = writeln!(f, "{key:016x} {id}");
    }
}
