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
    let exe_shell = format!("'{}'", exe.to_string_lossy().replace('\\', "/"));
    add_hook(&mut settings, "PostToolUse", "Bash|PowerShell|Grep|Read", &format!("{exe_shell} hook post"));
    report.push(format!("PostToolUse hook: Bash/PowerShell/Grep output and log/data Reads are compressed ({})", exe.display()));
    if cfg!(windows) {
        add_hook(&mut settings, "SessionStart", "", &format!("{exe_shell} hook session"));
        report.push("SessionStart hook: starts the PREZ app if it is not running".into());
    }
    if opts.rewrite {
        add_hook(&mut settings, "PreToolUse", "Bash", &format!("{exe_shell} hook pre"));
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

fn is_prez_command(cmd: &str) -> bool {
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
                list.retain(|h| !h.get("command").and_then(Value::as_str).is_some_and(is_prez_command));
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

fn add_hook(settings: &mut Value, event: &str, matcher: &str, command: &str) {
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
        "hooks": [{ "type": "command", "command": command, "timeout": 30 }]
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
        add_hook(&mut s, "PostToolUse", "Bash|PowerShell|Grep|Read", "'/x/prez.exe' hook post");
        add_hook(&mut s, "PreToolUse", "Bash", "'/x/prez.exe' hook pre");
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
        add_hook(&mut s, "PostToolUse", "Bash", "'/x/prez' hook post");
        remove_prez_hooks(&mut s);
        assert_eq!(s, json!({}));
    }
}
