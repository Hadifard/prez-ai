// PREZ: token-saving output compression for AI coding agents.
// Copyright (c) 2026 Hadi Sarhangi Fard
// GitHub: https://github.com/Hadifard · LinkedIn: https://www.linkedin.com/in/hadi-sarhangi-fard-mech-eng
// Project: https://github.com/Hadifard/prez-ai · SPDX-License-Identifier: MIT

//! `prez init`: install or remove the Claude Code hooks.
//!
//! - Copies this binary to `<prez home>/bin/` so the hook keeps working when
//!   the build folder changes.
//! - Edits the chosen settings.json in place, keeping every other key and
//!   their order, after writing a `.prez-backup` copy.
//! - Idempotent: earlier prez entries are replaced, never duplicated.

use crate::store;
use serde_json::{json, Map, Value};
use std::fs;
use std::path::{Path, PathBuf};

pub struct InitOptions {
    pub settings: PathBuf,
    pub rewrite: bool,
    pub uninstall: bool,
}

pub fn default_settings_path(project: bool) -> PathBuf {
    if project {
        return PathBuf::from(".claude").join("settings.local.json");
    }
    let home = std::env::var_os("USERPROFILE").or_else(|| std::env::var_os("HOME")).unwrap_or_default();
    PathBuf::from(home).join(".claude").join("settings.json")
}

pub fn run(opts: &InitOptions) -> Result<String, String> {
    let mut settings: Value = if opts.settings.exists() {
        let text = fs::read_to_string(&opts.settings).map_err(|e| format!("read {}: {e}", opts.settings.display()))?;
        if text.trim().is_empty() { json!({}) } else { serde_json::from_str(&text).map_err(|e| format!("{} is not valid JSON: {e}", opts.settings.display()))? }
    } else {
        json!({})
    };
    if !settings.is_object() {
        return Err(format!("{} is not a JSON object", opts.settings.display()));
    }

    let removed = remove_prez_hooks(&mut settings);
    let mut report = Vec::new();

    if opts.uninstall {
        write_settings(&opts.settings, &settings)?;
        report.push(format!("Removed {removed} prez hook(s) from {}", opts.settings.display()));
        return Ok(report.join("\n"));
    }

    let exe = install_binary()?;
    let cmd = exe.to_string_lossy().replace('\\', "/");
    add_hook(&mut settings, "PostToolUse", "Bash|PowerShell|Grep|Read", hook_entry(&cmd, "post"));
    report.push(format!("PostToolUse hook: Bash/PowerShell/Grep output and log/data Reads are compressed ({})", exe.display()));
    if cfg!(windows) {
        add_hook(&mut settings, "SessionStart", "", hook_entry(&cmd, "session"));
        report.push("SessionStart hook: starts the PREZ app if it is not running".into());
    }
    if opts.rewrite {
        add_hook(&mut settings, "PreToolUse", "Bash", hook_entry(&cmd, "pre"));
        report.push("PreToolUse hook: known build/test commands are run through `prez run` (permission rules see the rewritten command)".into());
    }
    write_settings(&opts.settings, &settings)?;
    report.push(format!("Settings: {}", opts.settings.display()));

    if has_rtk_rewrite(&settings) {
        report.push("Note: an RTK PreToolUse hook is also installed. Both can run: prez leaves RTK's short outputs alone.".into());
    }
    report.push("Restart Claude Code for the hooks to take effect.".into());
    Ok(report.join("\n"))
}

pub(crate) fn install_binary() -> Result<PathBuf, String> {
    let src = std::env::current_exe().map_err(|e| e.to_string())?;
    let dir = store::home().join("bin");
    fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let dst = dir.join(if cfg!(windows) { "prez.exe" } else { "prez" });
    if same_file(&src, &dst) {
        return Ok(dst);
    }
    // A running hook may hold the old binary open on Windows: move it aside first.
    if dst.exists() {
        let old = dst.with_extension("old");
        let _ = fs::remove_file(&old);
        let _ = fs::rename(&dst, &old);
    }
    fs::copy(&src, &dst).map_err(|e| format!("copy to {}: {e}", dst.display()))?;
    Ok(dst)
}

fn same_file(a: &Path, b: &Path) -> bool {
    match (fs::canonicalize(a), fs::canonicalize(b)) {
        (Ok(x), Ok(y)) => x == y,
        _ => false,
    }
}

pub(crate) fn write_settings(path: &Path, settings: &Value) -> Result<(), String> {
    if let Some(dir) = path.parent().filter(|d| !d.as_os_str().is_empty()) {
        fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    }
    if path.exists() {
        let backup = PathBuf::from(format!("{}.prez-backup", path.display()));
        fs::copy(path, &backup).map_err(|e| format!("backup {}: {e}", backup.display()))?;
    }
    let text = serde_json::to_string_pretty(settings).map_err(|e| e.to_string())? + "\n";
    fs::write(path, text).map_err(|e| format!("write {}: {e}", path.display()))
}

/// The hook that runs `prez hook <kind>`. It has to work in every shell Claude
/// Code may use: Git Bash, and PowerShell on a PC without Git for Windows,
/// where a line that starts with a quoted path is a syntax error. A path with
/// spaces or other special characters is therefore run without any shell
/// (`args`, Claude Code 2.1.139 or newer).
fn hook_entry(exe: &str, kind: &str) -> Value {
    let plain = exe.chars().all(|c| c.is_ascii_alphanumeric() || "/:._-".contains(c));
    if plain {
        json!({ "type": "command", "command": format!("{exe} hook {kind}"), "timeout": 30 })
    } else if cfg!(windows) {
        json!({ "type": "command", "command": exe, "args": ["hook", kind], "timeout": 30 })
    } else {
        json!({ "type": "command", "command": format!("'{exe}' hook {kind}"), "timeout": 30 })
    }
}

