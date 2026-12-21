// PREZ: token-saving output compression for AI coding agents.
// Copyright (c) 2026 Hadi Sarhangi Fard
// GitHub: https://github.com/Hadifard · LinkedIn: https://www.linkedin.com/in/hadi-sarhangi-fard-mech-eng
// Project: https://github.com/Hadifard/prez-ai · SPDX-License-Identifier: MIT

//! Lines that carry signal and must survive any lossy stage.

use regex::Regex;
use std::sync::LazyLock;

static IMPORTANT: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(concat!(
        r"(?i)\b(error|errors|err|fail|failed|failure|failures|panic|panicked|exception|traceback|",
        r"fatal|warn|warning|assert|assertion|assertionerror|denied|refused|timeout|timed out|",
        r"not found|no such|cannot|can't|unable|undefined|unexpected|expected|segfault|abort|aborted)\b",
        r"|^\s*E\s{2,}",           // pytest assertion detail
        r"|^\s*-->\s",             // rustc location
        r"|^\s*>\s+\d+\s*\|",      // jest/vitest code frame pointer
        r"|\.\w+:\d+(:\d+)?\b",    // file.ext:line[:col]
    ))
    .unwrap()
});

pub fn is_important(line: &str) -> bool {
    // Command-line flags such as `--error-format=json` or `-Wwarnings` are not signal.
    if line.contains(" -") {
        let without_flags: String = line
            .split_whitespace()
            .filter(|w| !w.trim_start_matches(['\'', '"', '`']).starts_with('-'))
            .collect::<Vec<_>>()
            .join(" ");
        return IMPORTANT.is_match(&without_flags);
    }
    IMPORTANT.is_match(line)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn detects_signal() {
        assert!(is_important("error[E0308]: mismatched types"));
        assert!(is_important("  --> src/main.rs:4:5"));
        assert!(is_important("FAILED tests/test_a.py::test_x - AssertionError"));
        assert!(is_important("src/app.ts:12:3 something"));
        assert!(!is_important("   Compiling serde v1.0.200"));
        assert!(!is_important("     Running `rustc --crate-name x --error-format=json --cap-lints allow`"));
        assert!(is_important("error: could not compile `x` --> see above"));
    }
}
