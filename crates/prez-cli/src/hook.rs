// PREZ: token-saving output compression for AI coding agents.
// Copyright (c) 2026 Hadi Sarhangi Fard
// GitHub: https://github.com/Hadifard · LinkedIn: https://www.linkedin.com/in/hadi-sarhangi-fard-mech-eng
// Project: https://github.com/Hadifard/prez-ai · SPDX-License-Identifier: MIT

//! Claude Code hooks.
//!
//! `post` (default, PostToolUse on Bash/PowerShell): the command runs exactly as
//! Claude wrote it; prez only replaces the output Claude reads, through
//! `updatedToolOutput`. Permission rules are never affected.
//!
//! `pre` (optional, PreToolUse on Bash): RTK-style command rewrite through
//! `prez run`, which also compresses failing commands (Claude Code reports a
//! non-zero exit as a failure, whose output PostToolUse cannot replace).
//! Claude Code checks permission rules against the rewritten command, so this
//! mode is opt-in.
//!
//! Both hooks fail open: on any problem they print nothing and exit 0, and
//! Claude gets the original.

use crate::{rewrite, store};
use serde_json::{json, Value};
use prez_core::settings::Config;
use prez_core::{compress, estimate, Options};
use std::io::Read;

/// Outputs below this many tokens are left alone: little to gain, and an
/// unchanged small output is always the safest.
pub(crate) const MIN_TOKENS: usize = 80;

/// A change must save at least 5%; below that the output passes through
/// unchanged and is logged as `pass` (it then does not count as compressed).
pub(crate) fn worth(before: usize, after: usize) -> bool {
    after * 100 <= before * 95
}

/// Repeats of an identical output in one session are replaced by a note from
/// this size on.
pub(crate) const REPEAT_MIN_TOKENS: usize = 150;

/// The same output seen before in this session: the note that replaces it.
/// Otherwise the output is remembered for next time.
fn repeat(input: &Value, key_parts: &[&str], full: &str, before: usize, what: &str, prez: &str) -> Option<String> {
    if before < REPEAT_MIN_TOKENS {
        return None;
    }
    let session = input.get("session_id").and_then(Value::as_str)?;
    let key = store::fnv1a(key_parts.join("\u{0}").as_bytes());
    if let Some(id) = store::seen(session, key) {
        return Some(format!(
            "[prez: identical to the output of this same {what} earlier in this session; nothing changed since. Full text: {prez} show {id}]\n"
        ));
    }
    if let Ok(id) = store::save_blob(full) {
        store::remember(session, key, &id);
    }
    None
}

pub fn post() {
    let Some(input) = read_stdin_json() else { return };
    note_account(&input);
    if let Some(out) = post_response(&input, &self_invocation(&input)) {
        println!("{out}");
    }
}

/// Which account this Claude Code session uses, for the LLM rows of the event log.
fn note_account(input: &Value) {
    if let Some(session) = input.get("session_id").and_then(Value::as_str) {
        prez_core::account::note(session, &prez_core::account::current("claude"), input.get("transcript_path").and_then(Value::as_str));
    }
}

/// SessionStart: make sure the PREZ app runs. It is started by the Task
/// Scheduler, not as our child: processes started from inside Claude live in
/// its job object and would be closed together with Claude.
pub fn session() {
    // Codex and Copilot start sessions through this hook too; only Claude Code's logs need the note.
    let claude = |i: &Value| i.get("transcript_path").and_then(Value::as_str).and_then(prez_core::account::projects_dir).is_some();
    if let Some(input) = read_stdin_json().filter(claude) {
        note_account(&input);
    }
    let addr = std::net::SocketAddr::from(([127, 0, 0, 1], 47815));
    if std::net::TcpStream::connect_timeout(&addr, std::time::Duration::from_millis(300)).is_ok() {
        return;
    }
    let mut cmd = std::process::Command::new("schtasks");
    cmd.args(["/run", "/tn", "PREZ"]).stdout(std::process::Stdio::null()).stderr(std::process::Stdio::null());
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(0x0800_0000); // CREATE_NO_WINDOW
    }
    let _ = cmd.status();
}

pub fn pre() {
    let Some(input) = read_stdin_json() else { return };
    if let Some(out) = pre_response(&input, &self_invocation(&input)) {
        println!("{out}");
    }
}

