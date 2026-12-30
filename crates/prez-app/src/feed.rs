// PREZ: token-saving output compression for AI coding agents.
// Copyright (c) 2026 Hadi Sarhangi Fard
// GitHub: https://github.com/Hadifard · LinkedIn: https://www.linkedin.com/in/hadi-sarhangi-fard-mech-eng
// Project: https://github.com/Hadifard/prez-ai · SPDX-License-Identifier: MIT

//! Live data for the window.
//!
//! Three sources, all followed like `tail -f`:
//! - prez's own `stats.jsonl`: every compression (before/after tokens, stages).
//! - Claude Code's session logs (`~/.claude/projects/**/*.jsonl`): the real
//!   token usage of every model response (input, output, cache read/write).
//! - prez's `accounts.jsonl`: which account each Claude session uses.
//!
//! Everything is read-only and local.

use serde_json::{json, Value};
use std::collections::HashMap;
use std::fs::{self, File};
use std::io::{Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

/// How far back LLM usage is read at start: the longest range of the page (Claude Code itself keeps
/// about 30 days of logs by default).
const HISTORY: Duration = Duration::from_secs(366 * 24 * 3600);
/// At start the logs are read in parts of about this long, the newest first, so the page fills early.
const LOAD_STEP: Duration = Duration::from_millis(1500);

use prez_core::account;
use prez_core::settings::claude_dir;
pub use prez_core::settings::home as prez_home;

/// Follows one append-only file.
struct Tail {
    path: PathBuf,
    offset: u64,
    rest: Vec<u8>,
}

impl Tail {
    fn new(path: PathBuf) -> Self {
        Self { path, offset: 0, rest: Vec::new() }
    }

    /// New complete lines since the last call.
    fn lines(&mut self) -> Vec<String> {
        let mut out = Vec::new();
        self.each(|l| out.push(l.to_string()));
        out
    }

    /// Calls `f` for each new complete line. Logs can have hundreds of MB, so
    /// they are read piece by piece.
    fn each(&mut self, mut f: impl FnMut(&str)) {
        let Ok(mut file) = File::open(&self.path) else { return };
        let len = file.metadata().map(|m| m.len()).unwrap_or(0);
        if len < self.offset {
            // Truncated or replaced: start over.
            self.offset = 0;
            self.rest.clear();
        }
        if len == self.offset || file.seek(SeekFrom::Start(self.offset)).is_err() {
            return;
        }
        let mut piece = vec![0u8; (len - self.offset).min(1 << 20) as usize];
        while self.offset < len {
            let want = (len - self.offset).min(piece.len() as u64) as usize;
            let n = match file.read(&mut piece[..want]) {
                Ok(n) if n > 0 => n,
                _ => return,
            };
            self.offset += n as u64;
            let mut data = &piece[..n];
            while let Some(end) = data.iter().position(|b| *b == b'\n') {
                if self.rest.is_empty() {
                    f(String::from_utf8_lossy(&data[..end]).trim_end());
                } else {
                    let mut line = std::mem::take(&mut self.rest);
                    line.extend_from_slice(&data[..end]);
                    f(String::from_utf8_lossy(&line).trim_end());
                }
                data = &data[end + 1..];
            }
            self.rest.extend_from_slice(data);
        }
    }
}

pub struct Feed {
    stats: Tail,
    accounts: Tail,
    /// Folders with Claude logs: the usual ones, then those of other `CLAUDE_CONFIG_DIR`s noted by the hook.
    dirs: Vec<PathBuf>,
    usual: usize,
    /// Folders scanned before; the first scan of a folder leaves out old logs.
    scanned: std::collections::HashSet<PathBuf>,
    /// When the file with the signed-in Claude account last changed.
    login_changed: Option<SystemTime>,
    /// Each log, and whether it is in a usual folder.
    logs: HashMap<PathBuf, (Tail, bool)>,
    /// Logs left out at start because they were old; never read later either.
    skipped: std::collections::HashSet<PathBuf>,
    /// Logs still to be read at start, the newest last.
    backlog: Vec<PathBuf>,
    seen: HashMap<String, [u64; 4]>,
    last_scan: Instant,
    stage: u8,
}

impl Feed {
    pub fn new() -> Self {
        let dirs = account::usual_projects();
        Self {
            accounts: Tail::new(account::notes_path()),
            usual: dirs.len(),
            dirs,
            scanned: Default::default(),
            login_changed: None,
            stats: Tail::new(prez_home().join("stats.jsonl")),
            logs: HashMap::new(),
            skipped: Default::default(),
            backlog: Vec::new(),
            seen: HashMap::new(),
            last_scan: Instant::now() - Duration::from_secs(60),
            stage: 0,
        }
    }

    /// Call 1: prez history (fast, so the window fills at once).
    /// Then: Claude usage history, in parts (all of it can take a while).
    /// Later calls: what is new. None when nothing changed.
    pub fn poll(&mut self) -> Option<Value> {
        let stage = self.stage;
        self.stage = (stage + 1).min(2);
        let prez: Vec<Value> = self.stats.lines().iter().flat_map(|l| events(l)).collect();
        self.watch_login();
        let accounts: Vec<Value> = self.accounts.lines().iter().filter_map(|l| serde_json::from_str(l).ok()).collect();
        for dir in accounts.iter().filter_map(|a| a["dir"].as_str()).map(PathBuf::from) {
            if !self.dirs.contains(&dir) {
                self.dirs.push(dir);
            }
        }
        if stage == 0 {
            return Some(json!({"type": "init", "now": now_ms(), "prez": prez, "accounts": accounts, "claude": [], "claude_loaded": false}));
        }
        let first = stage == 1;

        if (first && self.backlog.is_empty()) || (!first && self.last_scan.elapsed() > Duration::from_secs(1)) {
            self.scan_logs();
            self.last_scan = Instant::now();
            if first {
                self.backlog = self.logs.keys().cloned().collect();
                self.backlog.sort_by_cached_key(|p| fs::metadata(p).and_then(|m| m.modified()).ok());
            }
        }
        let mut claude = Vec::new();
        let mut read = |(tail, usual): &mut (Tail, bool)| {
            tail.each(|line| {
                if let Some(mut u) = parse_usage(line) {
                    if !*usual {
                        u["x"] = json!(1); // the login in ~/.claude.json says nothing about this one
                    }
                    claude.push(u);
                }
            })
        };
        if first {
            let start = Instant::now();
            while let Some(path) = self.backlog.pop() {
                self.logs.get_mut(&path).map(&mut read);
                if start.elapsed() > LOAD_STEP {
                    break;
                }
            }
            if !self.backlog.is_empty() {
                self.stage = 1;
            }
        } else {
            self.logs.values_mut().for_each(read);
        }
        // One response is logged on several lines; keep only real changes.
        let mut fresh: HashMap<String, Value> = HashMap::new();
        for u in claude {
            let id = u["i"].as_str().unwrap_or_default().to_string();
            let v = [u["a"].as_u64().unwrap_or(0), u["o"].as_u64().unwrap_or(0), u["r"].as_u64().unwrap_or(0), u["w"].as_u64().unwrap_or(0)];
            if self.seen.get(&id) != Some(&v) {
                self.seen.insert(id.clone(), v);
                fresh.insert(id, u);
            }
        }

        if !first && prez.is_empty() && accounts.is_empty() && fresh.is_empty() {
            return None;
        }
        Some(json!({
            "type": if first { "init" } else { "delta" },
            "claude_loaded": self.backlog.is_empty(),
            "now": now_ms(),
            "prez": prez,
            "accounts": accounts,
            "claude": fresh.into_values().collect::<Vec<_>>(),
        }))
    }

    /// Note the signed-in Claude account at start and whenever it changes.
    fn watch_login(&mut self) {
        let changed = fs::metadata(account::claude_json()).and_then(|m| m.modified()).ok();
        if changed.is_some() && changed != self.login_changed {
            self.login_changed = changed;
            account::note("", &account::claude_login(), None);
        }
    }

    fn scan_logs(&mut self) {
        for (i, dir) in self.dirs.clone().into_iter().enumerate() {
            let first = self.scanned.insert(dir.clone());
            self.scan_dir(&dir, first, i < self.usual);
        }
    }

    fn scan_dir(&mut self, dir: &Path, first: bool, usual: bool) {
        let mut files = Vec::new();
        walk(dir, &mut files, 0);
        let cutoff = SystemTime::now() - HISTORY;
        for path in files {
            if self.logs.contains_key(&path) || self.skipped.contains(&path) {
                continue;
            }
            let meta = match fs::metadata(&path) {
                Ok(m) => m,
                Err(_) => continue,
            };
            if first && meta.modified().map(|t| t < cutoff).unwrap_or(true) {
                self.skipped.insert(path);
                continue;
            }
            self.logs.insert(path.clone(), (Tail::new(path), usual));
        }
    }
}

/// The events in one line. Before 0.2.8 two hooks writing at the same moment
/// could put two events on one line.
fn events(line: &str) -> Vec<Value> {
    serde_json::Deserializer::from_str(line).into_iter().map_while(Result::ok).collect()
}

fn walk(dir: &Path, out: &mut Vec<PathBuf>, depth: usize) {
    if depth > 4 {
        return;
    }
    let Ok(entries) = fs::read_dir(dir) else { return };
    for e in entries.flatten() {
        let p = e.path();
        match e.file_type() {
            Ok(t) if t.is_dir() => walk(&p, out, depth + 1),
            Ok(t) if t.is_file() && p.extension().is_some_and(|x| x == "jsonl") => out.push(p),
            _ => {}
        }
    }
}

/// One model response's usage, in a compact form for the page.
fn parse_usage(line: &str) -> Option<Value> {
    if !line.contains("\"usage\"") || !line.contains("\"assistant\"") {
        return None;
    }
    let v: Value = serde_json::from_str(line).ok()?;
    if v.get("type")?.as_str()? != "assistant" {
        return None;
    }
    let msg = v.get("message")?;
    let model = msg.get("model").and_then(Value::as_str).unwrap_or("?");
    if model.starts_with('<') {
        return None; // synthetic messages
    }
    let u = msg.get("usage")?;
    let n = |k: &str| u.get(k).and_then(Value::as_u64).unwrap_or(0);
    let (a, o, r, w) = (n("input_tokens"), n("output_tokens"), n("cache_read_input_tokens"), n("cache_creation_input_tokens"));
    if a + o + r + w == 0 {
        return None;
    }
    let id = msg.get("id").and_then(Value::as_str).or_else(|| v.get("requestId").and_then(Value::as_str))?;
    let t = v.get("timestamp").and_then(Value::as_str).and_then(parse_iso_ms).unwrap_or_else(now_ms);
    Some(json!({
        "i": id,
        "t": t,
        "m": model,
        "n": v.get("sessionId").and_then(Value::as_str).unwrap_or(""),
        "p": v.get("cwd").and_then(Value::as_str).unwrap_or(""),
        "s": v.get("isSidechain").and_then(Value::as_bool).unwrap_or(false),
        // Reasoning effort of that turn ("low", "medium", "high", …), when the log has it.
        "e": v.get("effort").or_else(|| v.get("perTurnEffort")).and_then(Value::as_str).unwrap_or(""),
        "a": a, "o": o, "r": r, "w": w,
    }))
}

/// "2026-12-21T02:28:18.986Z" -> milliseconds since the epoch.
fn parse_iso_ms(s: &str) -> Option<u64> {
    let b = s.as_bytes();
    if b.len() < 19 {
        return None;
    }
    let num = |r: std::ops::Range<usize>| s.get(r)?.parse::<i64>().ok();
    let (y, mo, d) = (num(0..4)?, num(5..7)?, num(8..10)?);
    let (h, mi, se) = (num(11..13)?, num(14..16)?, num(17..19)?);
    let ms = if b.get(19) == Some(&b'.') {
        let digits: String = s[20..].chars().take_while(|c| c.is_ascii_digit()).take(3).collect();
        format!("{digits:0<3}").parse::<i64>().unwrap_or(0)
    } else {
        0
    };
    // Days from civil (Howard Hinnant).
    let y2 = if mo <= 2 { y - 1 } else { y };
    let era = y2.div_euclid(400);
    let yoe = y2 - era * 400;
    let mp = (mo + 9) % 12;
    let doy = (153 * mp + 2) / 5 + d - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    let days = era * 146097 + doe - 719468;
    let secs = days * 86400 + h * 3600 + mi * 60 + se;
    u64::try_from(secs * 1000 + ms).ok()
}

pub fn now_ms() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_millis() as u64).unwrap_or(0)
}

