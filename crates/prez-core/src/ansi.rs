// PREZ: token-saving output compression for AI coding agents.
// Copyright (c) 2026 Hadi Sarhangi Fard
// GitHub: https://github.com/Hadifard · LinkedIn: https://www.linkedin.com/in/hadi-sarhangi-fard-mech-eng
// Project: https://github.com/Hadifard/prez-ai · SPDX-License-Identifier: MIT

//! Terminal noise removal: ANSI escapes, carriage-return redraws, control chars.

use regex::Regex;
use std::sync::LazyLock;

static ESCAPES: LazyLock<Regex> = LazyLock::new(|| {
    // CSI sequences, OSC sequences (BEL or ST terminated), then any other 2-byte escape.
    Regex::new(r"\x1b\[[0-?]*[ -/]*[@-~]|\x1b\][^\x07\x1b]*(?:\x07|\x1b\\)|\x1b[@-_]").unwrap()
});

/// Remove escapes, keep only the final state of lines redrawn with `\r`
/// (progress bars, spinners), and drop control characters other than tab.
pub fn clean(input: &str) -> String {
    let stripped = ESCAPES.replace_all(input, "");
    let mut out = String::with_capacity(stripped.len());
    for line in stripped.split('\n') {
        let line = if line.contains('\r') {
            line.split('\r')
                .filter(|part| !part.trim().is_empty())
                .last()
                .unwrap_or("")
        } else {
            line
        };
        out.extend(line.chars().filter(|&c| c == '\t' || !c.is_control()));
        out.push('\n');
    }
    out.pop();
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn strips_colors() {
        assert_eq!(clean("\x1b[31merror\x1b[0m: x"), "error: x");
    }

    #[test]
    fn keeps_last_progress_state() {
        assert_eq!(clean(" 10%\r 50%\r100% done\nnext"), "100% done\nnext");
    }

    #[test]
    fn handles_crlf() {
        assert_eq!(clean("a\r\nb\r\n"), "a\nb\n");
    }
}