pub fn post_response(input: &Value, prez: &str) -> Option<Value> {
    let tool = input.get("tool_name")?.as_str()?;
    match tool {
        "Bash" | "PowerShell" => {}
        "Grep" | "Read" => return text_tool_response(input, tool, prez),
        _ => return None,
    }
    let command = input.pointer("/tool_input/command")?.as_str()?;
    let kind = command_kind(command);
    if kind == Kind::Skip {
        return None;
    }
    let response = input.get("tool_response")?.as_object()?;
    if response.get("isImage").and_then(Value::as_bool) == Some(true) {
        return None;
    }
    let stdout = response.get("stdout")?.as_str()?;
    let stderr = response.get("stderr").and_then(Value::as_str).unwrap_or("");

    let before = estimate(stdout) + estimate(stderr);
    if before < MIN_TOKENS {
        return None;
    }

    let config = Config::load();
    let project = input.get("cwd").and_then(Value::as_str).unwrap_or("");
    if config.paused {
        // Paused: output reaches Claude unchanged; the app shows it as bypass flow.
        store::record(&label(command), before, before, store::Extra { source: "bypass", project, stages: &[] });
        return None;
    }
    let full = if stderr.is_empty() { stdout.to_string() } else { format!("{stdout}\n--- stderr ---\n{stderr}") };
    if let Some(note) = repeat(input, &[tool, command, stdout, stderr], &full, before, "command", prez) {
        let after = estimate(&note);
        store::record(&label(command), before, after, store::Extra { source: "hook", project, stages: &[("repeat", before - after)] });
        let mut updated = response.clone();
        updated.insert("stdout".into(), Value::String(note));
        updated.insert("stderr".into(), Value::String(String::new()));
        return Some(json!({"hookSpecificOutput": {"hookEventName": "PostToolUse", "updatedToolOutput": Value::Object(updated)}}));
    }
    let exact = kind == Kind::Exact;
    let max_tokens = if exact { config.exact_budget() } else { config.budget() };
    let opts = |max_tokens| Options { max_tokens, command: command.to_string(), level: config.level, exact };
    let out = compress(stdout, &opts(max_tokens));
    let err = compress(stderr, &opts((max_tokens / 2).max(200)));
    let pass = || store::record(&label(command), before, before, store::Extra { source: "pass", project, stages: &[] });
    if out.text == stdout && err.text == stderr {
        pass();
        return None;
    }

    let mut new_stdout = out.text;
    if out.lossy || err.lossy {
        let id = store::save_blob(&full).ok()?;
        new_stdout.push_str(&format!(
            "\n[prez: output shortened ~{before}→~{} tokens. Full output: {prez} show {id}]\n",
            out.tokens_out + err.tokens_out
        ));
    }
    let after = estimate(&new_stdout) + estimate(&err.text);
    if !worth(before, after) {
        pass();
        return None;
    }
    let stages: Vec<_> = out.stages.iter().chain(&err.stages).cloned().collect();
    store::record(&label(command), before, after, store::Extra { source: "hook", project, stages: &stages });

    let mut updated = response.clone();
    updated.insert("stdout".into(), Value::String(new_stdout));
    updated.insert("stderr".into(), Value::String(err.text));
    Some(json!({
        "hookSpecificOutput": {
            "hookEventName": "PostToolUse",
            "updatedToolOutput": Value::Object(updated)
        }
    }))
}

/// Read keeps source files byte-exact (Claude's edits quote them); only logs
/// and data files, where lines are not edited, are compressed.
const READ_EXTS: &[&str] = &["log", "txt", "out", "output", "jsonl", "ndjson", "csv", "tsv", "err"];

