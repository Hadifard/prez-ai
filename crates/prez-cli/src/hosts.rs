// PREZ: token-saving output compression for AI coding agents.
// Copyright (c) 2026 Hadi Sarhangi Fard
// GitHub: https://github.com/Hadifard · LinkedIn: https://www.linkedin.com/in/hadi-sarhangi-fard-mech-eng
// Project: https://github.com/Hadifard/prez-ai · SPDX-License-Identifier: MIT

//! Hooks for agents other than Claude Code that let a hook change the output
//! of a shell command before the model reads it:
//!
//! - OpenAI Codex (CLI and the Codex app): `PostToolUse` on `Bash`. Codex has
//!   no field that rewrites a result; `decision: "block"` with a `reason`
//!   "replaces the tool result with that feedback", so the compressed output is
//!   sent as that reason, introduced as the command's output.
//! - GitHub Copilot CLI: `postToolUse`, `modifiedResult.textResultForLlm`.
//! - Google Antigravity (successor of Gemini CLI): `PostToolUse` on
//!   `run_command`, `overwriteResult`.
//!
//! The command itself always runs unchanged, so approvals and sandbox rules
//! are not affected. Every hook fails open: on any problem it prints nothing
//! and the agent keeps the original output.

use crate::hook::{self, Kind};
use crate::{init, store};
use prez_core::settings::Config;
use prez_core::{compress, estimate, Options};
use serde_json::{json, Value};
use std::fs;
use std::path::{Path, PathBuf};

/// The agents handled here: name, what the user calls it.
pub const HOSTS: &[(&str, &str)] = &[
    ("codex", "OpenAI Codex (CLI and app)"),
    ("copilot", "GitHub Copilot CLI"),
    ("antigravity", "Google Antigravity (Gemini)"),
];

pub fn canonical(agent: &str) -> Option<&'static str> {
    match agent.to_ascii_lowercase().as_str() {
        "codex" | "openai" | "chatgpt" => Some("codex"),
        "copilot" | "github" | "copilot-cli" => Some("copilot"),
        "antigravity" | "gemini" | "google" => Some("antigravity"),
        _ => None,
    }
}

/// Compress one shell command's output for `agent`. None keeps the original.
pub fn compress_command(agent: &str, command: &str, text: &str, session: Option<&str>, project: &str, prez: &str) -> Option<String> {
    let kind = hook::command_kind(command);
    if kind == Kind::Skip {
        return None;
    }
    let before = estimate(text);
    if before < hook::MIN_TOKENS {
        return None;
    }
    let label = hook::label(command);
    let config = Config::load();
    if config.paused {
        store::record_as(agent, &label, before, before, store::Extra { source: "bypass", project, stages: &[] });
        return None;
    }
    // The same output again in this session: a short note instead.
    if let Some(session) = session.filter(|_| before >= hook::REPEAT_MIN_TOKENS) {
        let key = store::fnv1a(format!("{agent}\u{0}{command}\u{0}{text}").as_bytes());
        if let Some(id) = store::seen(session, key) {
            let note = format!(
                "[prez: identical to the output of this same command earlier in this session; nothing changed since. Full text: {prez} show {id}]\n"
            );
            let after = estimate(&note);
            store::record_as(agent, &label, before, after, store::Extra { source: "hook", project, stages: &[("repeat", before - after)] });
            return Some(note);
        }
        if let Ok(id) = store::save_blob(text) {
            store::remember(session, key, &id);
        }
    }
    let exact = kind == Kind::Exact;
    let max_tokens = if exact { config.exact_budget() } else { config.budget() };
    let out = compress(text, &Options { max_tokens, command: command.to_string(), level: config.level, exact });
    let pass = || store::record_as(agent, &label, before, before, store::Extra { source: "pass", project, stages: &[] });
    if out.text == text {
        pass();
        return None;
    }
    let mut new = out.text;
    if out.lossy {
        let id = store::save_blob(text).ok()?;
        new.push_str(&format!("\n[prez: output shortened ~{before}→~{} tokens. Full output: {prez} show {id}]\n", out.tokens_out));
    }
    let after = estimate(&new);
    if !hook::worth(before, after) {
        pass();
        return None;
    }
    store::record_as(agent, &label, before, after, store::Extra { source: "hook", project, stages: &out.stages });
    Some(new)
}