fn is_prez_hook(hook: &Value) -> bool {
    let mut cmd = hook.get("command").and_then(Value::as_str).unwrap_or("").to_string();
    for a in hook.get("args").and_then(Value::as_array).into_iter().flatten().filter_map(Value::as_str) {
        cmd.push(' ');
        cmd.push_str(a);
    }
    // Also removes hooks installed under the old name (sqz).
    (cmd.contains("prez") || cmd.contains("sqz")) && (cmd.contains(" hook post") || cmd.contains(" hook pre") || cmd.contains(" hook session"))
}

/// Remove every hook entry whose command is a prez hook; drop groups and
/// events left empty. Returns how many were removed.
fn remove_prez_hooks(settings: &mut Value) -> usize {
    let Some(hooks) = settings.get_mut("hooks").and_then(Value::as_object_mut) else { return 0 };
    let mut removed = 0;
    for groups in hooks.values_mut() {
        let Some(groups) = groups.as_array_mut() else { continue };
        for group in groups.iter_mut() {
            if let Some(list) = group.get_mut("hooks").and_then(Value::as_array_mut) {
                let before = list.len();
                list.retain(|h| !is_prez_hook(h));
                removed += before - list.len();
            }
        }
        groups.retain(|g| g.get("hooks").and_then(Value::as_array).is_none_or(|l| !l.is_empty()));
    }
    hooks.retain(|_, v| v.as_array().is_none_or(|a| !a.is_empty()));
    if hooks.is_empty() {
        settings.as_object_mut().unwrap().remove("hooks");
    }
    removed
}

fn add_hook(settings: &mut Value, event: &str, matcher: &str, hook: Value) {
    let root = settings.as_object_mut().unwrap();
    let hooks = root.entry("hooks").or_insert_with(|| Value::Object(Map::new()));
    if !hooks.is_object() {
        *hooks = Value::Object(Map::new());
    }
    let groups = hooks.as_object_mut().unwrap().entry(event).or_insert_with(|| json!([]));
    if !groups.is_array() {
        *groups = json!([]);
    }
    groups.as_array_mut().unwrap().push(json!({
        "matcher": matcher,
        "hooks": [hook]
    }));
}

fn has_rtk_rewrite(settings: &Value) -> bool {
    settings
        .pointer("/hooks/PreToolUse")
        .and_then(Value::as_array)
        .is_some_and(|groups| groups.iter().any(|g| g.to_string().contains("rtk hook")))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn add_then_remove_keeps_other_hooks() {
        let mut s = json!({
            "env": {"A": "1"},
            "hooks": {"PreToolUse": [{"matcher": "Bash", "hooks": [{"type": "command", "command": "rtk hook claude"}]}]}
        });
        add_hook(&mut s, "PostToolUse", "Bash|PowerShell|Grep|Read", hook_entry("/x/prez.exe", "post"));
        add_hook(&mut s, "PreToolUse", "Bash", hook_entry("/x/prez.exe", "pre"));
        assert!(has_rtk_rewrite(&s));
        assert_eq!(s["hooks"]["PreToolUse"].as_array().unwrap().len(), 2);

        assert_eq!(remove_prez_hooks(&mut s), 2);
        assert_eq!(s["hooks"]["PreToolUse"][0]["hooks"][0]["command"], "rtk hook claude");
        assert!(s["hooks"].get("PostToolUse").is_none());
        assert_eq!(s["env"]["A"], "1");
    }

    #[test]
    fn remove_drops_empty_hooks_key() {
        let mut s = json!({});
        add_hook(&mut s, "PostToolUse", "Bash", hook_entry("/x/prez", "post"));
        remove_prez_hooks(&mut s);
        assert_eq!(s, json!({}));
    }

    #[test]
    fn hooks_never_start_with_a_quote_on_windows() {
        // PowerShell reads `'C:/x/prez.exe' hook post` as text followed by junk.
        assert_eq!(hook_entry("C:/Users/Ali/.prez/bin/prez.exe", "post")["command"], "C:/Users/Ali/.prez/bin/prez.exe hook post");
        for exe in ["C:/Users/Ali Reza/.prez/bin/prez.exe", "C:/Users/علی/.prez/bin/prez.exe", "C:/Users/O'Neil/.prez/bin/prez.exe"] {
            let h = hook_entry(exe, "post");
            if cfg!(windows) {
                assert_eq!((h["command"].as_str(), &h["args"]), (Some(exe), &json!(["hook", "post"])));
            }
            assert!(is_prez_hook(&h), "{h}");
        }
    }

    #[test]
    fn init_replaces_hooks_of_every_older_form() {
        let mut s = json!({"hooks": {"PostToolUse": [{"matcher": "Bash", "hooks": [
            {"type": "command", "command": "'C:/Users/x/.prez/bin/prez.exe' hook post"},
            {"type": "command", "command": "C:/Users/x/.prez/bin/prez.exe hook post"},
            {"type": "command", "command": "C:/Users/a b/.prez/bin/prez.exe", "args": ["hook", "post"]},
            {"type": "command", "command": "other.exe", "args": ["hook", "post"]}
        ]}]}});
        assert_eq!(remove_prez_hooks(&mut s), 3);
        assert_eq!(s["hooks"]["PostToolUse"][0]["hooks"], json!([{"type": "command", "command": "other.exe", "args": ["hook", "post"]}]));
    }
}