/// Grep (content mode) and Read of logs/data: the text sits in one field of
/// the tool result, which is replaced in place.
fn text_tool_response(input: &Value, tool: &str, prez: &str) -> Option<Value> {
    let response = input.get("tool_response")?.as_object()?;
    let (pointer, command, label) = if tool == "Grep" {
        if response.get("mode").and_then(Value::as_str) != Some("content") {
            return None;
        }
        let pattern = input.pointer("/tool_input/pattern").and_then(Value::as_str).unwrap_or("");
        ("/content", "rg -n".to_string(), format!("Grep {}", short(pattern, 24)))
    } else {
        if response.get("type").and_then(Value::as_str) != Some("text") {
            return None;
        }
        let path = response.get("file")?.get("filePath")?.as_str()?;
        let ext = std::path::Path::new(path).extension()?.to_str()?.to_ascii_lowercase();
        if !READ_EXTS.contains(&ext.as_str()) {
            return None;
        }
        let name = std::path::Path::new(path).file_name()?.to_str()?;
        ("/file/content", String::new(), format!("Read {}", short(name, 28)))
    };
    let text = Value::Object(response.clone()).pointer(pointer)?.as_str()?.to_string();
    let before = estimate(&text);
    if before < MIN_TOKENS {
        return None;
    }
    let config = Config::load();
    let project = input.get("cwd").and_then(Value::as_str).unwrap_or("");
    if config.paused {
        store::record(&label, before, before, store::Extra { source: "bypass", project, stages: &[] });
        return None;
    }
    let what = if tool == "Grep" { "search" } else { "file read" };
    let key_input = input.get("tool_input").map(Value::to_string).unwrap_or_default();
    if let Some(note) = repeat(input, &[tool, &key_input, &text], &text, before, what, prez) {
        let after = estimate(&note);
        store::record(&label, before, after, store::Extra { source: "hook", project, stages: &[("repeat", before - after)] });
        return Some(replace_text(response, tool, pointer, note));
    }
    let out = compress(&text, &Options { max_tokens: config.budget(), command, level: config.level, exact: false });
    let mut new_text = out.text;
    if out.lossy {
        let id = store::save_blob(&text).ok()?;
        new_text.push_str(&format!("\n[prez: shortened ~{before}→~{} tokens. Full text: {prez} show {id}]\n", out.tokens_out));
    }
    let after = estimate(&new_text);
    if !worth(before, after) {
        store::record(&label, before, before, store::Extra { source: "pass", project, stages: &[] });
        return None;
    }
    store::record(&label, before, after, store::Extra { source: "hook", project, stages: &out.stages });
    Some(replace_text(response, tool, pointer, new_text))
}

fn replace_text(response: &serde_json::Map<String, Value>, tool: &str, pointer: &str, new_text: String) -> Value {
    let mut updated = Value::Object(response.clone());
    if let Some(v) = updated.pointer_mut(pointer) {
        *v = Value::String(new_text.clone());
    }
    if tool == "Read" {
        // Line numbers are shown from startLine; keep the count consistent.
        if let Some(n) = updated.pointer_mut("/file/numLines") {
            *n = json!(new_text.lines().count());
        }
    } else if let Some(n) = updated.get_mut("numLines") {
        *n = json!(new_text.lines().count());
    }
    json!({
        "hookSpecificOutput": {
            "hookEventName": "PostToolUse",
            "updatedToolOutput": updated
        }
    })
}

fn short(s: &str, max: usize) -> String {
    if s.chars().count() <= max { s.to_string() } else { format!("{}…", s.chars().take(max).collect::<String>()) }
}

pub fn pre_response(input: &Value, prez: &str) -> Option<Value> {
    if input.get("tool_name")?.as_str()? != "Bash" {
        return None;
    }
    let tool_input = input.get("tool_input")?.as_object()?;
    if tool_input.get("run_in_background").and_then(Value::as_bool) == Some(true) {
        return None;
    }
    let command = tool_input.get("command")?.as_str()?;
    if command_kind(command) != Kind::Normal {
        return None;
    }
    let rewritten = rewrite::rewrite(command, prez)?;
    let mut updated = tool_input.clone();
    updated.insert("command".into(), Value::String(rewritten));
    Some(json!({
        "hookSpecificOutput": {
            "hookEventName": "PreToolUse",
            "permissionDecisionReason": "prez: output will be compressed",
            "updatedInput": Value::Object(updated)
        }
    }))
}

/// How a command's output is treated.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    /// Untouched: prez itself, raw-marked commands, tiny outputs (echo, pwd…).
    Skip,
    /// File content (`cat`, `sed -n`, `head file`… anywhere in the chain):
    /// no line is changed, only a marked cut from the middle when too long.
    Exact,
    /// Everything else: command filters and all stages.
    Normal,
}