/// `prez hook <agent>`: read the agent's hook JSON on stdin, print the reply.
pub fn run(agent: &str) {
    let Some(input) = hook::read_stdin_json() else { return };
    let prez = prez_invocation();
    let reply = match agent {
        "codex" => codex(&input, &prez),
        "copilot" => copilot(&input, &prez),
        "antigravity" => antigravity(&input, &prez),
        _ => None,
    };
    if let Some(v) = reply {
        println!("{v}");
    }
}

fn prez_invocation() -> String {
    let exe = std::env::current_exe().map(|p| p.to_string_lossy().replace('\\', "/")).unwrap_or_else(|_| "prez".into());
    if exe.contains(' ') {
        format!("\"{exe}\"")
    } else {
        exe
    }
}

fn str_at<'a>(v: &'a Value, keys: &[&str]) -> Option<&'a str> {
    keys.iter().find_map(|k| v.get(*k).and_then(Value::as_str))
}

/// A tool argument object, which some agents send as a JSON string.
fn args_object(v: Option<&Value>) -> Value {
    match v {
        Some(Value::String(s)) => serde_json::from_str(s).unwrap_or_else(|_| json!({"command": s})),
        Some(v) => v.clone(),
        None => Value::Null,
    }
}

fn command_of(args: &Value) -> Option<String> {
    match str_at(args, &["command", "CommandLine", "commandLine", "cmd", "script"]) {
        Some(s) => Some(s.to_string()),
        None => args.get("command").and_then(Value::as_array).map(|a| {
            // ["bash", "-lc", "git log"]: the script is the last element.
            a.last().and_then(Value::as_str).unwrap_or_default().to_string()
        }),
    }
}

/// Codex `PostToolUse`. The tool response is tool-specific: a string, or an
/// object with the output under one of a few names.
fn codex(input: &Value, prez: &str) -> Option<Value> {
    if input.get("tool_name").and_then(Value::as_str) != Some("Bash") {
        return None;
    }
    let command = command_of(input.get("tool_input")?)?;
    let resp = input.get("tool_response")?;
    let (text, exit) = match resp {
        Value::String(s) => (s.clone(), None),
        Value::Object(_) => {
            let text = match str_at(resp, &["output", "aggregated_output", "formatted_output", "content"]) {
                Some(s) => s.to_string(),
                None => {
                    let out = str_at(resp, &["stdout"])?;
                    let err = str_at(resp, &["stderr"]).unwrap_or("");
                    if err.is_empty() { out.to_string() } else { format!("{out}\n--- stderr ---\n{err}") }
                }
            };
            (text, resp.get("exit_code").or_else(|| resp.get("exitCode")).and_then(Value::as_i64))
        }
        _ => return None,
    };
    let session = str_at(input, &["session_id"]);
    let project = str_at(input, &["cwd"]).unwrap_or("");
    let new = compress_command("codex", &command, &text, session, project, prez)?;
    let head = match exit {
        Some(code) => format!("[prez] The command ran (exit code {code}). Its output, compressed by PREZ to save tokens:\n"),
        None => "[prez] The command ran. Its output, compressed by PREZ to save tokens:\n".to_string(),
    };
    Some(json!({"decision": "block", "reason": head + &new}))
}

/// Copilot CLI `postToolUse` (camelCase payload; the snake_case variant too).
fn copilot(input: &Value, prez: &str) -> Option<Value> {
    let tool = str_at(input, &["toolName", "tool_name"])?;
    if !matches!(tool.to_ascii_lowercase().as_str(), "bash" | "powershell" | "shell") {
        return None;
    }
    let command = command_of(&args_object(input.get("toolArgs").or_else(|| input.get("tool_input"))))?;
    let result = input.get("toolResult").or_else(|| input.get("tool_result"))?;
    if str_at(result, &["resultType", "result_type"]).is_some_and(|t| t != "success") {
        return None;
    }
    let text = str_at(result, &["textResultForLlm", "text_result_for_llm"])?;
    let session = str_at(input, &["sessionId", "session_id"]);
    let project = str_at(input, &["cwd"]).unwrap_or("");
    let new = compress_command("copilot", &command, text, session, project, prez)?;
    Some(json!({"modifiedResult": {"resultType": "success", "textResultForLlm": new}}))
}

