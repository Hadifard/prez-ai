// PREZ: token-saving output compression for AI coding agents.
// Copyright (c) 2026 Hadi Sarhangi Fard
// GitHub: https://github.com/Hadifard · LinkedIn: https://www.linkedin.com/in/hadi-sarhangi-fard-mech-eng
// Project: https://github.com/Hadifard/prez-ai · SPDX-License-Identifier: MIT

//! Where PREZ keeps its data, and the settings shared by the hook, the CLI
//! and the app (`<home>/config.json`).

use serde::{Deserialize, Serialize};
use std::fs;
use std::path::{Path, PathBuf};

/// `%USERPROFILE%\.prez` on Windows (not %LOCALAPPDATA%, which packaged apps
/// redirect to a private copy), `$XDG_DATA_HOME/prez` or `~/.local/share/prez`
/// elsewhere. `PREZ_HOME` overrides it.
pub fn home() -> PathBuf {
    if let Some(dir) = std::env::var_os("PREZ_HOME") {
        return PathBuf::from(dir);
    }
    if cfg!(windows) {
        return user_home().join(".prez");
    }
    if let Some(dir) = std::env::var_os("XDG_DATA_HOME") {
        return PathBuf::from(dir).join("prez");
    }
    user_home().join(".local").join("share").join("prez")
}

pub fn user_home() -> PathBuf {
    PathBuf::from(std::env::var_os("USERPROFILE").or_else(|| std::env::var_os("HOME")).unwrap_or_default())
}

/// Claude Code's configuration folder: `CLAUDE_CONFIG_DIR`, or `~/.claude`.
pub fn claude_dir() -> PathBuf {
    std::env::var_os("CLAUDE_CONFIG_DIR").filter(|d| !d.is_empty()).map(PathBuf::from).unwrap_or_else(|| user_home().join(".claude"))
}

/// Compression levels. Every level keeps the lossless cleanup; higher levels
/// give each command's output a smaller token budget.
pub const LEVELS: &[Level] = &[
    Level { n: 1, name: "Minimal", budget: 8000 },
    Level { n: 2, name: "Balanced", budget: 1200 },
    Level { n: 3, name: "Firm", budget: 800 },
    Level { n: 4, name: "Aggressive", budget: 500 },
    Level { n: 5, name: "Maximum", budget: 300 },
];
pub const RECOMMENDED_LEVEL: u8 = 2;
/// Levels up to this one are not expected to hurt answer quality.
pub const SAFE_MAX_LEVEL: u8 = 3;

pub struct Level {
    pub n: u8,
    pub name: &'static str,
    pub budget: usize,
}

pub fn level(n: u8) -> &'static Level {
    LEVELS.iter().find(|l| l.n == n).unwrap_or(&LEVELS[(RECOMMENDED_LEVEL - 1) as usize])
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Config {
    /// When true, output passes through unchanged.
    #[serde(default)]
    pub paused: bool,
    #[serde(default = "default_level")]
    pub level: u8,
}

fn default_level() -> u8 {
    RECOMMENDED_LEVEL
}

impl Default for Config {
    fn default() -> Self {
        Self { paused: false, level: RECOMMENDED_LEVEL }
    }
}

impl Config {
    pub fn load() -> Self {
        fs::read_to_string(home().join("config.json"))
            .ok()
            .and_then(|s| serde_json::from_str::<Config>(&s).ok())
            .map(|mut c| {
                c.level = c.level.clamp(1, LEVELS.len() as u8);
                c
            })
            .unwrap_or_default()
    }

    pub fn save(&self) -> std::io::Result<()> {
        let dir = home();
        fs::create_dir_all(&dir)?;
        let tmp = dir.join("config.json.tmp");
        fs::write(&tmp, serde_json::to_string_pretty(self).unwrap_or_default())?;
        fs::rename(tmp, dir.join("config.json"))
    }

    /// Budget for file content printed by a command (`cat`, `sed -n`…): no
    /// cap at L1, otherwise twice the level's budget, since the model asked
    /// for exactly this text.
    pub fn exact_budget(&self) -> usize {
        if self.level <= 1 && std::env::var_os("PREZ_MAX_TOKENS").is_none() {
            return usize::MAX;
        }
        self.budget().saturating_mul(2)
    }

    /// Token budget per command output (`PREZ_MAX_TOKENS` overrides the level).
    pub fn budget(&self) -> usize {
        std::env::var("PREZ_MAX_TOKENS").ok().and_then(|v| v.parse().ok()).unwrap_or(level(self.level).budget)
    }
}

/// One-time move of data from the old `sqz` name: stats and stored outputs
/// are copied from `~/.sqz` (or `%LOCALAPPDATA%\sqz`) when PREZ has none yet.
pub fn migrate_legacy() {
    let new = home();
    if new.join("stats.jsonl").exists() {
        return;
    }
    let mut old = vec![user_home().join(".sqz")];
    if let Some(d) = std::env::var_os("LOCALAPPDATA") {
        old.push(PathBuf::from(d).join("sqz"));
    }
    for dir in old {
        if dir.join("stats.jsonl").exists() {
            let _ = fs::create_dir_all(&new);
            let _ = fs::copy(dir.join("stats.jsonl"), new.join("stats.jsonl"));
            let _ = copy_dir(&dir.join("blobs"), &new.join("blobs"));
            return;
        }
    }
}

fn copy_dir(from: &Path, to: &Path) -> std::io::Result<()> {
    fs::create_dir_all(to)?;
    for e in fs::read_dir(from)?.flatten() {
        if e.file_type()?.is_file() {
            fs::copy(e.path(), to.join(e.file_name()))?;
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn levels_are_ordered() {
        assert!(LEVELS.windows(2).all(|w| w[0].budget > w[1].budget));
        assert_eq!(level(99).n, RECOMMENDED_LEVEL);
        assert_eq!(serde_json::from_str::<Config>("{}").unwrap(), Config::default());
    }
}