pub fn command_kind(command: &str) -> Kind {
    if std::env::var_os("PREZ_DISABLE").is_some() || command.contains("PREZ_RAW=1") {
        return Kind::Skip;
    }
    let calls_prez = command.split_whitespace().any(|w| {
        let w = w.trim_matches(['\'', '"', '&', '(', ')']);
        let base = w.rsplit(['/', '\\']).next().unwrap_or(w).to_ascii_lowercase();
        matches!(base.as_str(), "prez" | "prez.exe" | "sqz" | "sqz.exe")
    });
    if calls_prez {
        return Kind::Skip;
    }
    // Split the chain into stages; a stage fed by a pipe (`x | head`) only
    // trims another program's output, so it does not print a file.
    let mut piped = false;
    let mut rest = command;
    let mut stages: Vec<(&str, bool)> = Vec::new();
    while !rest.is_empty() {
        let cut = rest.find(['|', ';', '\n', '&']).unwrap_or(rest.len());
        let (seg, tail) = rest.split_at(cut);
        stages.push((seg, piped));
        let sep: String = tail.chars().take(2).collect();
        let step = if sep == "||" || sep == "&&" { 2 } else { tail.chars().next().map_or(0, char::len_utf8) };
        piped = sep.starts_with('|') && sep != "||";
        rest = &tail[step..];
    }
    let prog = |seg: &str| -> String {
        seg.split_whitespace()
            .find(|w| !w.contains('=') && !matches!(*w, "(" | "{" | "!" | "then" | "do" | "time" | "sudo"))
            .unwrap_or("")
            .trim_matches(['(', ')', '{', '}', '\'', '"'])
            .rsplit(['/', '\\'])
            .next()
            .unwrap_or("")
            .trim_end_matches(".exe")
            .to_ascii_lowercase()
    };
    const FILE_PRINTERS: &[&str] = &[
        "cat", "head", "tail", "type", "more", "less", "bat", "nl", "od", "xxd", "hexdump", "base64", "get-content", "gc",
        "sed", "awk", "jq", "yq", "cut", "select-string", "format-hex", "tac", "strings",
    ];
    const SMALL: &[&str] = &[
        "echo", "printf", "pwd", "which", "where", "env", "printenv", "date", "sha256sum", "md5sum", "certutil", "wc",
    ];
    if stages.iter().any(|(seg, from_pipe)| !from_pipe && FILE_PRINTERS.contains(&prog(seg).as_str())) {
        return Kind::Exact;
    }
    let last = stages.iter().rev().map(|(s, _)| prog(s)).find(|p| !p.is_empty()).unwrap_or_default();
    if SMALL.contains(&last.as_str()) {
        Kind::Skip
    } else {
        Kind::Normal
    }
}

pub(crate) fn label(command: &str) -> String {
    // The programs that ran, not `cd` or variable assignments.
    let progs = prez_core::filters::programs(command);
    if let Some(p) = progs.iter().find(|p| !matches!(p.name.as_str(), "grep" | "head" | "tail" | "select-object" | "select" | "sort" | "out-string")).or(progs.first()) {
        let sub = p.sub.trim_start_matches('-');
        let simple = !sub.is_empty() && sub.len() <= 20 && sub.chars().all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_');
        return if simple { format!("{} {sub}", p.name) } else { p.name.clone() };
    }
    let words: Vec<&str> = command.split_whitespace().filter(|w| !w.contains('=')).take(2).collect();
    match words.as_slice() {
        [a, b] if !b.starts_with('-') && !b.contains(['/', '\\', '"', '\'']) => format!("{a} {b}"),
        [a, ..] => a.to_string(),
        [] => "?".into(),
    }
}

/// How Claude should call this binary in the shell its tool uses.
fn self_invocation(input: &Value) -> String {
    let exe = std::env::current_exe().map(|p| p.to_string_lossy().replace('\\', "/")).unwrap_or_else(|_| "prez".into());
    let quoted = format!("'{}'", exe.replace('\'', "'\\''"));
    if input.get("tool_name").and_then(Value::as_str) == Some("PowerShell") {
        format!("& {quoted}")
    } else {
        quoted
    }
}