/// Antigravity `PostToolUse` on `run_command`.
fn antigravity(input: &Value, prez: &str) -> Option<Value> {
    let call = input.get("toolCall")?;
    if call.get("name").and_then(Value::as_str) != Some("run_command") {
        return None;
    }
    if input.get("error").and_then(Value::as_str).is_some_and(|e| !e.is_empty()) {
        return None;
    }
    let command = command_of(&args_object(call.get("args")))?;
    let text = input.get("result").and_then(Value::as_str)?;
    let session = str_at(input, &["conversationId"]);
    let project = str_at(input, &["cwd"]).unwrap_or("");
    let new = compress_command("antigravity", &command, text, session, project, prez)?;
    Some(json!({"overwriteResult": new}))
}

// ------------------------------------------------------------------ setup

fn user_home() -> PathBuf {
    std::env::var_os(if cfg!(windows) { "USERPROFILE" } else { "HOME" }).map(PathBuf::from).unwrap_or_else(|| PathBuf::from("."))
}

/// Where each agent reads user-level hooks.
pub fn config_path(agent: &str) -> PathBuf {
    let env_dir = |var: &str, default: &str| std::env::var_os(var).map(PathBuf::from).unwrap_or_else(|| user_home().join(default));
    match agent {
        "codex" => env_dir("CODEX_HOME", ".codex").join("hooks.json"),
        "copilot" => env_dir("COPILOT_HOME", ".copilot").join("hooks").join("prez.json"),
        _ => user_home().join(".gemini").join("config").join("hooks.json"),
    }
}

fn is_prez(cmd: &str) -> bool {
    cmd.contains("prez") && cmd.contains(" hook ")
}

/// Remove PREZ entries from a Claude/Codex-style `{"hooks": {Event: [{matcher, hooks: [...]}]}}` map.
fn strip_events(events: &mut serde_json::Map<String, Value>) -> usize {
    let mut removed = 0;
    for list in events.values_mut() {
        if let Some(groups) = list.as_array_mut() {
            for g in groups.iter_mut() {
                if let Some(hs) = g.get_mut("hooks").and_then(Value::as_array_mut) {
                    let n = hs.len();
                    hs.retain(|h| !h.get("command").and_then(Value::as_str).is_some_and(is_prez));
                    removed += n - hs.len();
                }
            }
            groups.retain(|g| g.get("hooks").and_then(Value::as_array).is_none_or(|h| !h.is_empty()));
        }
    }
    events.retain(|_, v| v.as_array().is_none_or(|a| !a.is_empty()));
    removed
}

fn group(matcher: &str, command: String) -> Value {
    json!({"matcher": matcher, "hooks": [{"type": "command", "command": command, "timeout": 30}]})
}

fn load(path: &Path) -> Result<Value, String> {
    match fs::read_to_string(path) {
        Ok(s) if !s.trim().is_empty() => serde_json::from_str(&s).map_err(|e| format!("{}: {e}", path.display())),
        _ => Ok(json!({})),
    }
}

/// Set up those of these agents that are on this PC and not set up yet, as part
/// of a plain `prez init`: whoever uses Codex must not have to know a command.
pub fn install_found(agents: &[(&str, &str)]) -> Vec<String> {
    let mut report = Vec::new();
    for (agent, name) in agents {
        let path = config_path(agent);
        let present = match *agent {
            "copilot" => path.parent().and_then(Path::parent).is_some_and(Path::exists),
            _ => path.parent().is_some_and(Path::exists),
        };
        if !present || is_set_up(agent, &path) {
            continue;
        }
        match install(agent, false) {
            Ok(r) => report.push(r),
            // Another agent's file that cannot be read must not stop the setup.
            Err(e) => report.push(format!("{name}: not set up ({e})")),
        }
    }
    report
}

/// Whether this very program is already in the agent's hook file. An unchanged
/// file spares the user another question by the agent (Codex: "trust this hook?").
fn is_set_up(agent: &str, path: &Path) -> bool {
    let exe = store::home().join("bin").join(if cfg!(windows) { "prez.exe" } else { "prez" }).to_string_lossy().replace('\\', "/");
    fs::read_to_string(path).is_ok_and(|s| s.contains(&exe) && s.contains(&format!(" hook {agent}")))
}

