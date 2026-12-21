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
const MIN_TOKENS: usize = 80;

pub fn post() {
    let Some(input) = read_stdin_json() else { return };
    if let Some(out) = post_response(&input, &self_invocation(&input)) {
        println!("{out}");
    }
}

/// SessionStart: make sure the PREZ app runs. It is started by the Task
/// Scheduler, not as our child: processes started from inside Claude live in
/// its job object and would be closed together with Claude.
pub fn session() {
    let mut sink = String::new();
    let _ = std::io::stdin().read_to_string(&mut sink);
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
    if tool != "Bash" && tool != "PowerShell" {
        return None;
    }
    let command = input.pointer("/tool_input/command")?.as_str()?;
    if skip_command(command) {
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
    let max_tokens = config.budget();
    let opts = |max_tokens| Options { max_tokens, command: command.to_string(), level: config.level };
    let out = compress(stdout, &opts(max_tokens));
    let err = compress(stderr, &opts((max_tokens / 2).max(200)));
    if out.text == stdout && err.text == stderr {
        return None;
    }

    let mut new_stdout = out.text;
    if out.lossy || err.lossy {
        let full = if stderr.is_empty() { stdout.to_string() } else { format!("{stdout}\n--- stderr ---\n{stderr}") };
        let id = store::save_blob(&full).ok()?;
        new_stdout.push_str(&format!(
            "\n[prez: output shortened ~{before}→~{} tokens. Full output: {prez} show {id}]\n",
            out.tokens_out + err.tokens_out
        ));
    }
    let after = estimate(&new_stdout) + estimate(&err.text);
    if after >= before {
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

pub fn pre_response(input: &Value, prez: &str) -> Option<Value> {
    if input.get("tool_name")?.as_str()? != "Bash" {
        return None;
    }
    let tool_input = input.get("tool_input")?.as_object()?;
    if tool_input.get("run_in_background").and_then(Value::as_bool) == Some(true) {
        return None;
    }
    let command = tool_input.get("command")?.as_str()?;
    if skip_command(command) {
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

/// Commands whose output must reach Claude exactly: file contents, prez itself,
/// and anything the user or Claude marked raw.
fn skip_command(command: &str) -> bool {
    if std::env::var_os("PREZ_DISABLE").is_some() || command.contains("PREZ_RAW=1") {
        return true;
    }
    let calls_prez = command.split_whitespace().any(|w| {
        let w = w.trim_matches(['\'', '"', '&', '(', ')']);
        let base = w.rsplit(['/', '\\']).next().unwrap_or(w).to_ascii_lowercase();
        matches!(base.as_str(), "prez" | "prez.exe" | "sqz" | "sqz.exe")
    });
    if calls_prez {
        return true;
    }
    // The program whose output we would see: the last stage of a pipeline or chain.
    let last = command
        .rsplit(['|', ';', '\n'])
        .next()
        .unwrap_or(command)
        .rsplit("&&")
        .next()
        .unwrap_or(command);
    let prog = last
        .split_whitespace()
        .find(|w| !w.contains('='))
        .unwrap_or("")
        .rsplit(['/', '\\'])
        .next()
        .unwrap_or("")
        .trim_end_matches(".exe")
        .to_ascii_lowercase();
    matches!(
        prog.as_str(),
        "cat" | "head" | "tail" | "type" | "more" | "less" | "bat" | "nl" | "od" | "xxd" | "hexdump" | "base64"
            | "echo" | "printf" | "get-content" | "gc" | "jq" | "yq" | "sed" | "awk" | "cut" | "sort" | "uniq" | "wc"
            | "pwd" | "which" | "where" | "env" | "printenv" | "date" | "sha256sum" | "md5sum" | "certutil"
            | "select-string" | "format-hex"
    )
}

fn label(command: &str) -> String {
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

fn read_stdin_json() -> Option<Value> {
    let mut s = String::new();
    std::io::stdin().read_to_string(&mut s).ok()?;
    serde_json::from_str(&s).ok()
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

    #[test]
    fn post_replaces_noisy_output_and_keeps_shape() {
        std::env::set_var("PREZ_HOME", std::env::temp_dir().join("prez-test-home"));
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
        assert!(post_response(&bash_post("cat big.log", &noisy()), "'prez'").is_none());
        assert!(post_response(&bash_post("cargo build | head -50", &noisy()), "'prez'").is_none());
        assert!(post_response(&bash_post("'/x/prez' show abc", &noisy()), "'prez'").is_none());
        assert!(post_response(&bash_post("PREZ_RAW=1 cargo build", &noisy()), "'prez'").is_none());
    }

    #[test]
    fn post_ignores_other_tools_and_error_strings() {
        let mut v = bash_post("cargo build", &noisy());
        v["tool_name"] = json!("Read");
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