pub(crate) fn read_stdin_json() -> Option<Value> {
    let mut s = String::new();
    std::io::stdin().read_to_string(&mut s).ok()?;
    // Windows PowerShell pipes text with a UTF-8 byte-order mark.
    serde_json::from_str(s.trim_start_matches('\u{feff}')).ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn bash_post(command: &str, stdout: &str) -> Value {
        json!({
            "hook_event_name": "PostToolUse",
            "tool_name": "Bash",
            "tool_input": {"command": command, "description": "d"},
            "tool_response": {"stdout": stdout, "stderr": "", "interrupted": false, "isImage": false}
        })
    }

    fn noisy() -> String {
        let mut s = String::new();
        for i in 0..400 {
            s.push_str(&format!("\x1b[32m   Compiling\x1b[0m dep{i} v0.{i}.0\n"));
        }
        s.push_str("error[E0308]: mismatched types\n  --> src/main.rs:4:5\n");
        s
    }

    /// Tests run in parallel and PREZ_HOME is process-wide: every test uses the same folder.
    fn test_home() {
        std::env::set_var("PREZ_HOME", std::env::temp_dir().join("prez-cli-tests"));
    }

    fn unique() -> u128 {
        std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_nanos())
    }

    #[test]
    fn post_replaces_noisy_output_and_keeps_shape() {
        test_home();
        let out = post_response(&bash_post("cargo build", &noisy()), "'prez'").expect("should compress");
        let u = &out["hookSpecificOutput"]["updatedToolOutput"];
        assert_eq!(out["hookSpecificOutput"]["hookEventName"], "PostToolUse");
        assert_eq!(u["interrupted"], false);
        assert_eq!(u["isImage"], false);
        let text = u["stdout"].as_str().unwrap();
        assert!(text.contains("error[E0308]"));
        // The cargo filter drops `Compiling` lines without losing information,
        // so no "full output" note is needed.
        assert!(!text.contains("Compiling"));
        assert!(text.len() < noisy().len() / 4);
    }

    #[test]
    fn post_leaves_small_and_exact_outputs_alone() {
        assert!(post_response(&bash_post("git status", "On branch main\nnothing to commit"), "'prez'").is_none());
        assert!(post_response(&bash_post("echo done", &noisy()), "'prez'").is_none());
        assert!(post_response(&bash_post("cargo build | head -50", &noisy()), "'prez'").is_some());
        assert!(post_response(&bash_post("cd /x && cargo build 2>&1", &noisy()), "'prez'").is_some());
        assert!(post_response(&bash_post("git log | grep fix && cargo build", &noisy()), "'prez'").is_some());
        assert!(post_response(&bash_post("'/x/prez' show abc", &noisy()), "'prez'").is_none());
        assert!(post_response(&bash_post("PREZ_RAW=1 cargo build", &noisy()), "'prez'").is_none());
    }

    #[test]
    fn post_compresses_grep_and_log_reads_only() {
        test_home();
        let hits: String = (0..60).map(|i| format!("src/m{}.rs:{}:        let value_{i} = compute(input, {i});\n", i / 20, i + 10)).collect();
        let grep = json!({"tool_name": "Grep", "tool_input": {"pattern": "compute"},
            "tool_response": {"mode": "content", "numFiles": 3, "filenames": [], "content": hits, "numLines": 60}});
        let out = post_response(&grep, "'prez'").expect("grep compressed");
        let c = out.pointer("/hookSpecificOutput/updatedToolOutput/content").unwrap().as_str().unwrap();
        assert!(c.starts_with("src/m0.rs:\n  10:let value_0") && c.len() < hits.len(), "{c}");
        assert_eq!(out.pointer("/hookSpecificOutput/updatedToolOutput/mode").unwrap(), "content");

        let log: String = (0..400).map(|i| format!("2026-12-21 05:{:02} INFO worker heartbeat ok\n", i % 60)).collect();
        let read = |path: &str| json!({"tool_name": "Read", "tool_input": {"file_path": path},
            "tool_response": {"type": "text", "file": {"filePath": path, "content": log, "numLines": 400, "startLine": 1, "totalLines": 400}}});
        let out = post_response(&read("C:/x/server.log"), "'prez'").expect("log compressed");
        let c = out.pointer("/hookSpecificOutput/updatedToolOutput/file/content").unwrap().as_str().unwrap();
        assert!(c.len() * 4 < log.len(), "{c}");
        assert!(post_response(&read("C:/x/main.py"), "'prez'").is_none(), "source files stay exact");
        let files = json!({"tool_name": "Grep", "tool_input": {}, "tool_response": {"mode": "files_with_matches", "filenames": ["a"]}});
        assert!(post_response(&files, "'prez'").is_none());
    }

    #[test]
    fn post_replaces_a_repeated_output_with_a_note() {
        test_home();
        let out: String = (0..120).map(|i| format!("row {i}: value {} unique text here\n", i * 7)).collect();
        let mut v = bash_post("python report.py", &out);
        v["session_id"] = json!(format!("t{}-{}", std::process::id(), unique()));
        let first = post_response(&v, "'prez'");
        let note = |r: &Option<Value>| r.as_ref().and_then(|o| o.pointer("/hookSpecificOutput/updatedToolOutput/stdout")).and_then(Value::as_str).map(str::to_string);
        assert!(!note(&first).unwrap_or_default().contains("identical"));
        let second = note(&post_response(&v, "'prez'")).expect("repeat replaced");
        assert!(second.starts_with("[prez: identical") && second.contains("show "), "{second}");
        v["session_id"] = json!(format!("o{}-{}", std::process::id(), unique()));
        assert!(!note(&post_response(&v, "'prez'")).unwrap_or_default().contains("identical"));
    }

    #[test]
    fn post_keeps_file_content_lines_exact() {
        test_home();
        assert_eq!(command_kind("cd src && sed -n 1,80p main.py; grep -n x *.py"), Kind::Exact);
        assert_eq!(command_kind("cat a.rs && ls -la"), Kind::Exact);
        assert_eq!(command_kind("git log | head -20"), Kind::Normal);
        assert_eq!(command_kind("cd x; wc -l a.py"), Kind::Skip);
        // Short file content: nothing to cut, so it passes untouched.
        let short: String = (0..40).map(|i| format!("def f{i}(x):\n    return x + {i}\n")).collect();
        assert!(post_response(&bash_post("sed -n 1,80p a.py", &short), "'prez'").is_none());
        // Long file content: cut from the middle; every line shown is a real line.
        let long: String = (0..900).map(|i| format!("    value_{i} = table[{}]  # same comment\n", i % 5)).collect();
        let out = post_response(&bash_post("cat big.py; grep -n value big.py", &long), "'prez'").expect("long content is cut");
        let text = out.pointer("/hookSpecificOutput/updatedToolOutput/stdout").unwrap().as_str().unwrap();
        assert!(text.contains("lines omitted") && text.contains("prez' show "), "{text}");
        for l in text.lines().filter(|l| !l.is_empty() && !l.starts_with("… [") && !l.starts_with("[prez:")) {
            assert!(long.contains(&format!("{l}\n")), "changed line: {l}");
        }
    }

    #[test]
    fn post_ignores_other_tools_and_error_strings() {
        let mut v = bash_post("cargo build", &noisy());
        v["tool_name"] = json!("Edit");
        assert!(post_response(&v, "'prez'").is_none());
        let mut v = bash_post("cargo build", &noisy());
        v["tool_response"] = json!("Exit code 1\nboom");
        assert!(post_response(&v, "'prez'").is_none());
    }

    #[test]
    fn pre_rewrites_and_keeps_other_fields() {
        let input = json!({
            "tool_name": "Bash",
            "tool_input": {"command": "cargo test", "description": "run tests", "timeout": 120000}
        });
        let out = pre_response(&input, "'prez'").unwrap();
        let u = &out["hookSpecificOutput"]["updatedInput"];
        assert_eq!(u["command"], "'prez' run -- cargo test");
        assert_eq!(u["description"], "run tests");
        assert_eq!(u["timeout"], 120000);
        assert!(out["hookSpecificOutput"].get("permissionDecision").is_none());
    }

    #[test]
    fn pre_skips_background_and_unknown() {
        let bg = json!({"tool_name": "Bash", "tool_input": {"command": "cargo test", "run_in_background": true}});
        assert!(pre_response(&bg, "'prez'").is_none());
        let other = json!({"tool_name": "Bash", "tool_input": {"command": "echo hi"}});
        assert!(pre_response(&other, "'prez'").is_none());
    }
}