/// Whether the prez PostToolUse hook is in the user's Claude Code settings.
pub fn hook_installed() -> bool {
    fs::read_to_string(claude_dir().join("settings.json")).is_ok_and(|s| has_hook(&s))
}

/// Every form `prez init` has written: quoted, plain, and with separate `args`.
fn has_hook(settings: &str) -> bool {
    let Ok(v) = serde_json::from_str::<Value>(settings) else { return false };
    let groups = v.pointer("/hooks/PostToolUse").and_then(Value::as_array).into_iter().flatten();
    groups.filter_map(|g| g["hooks"].as_array()).flatten().any(|h| {
        let cmd = h["command"].as_str().unwrap_or("");
        cmd.contains("prez") && (cmd.ends_with(" hook post") || h["args"] == json!(["hook", "post"]))
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hook_forms() {
        let with = |h: Value| has_hook(&json!({"hooks": {"PostToolUse": [{"matcher": "Bash", "hooks": [h]}]}}).to_string());
        assert!(with(json!({"command": "'C:/Users/x/.prez/bin/prez.exe' hook post"})));
        assert!(with(json!({"command": "C:/Users/x/.prez/bin/prez.exe hook post"})));
        assert!(with(json!({"command": "C:/Users/a b/.prez/bin/prez.exe", "args": ["hook", "post"]})));
        assert!(!with(json!({"command": "rtk hook claude"})));
        assert!(!has_hook("{}") && !has_hook(""));
    }

    #[test]
    fn accounts_and_the_logs_of_a_second_claude_folder() {
        let dir = std::env::temp_dir().join(format!("prez-feed-{}", std::process::id()));
        let (home, second) = (dir.join("prez"), dir.join("claude-work").join("projects"));
        fs::create_dir_all(&home).unwrap();
        fs::create_dir_all(second.join("p")).unwrap();
        std::env::set_var("PREZ_HOME", &home);
        std::env::set_var("CLAUDE_CONFIG_DIR", dir.join("none")); // not the real login of this PC
        let mut feed = Feed::new();
        feed.dirs = vec![dir.join("none")]; // nor its real logs
        feed.usual = 1;
        let note = json!({"ts_ms": 1, "agent": "claude", "session": "s1", "account": "sara@example.com", "id": "u/o", "dir": second});
        fs::write(home.join("accounts.jsonl"), format!("{note}\n")).unwrap();
        fs::write(home.join("stats.jsonl"), "{\"ts\":1,\"cmd\":\"ls\",\"before\":9,\"after\":1,\"account\":\"sara@example.com\"}\n").unwrap();
        fs::write(second.join("p").join("1.jsonl"), "{\"type\":\"assistant\",\"sessionId\":\"s1\",\"message\":{\"id\":\"m\",\"model\":\"claude-x\",\"usage\":{\"input_tokens\":2}}}\n").unwrap();
        let start = feed.poll().unwrap();
        assert_eq!((&start["accounts"][0]["account"], &start["prez"][0]["account"]), (&json!("sara@example.com"), &json!("sara@example.com")));
        let usage = feed.poll().unwrap();
        assert_eq!(usage["claude"][0]["n"], "s1", "the second folder's logs are read");
        fs::write(home.join("accounts.jsonl"), format!("{note}\n{note}\n")).unwrap();
        assert_eq!(feed.poll().unwrap()["accounts"].as_array().unwrap().len(), 1, "a new account alone reaches the page");
        let _ = fs::remove_dir_all(dir);
    }

    #[test]
    fn a_log_is_read_whole_and_only_once() {
        let path = std::env::temp_dir().join(format!("prez-tail-{}.jsonl", std::process::id()));
        let long = "é".repeat(1_500_000); // 3 MB: longer than one piece
        fs::write(&path, format!("first\r\n{long}\n\nlast\nunfin")).unwrap();
        let mut tail = Tail::new(path.clone());
        assert!(tail.lines() == ["first", &long, "", "last"], "a line that is still being written waits");
        assert!(tail.lines().is_empty());
        let mut f = fs::OpenOptions::new().append(true).open(&path).unwrap();
        std::io::Write::write_all(&mut f, b"ished\nnext\n").unwrap();
        assert_eq!(tail.lines(), ["unfinished", "next"]);
        fs::write(&path, "new\n").unwrap();
        assert_eq!(tail.lines(), ["new"], "a replaced file is read from its start");
        let _ = fs::remove_file(path);
    }

    #[test]
    fn two_events_on_one_line() {
        assert_eq!(events(r#"{"ts":1}{"ts":2}"#), [json!({"ts": 1}), json!({"ts": 2})]);
        assert_eq!(events(r#"{"ts":1}"#).len(), 1);
        assert!(events("").is_empty() && events("{\"ts\"").is_empty());
    }

    #[test]
    fn iso() {
        assert_eq!(parse_iso_ms("1970-01-01T00:00:00.000Z"), Some(0));
        assert_eq!(parse_iso_ms("2026-12-21T02:28:18.986Z"), Some(1_797_820_098_986));
    }

    #[test]
    fn usage_line() {
        let line = r#"{"type":"assistant","timestamp":"1970-01-01T00:00:01.000Z","cwd":"D:\\p","message":{"id":"msg_1","model":"claude-opus-5-5","usage":{"input_tokens":2,"cache_creation_input_tokens":10,"cache_read_input_tokens":100,"output_tokens":5}}}"#;
        let u = parse_usage(line).unwrap();
        assert_eq!(u["t"], 1000);
        assert_eq!(u["r"], 100);
        assert_eq!(u["p"], "D:\\p");
        assert!(parse_usage(r#"{"type":"user","message":{"usage":{}}}"#).is_none());
    }
}