/// `prez init --agent codex|copilot|antigravity [--uninstall]`.
pub fn install(agent: &str, uninstall: bool) -> Result<String, String> {
    let path = config_path(agent);
    let name = HOSTS.iter().find(|(a, _)| *a == agent).map_or(agent, |(_, n)| *n);
    if agent == "copilot" {
        // A file of our own in Copilot's hooks folder.
        if uninstall {
            let existed = path.exists();
            let _ = fs::remove_file(&path);
            return Ok(if existed { format!("Removed {}", path.display()) } else { format!("No PREZ hooks for {name}") });
        }
        let exe = init::install_binary()?;
        let e = exe.to_string_lossy().replace('\\', "/");
        let mut hooks = json!({
            "postToolUse": [{"type": "command", "bash": format!("'{e}' hook copilot"), "powershell": format!("& '{e}' hook copilot"), "timeoutSec": 30}],
        });
        if cfg!(windows) {
            hooks["sessionStart"] = json!([{"type": "command", "bash": format!("'{e}' hook session"), "powershell": format!("& '{e}' hook session"), "timeoutSec": 30}]);
        }
        if let Some(dir) = path.parent() {
            fs::create_dir_all(dir).map_err(|e| e.to_string())?;
        }
        init::write_settings(&path, &json!({"version": 1, "hooks": hooks}))?;
        return Ok(format!("{name}: shell output is compressed (postToolUse).\nHooks: {}\nStart a new Copilot CLI session to use it.", path.display()));
    }

    if uninstall && !path.exists() {
        return Ok(format!("No PREZ hooks for {name}"));
    }
    let mut cfg = load(&path)?;
    if !cfg.is_object() {
        return Err(format!("{} is not a JSON object", path.display()));
    }
    let removed = if agent == "codex" {
        cfg.get_mut("hooks").and_then(Value::as_object_mut).map_or(0, strip_events)
    } else {
        // Antigravity: top-level objects keyed by hook name; ours is "prez".
        usize::from(cfg.as_object_mut().and_then(|m| m.remove("prez")).is_some())
    };
    if uninstall {
        init::write_settings(&path, &cfg)?;
        return Ok(format!("Removed {removed} PREZ hook entr{} from {}", if removed == 1 { "y" } else { "ies" }, path.display()));
    }
    let exe = init::install_binary()?;
    let e = exe.to_string_lossy().replace('\\', "/");
    let cmd = |kind: &str| if e.contains(' ') { format!("\"{e}\" hook {kind}") } else { format!("{e} hook {kind}") };
    if agent == "codex" {
        let hooks = cfg.as_object_mut().unwrap().entry("hooks").or_insert_with(|| json!({}));
        let map = hooks.as_object_mut().ok_or("hooks is not an object")?;
        let add = |map: &mut serde_json::Map<String, Value>, ev: &str, g: Value| {
            if let Some(a) = map.entry(ev).or_insert_with(|| json!([])).as_array_mut() {
                a.push(g);
            }
        };
        add(map, "PostToolUse", group("Bash", cmd("codex")));
        if cfg!(windows) {
            add(map, "SessionStart", group("", cmd("session")));
        }
    } else {
        let mut ours = json!({"PostToolUse": [group("run_command", cmd("antigravity"))]});
        if cfg!(windows) {
            ours["SessionStart"] = json!([group("", cmd("session"))]);
        }
        cfg.as_object_mut().unwrap().insert("prez".into(), ours);
    }
    if let Some(dir) = path.parent() {
        fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    }
    init::write_settings(&path, &cfg)?;
    let restart = if agent == "codex" {
        "Restart Codex. Codex asks you to review new hooks once (/hooks)."
    } else {
        "Restart Antigravity (check with /hooks)."
    };
    Ok(format!("{name}: shell output is compressed (PostToolUse).\nHooks: {}\n{restart}", path.display()))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn long_log() -> String {
        (0..400).map(|i| format!("\x1b[32m   Compiling\x1b[0m crate{i} v0.{i}.0\n")).collect::<String>() + "error[E0308]: mismatched types\n  --> src/main.rs:4:5\n"
    }

    fn home() {
        std::env::set_var("PREZ_HOME", std::env::temp_dir().join("prez-cli-tests"));
    }

    /// A session id no earlier test run used, so the repeat note never kicks in.
    fn sid(tag: &str) -> String {
        format!("{tag}-{}", std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos())
    }

    #[test]
    fn codex_block_carries_the_compressed_output() {
        home();
        let v = json!({"session_id": sid("c"), "cwd": "C:/x", "hook_event_name": "PostToolUse", "tool_name": "Bash",
            "tool_input": {"command": "cargo build"}, "tool_response": {"output": long_log(), "exit_code": 101}});
        let r = codex(&v, "prez").expect("compressed");
        assert_eq!(r["decision"], "block");
        let reason = r["reason"].as_str().unwrap();
        assert!(reason.starts_with("[prez] The command ran (exit code 101)"), "{reason}");
        assert!(reason.contains("error[E0308]") && reason.len() < long_log().len());
        // A plain string response works too; other tools are left alone.
        let mut s = v.clone();
        s["tool_response"] = json!(long_log());
        s["session_id"] = json!(sid("o"));
        assert!(codex(&s, "prez").is_some());
        s["tool_name"] = json!("apply_patch");
        assert!(codex(&s, "prez").is_none());
    }

    #[test]
    fn copilot_modified_result() {
        home();
        let v = json!({"sessionId": sid("p"), "cwd": "/x", "toolName": "bash", "toolArgs": "{\"command\":\"npm run build\"}",
            "toolResult": {"resultType": "success", "textResultForLlm": long_log()}});
        let r = copilot(&v, "prez").expect("compressed");
        assert_eq!(r["modifiedResult"]["resultType"], "success");
        assert!(r["modifiedResult"]["textResultForLlm"].as_str().unwrap().contains("error[E0308]"));
        let mut f = v.clone();
        f["toolResult"]["resultType"] = json!("failure");
        assert!(copilot(&f, "prez").is_none());
    }

    #[test]
    fn antigravity_overwrite_result() {
        home();
        let v = json!({"conversationId": sid("a"), "cwd": "/x", "toolCall": {"id": "1", "name": "run_command", "args": {"CommandLine": "cargo build"}},
            "result": long_log(), "error": ""});
        let r = antigravity(&v, "prez").expect("compressed");
        assert!(r["overwriteResult"].as_str().unwrap().contains("error[E0308]"));
        let mut other = v.clone();
        other["toolCall"]["name"] = json!("read_file");
        assert!(antigravity(&other, "prez").is_none());
    }

    #[test]
    fn file_content_stays_exact_for_every_agent() {
        home();
        let code: String = (0..60).map(|i| format!("def f{i}(x):\n    return x + {i}\n")).collect();
        let v = json!({"toolName": "bash", "toolArgs": {"command": "sed -n 1,120p a.py"},
            "toolResult": {"resultType": "success", "textResultForLlm": code}});
        assert!(copilot(&v, "prez").is_none(), "short file content passes unchanged");
    }

    #[test]
    fn found_agents_are_set_up_once() {
        home();
        let dir = std::env::temp_dir().join(format!("prez-codex-{}", std::process::id()));
        std::env::set_var("CODEX_HOME", &dir);
        std::env::set_var("COPILOT_HOME", dir.join("no-copilot"));
        // Only the agents whose folders are redirected above: never the real ones of this PC.
        let found = || install_found(&HOSTS[..2]);
        assert_eq!(found().len(), 0, "neither agent is on this PC");
        fs::create_dir_all(&dir).unwrap();
        let file = dir.join("hooks.json");
        fs::write(&file, r#"{"hooks": {"PreToolUse": [{"matcher": "Bash", "hooks": [{"type": "command", "command": "rtk hook codex"}]}]}}"#).unwrap();
        assert_eq!(found().len(), 1);
        let first = fs::read_to_string(&file).unwrap();
        assert!(first.contains("rtk hook codex") && first.contains(" hook codex\""));
        assert_eq!(found().len(), 0, "already set up");
        assert_eq!(fs::read_to_string(&file).unwrap(), first);
        fs::write(&file, "not json").unwrap();
        assert!(found().iter().any(|l| l.contains("not set up")));
        assert_eq!(fs::read_to_string(&file).unwrap(), "not json", "a file we cannot read is left alone");
        let _ = fs::remove_dir_all(dir);
    }

    #[test]
    fn codex_config_keeps_other_hooks() {
        let mut cfg = json!({"hooks": {"PreToolUse": [{"matcher": "Bash", "hooks": [{"type": "command", "command": "rtk hook codex"}]}],
            "PostToolUse": [group("Bash", "C:/u/.prez/bin/prez.exe hook codex".into())]}});
        let n = strip_events(cfg["hooks"].as_object_mut().unwrap());
        assert_eq!(n, 1);
        assert_eq!(cfg["hooks"]["PreToolUse"][0]["hooks"][0]["command"], "rtk hook codex");
        assert!(cfg["hooks"].get("PostToolUse").is_none());
    }
}
