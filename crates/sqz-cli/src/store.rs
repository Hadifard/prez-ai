//! Local storage: full outputs (content-addressed) and savings stats.
//! Everything stays on this machine.

use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::fs::{self, OpenOptions};
use std::io::{BufRead, BufReader, Write};
use std::path::PathBuf;
use std::time::{SystemTime, UNIX_EPOCH};

pub fn home() -> PathBuf {
    if let Some(dir) = std::env::var_os("SQZ_HOME") {
        return PathBuf::from(dir);
    }
    // On Windows: %USERPROFILE%\.sqz (like ~/.cargo). Not %LOCALAPPDATA%, which
    // packaged apps (such as the Claude desktop app) redirect to a private copy.
    if cfg!(windows) {
        if let Some(dir) = std::env::var_os("USERPROFILE") {
            return PathBuf::from(dir).join(".sqz");
        }
    }
    if let Some(dir) = std::env::var_os("XDG_DATA_HOME") {
        return PathBuf::from(dir).join("sqz");
    }
    let home = std::env::var_os("HOME").or_else(|| std::env::var_os("USERPROFILE")).unwrap_or_default();
    PathBuf::from(home).join(".local").join("share").join("sqz")
}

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
        let _ = writeln!(f, "{line}");
    }
}

pub fn records() -> Vec<Record> {
    let Ok(f) = fs::File::open(home().join("stats.jsonl")) else {
        return Vec::new();
    };
    BufReader::new(f)
        .lines()
        .map_while(Result::ok)
        .filter_map(|l| serde_json::from_str(&l).ok())
        .collect()
}

fn fnv1a(bytes: &[u8]) -> u64 {
    let mut h: u64 = 0xcbf29ce484222325;
    for b in bytes {
        h ^= *b as u64;
        h = h.wrapping_mul(0x100000001b3);
    }
    h
}
