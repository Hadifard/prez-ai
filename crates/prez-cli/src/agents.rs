// PREZ: token-saving output compression for AI coding agents.
// Copyright (c) 2026 Hadi Sarhangi Fard
// GitHub: https://github.com/Hadifard · LinkedIn: https://www.linkedin.com/in/hadi-sarhangi-fard-mech-eng
// Project: https://github.com/Hadifard/prez-ai · SPDX-License-Identifier: MIT

//! Instruction-file setup for agents without an output-replacing hook. Claude
//! Code, Codex, Copilot CLI and Antigravity get hooks instead (see `hosts`).
//! Cursor, Windsurf, Copilot in VS Code and others read a project
//! instruction file; PREZ adds a short block to it that asks the agent to run
//! long-output commands through `prez run`, which prints the compressed
//! output and keeps the exit code.

use std::fs;
use std::path::{Path, PathBuf};

const START: &str = "<!-- prez:start -->";
const END: &str = "<!-- prez:end -->";

pub const AGENTS: &[(&str, &str)] = &[
    ("codex", "AGENTS.md"),
    ("agents", "AGENTS.md"),
    ("gemini", "GEMINI.md"),
    ("gemini-md", "GEMINI.md"),
    ("cursor", ".cursor/rules/prez.mdc"),
    ("copilot", ".github/copilot-instructions.md"),
    ("copilot-vscode", ".github/copilot-instructions.md"),
    ("windsurf", ".windsurfrules"),
];

pub fn file_for(agent: &str) -> Option<&'static str> {
    AGENTS.iter().find(|(a, _)| a.eq_ignore_ascii_case(agent)).map(|(_, f)| *f)
}

pub fn block() -> String {
    format!(
        "{START}
## Command output: use PREZ

This project uses PREZ (https://github.com/Hadifard/prez-ai) to keep command output short and save tokens.

- Run commands whose output can be long through PREZ: `prez run -- <command>`.
  Examples: `prez run -- git log -20`, `prez run -- git diff`, `prez run -- cargo test`,
  `prez run -- npm test`, `prez run -- pytest -q`, `prez run -- grep -rn \"pattern\" src`, `prez run -- ls -la`.
- The exit code is unchanged. Errors, warnings, file paths and line numbers are always kept.
- When PREZ shortens an output it ends with `[prez: ... Full output: prez show <id>]`.
  Run `prez show <id>` if you need the full text.
- Do not use `prez run` to print files you are going to edit (`cat`, `sed -n`, `head`, `type`),
  or for interactive commands.
{END}
"
    )
}

/// Add (or with `uninstall`, remove) the PREZ block in `dir`'s instruction file for `agent`.
pub fn install(agent: &str, dir: &Path, uninstall: bool) -> Result<String, String> {
    let rel = file_for(agent).ok_or_else(|| {
        let names: Vec<&str> = AGENTS.iter().map(|(a, _)| *a).collect();
        format!("unknown agent '{agent}' (known: claude, {})", names.join(", "))
    })?;
    let path: PathBuf = dir.join(rel);
    let old = fs::read_to_string(&path).unwrap_or_default();
    let stripped = strip(&old);
    let new = if uninstall {
        stripped.clone()
    } else {
        let mut s = stripped.clone();
        if rel.ends_with(".mdc") && s.trim().is_empty() {
            s.push_str("---\ndescription: Run long-output shell commands through PREZ to save tokens\nalwaysApply: true\n---\n\n");
        } else if !s.is_empty() && !s.ends_with("\n\n") {
            s.push_str(if s.ends_with('\n') { "\n" } else { "\n\n" });
        }
        s.push_str(&block());
        s
    };
    if new == old {
        return Ok(format!("{}: nothing to change", path.display()));
    }
    if uninstall && new.trim().is_empty() {
        fs::remove_file(&path).map_err(|e| format!("{}: {e}", path.display()))?;
        return Ok(format!("Removed {}", path.display()));
    }
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).map_err(|e| format!("{}: {e}", parent.display()))?;
    }
    fs::write(&path, new).map_err(|e| format!("{}: {e}", path.display()))?;
    Ok(if uninstall {
        format!("Removed the PREZ block from {}", path.display())
    } else {
        format!("Added PREZ instructions to {}\nMake sure `prez` is on PATH for the agent (check with: prez --version).", path.display())
    })
}

fn strip(s: &str) -> String {
    match (s.find(START), s.find(END)) {
        (Some(a), Some(b)) if b > a => {
            let tail = &s[b + END.len()..];
            let tail = tail.strip_prefix('\n').unwrap_or(tail);
            let head = s[..a].trim_end_matches('\n');
            match (head.is_empty(), tail.is_empty()) {
                (true, _) => tail.to_string(),
                (false, true) => format!("{head}\n"),
                (false, false) => format!("{head}\n\n{tail}"),
            }
        }
        _ => s.to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn adds_once_and_removes_cleanly() {
        let dir = std::env::temp_dir().join(format!("prez-agents-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        fs::write(dir.join("AGENTS.md"), "# Project\n\nBuild with make.\n").unwrap();
        install("codex", &dir, false).unwrap();
        install("codex", &dir, false).unwrap();
        let s = fs::read_to_string(dir.join("AGENTS.md")).unwrap();
        assert_eq!(s.matches(START).count(), 1);
        assert!(s.starts_with("# Project\n\nBuild with make.\n\n<!-- prez:start -->"));
        install("codex", &dir, true).unwrap();
        assert_eq!(fs::read_to_string(dir.join("AGENTS.md")).unwrap(), "# Project\n\nBuild with make.\n");
        install("cursor", &dir, false).unwrap();
        assert!(fs::read_to_string(dir.join(".cursor/rules/prez.mdc")).unwrap().starts_with("---\n"));
        install("gemini", &dir, false).unwrap();
        install("gemini", &dir, true).unwrap();
        assert!(!dir.join("GEMINI.md").exists());
        assert!(install("nope", &dir, false).is_err());
        let _ = fs::remove_dir_all(&dir);
    }
}
