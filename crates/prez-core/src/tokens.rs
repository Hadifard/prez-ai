// PREZ: token-saving output compression for AI coding agents.
// Copyright (c) 2026 Hadi Sarhangi Fard
// GitHub: https://github.com/Hadifard · LinkedIn: https://www.linkedin.com/in/hadi-sarhangi-fard-mech-eng
// Project: https://github.com/Hadifard/prez-ai · SPDX-License-Identifier: MIT

//! Token estimation.
//!
//! Claude's tokenizer is not published for offline use, so this is an
//! estimate. It is closer than bytes/4 on code, logs and non-Latin text
//! (bytes/4 badly undercounts Persian/Arabic, whose letters take 2 bytes
//! each but often cost close to a token per letter or two).
//! `prez calibrate` (planned) will tune the weights against the API.

/// Estimated tokens for `s`.
pub fn estimate(s: &str) -> usize {
    let mut tokens = 0.0f64;
    let mut word = 0usize;
    let mut spaces = 0usize;

    let flush_word = |word: &mut usize, tokens: &mut f64| {
        if *word > 0 {
            *tokens += (*word as f64 / 4.0).ceil();
            *word = 0;
        }
    };

    for ch in s.chars() {
        if ch.is_ascii_alphanumeric() || ch == '_' {
            if spaces > 1 {
                tokens += ((spaces - 1) as f64 / 4.0).ceil();
            }
            spaces = 0;
            word += 1;
            continue;
        }
        flush_word(&mut word, &mut tokens);
        if ch == ' ' {
            spaces += 1;
            continue;
        }
        if spaces > 1 {
            tokens += ((spaces - 1) as f64 / 4.0).ceil();
        }
        spaces = 0;
        tokens += match ch {
            '\n' => 1.0,
            '\t' => 1.0,
            c if c.is_ascii() => 1.0,
            c if is_cjk(c) => 1.0,
            _ => 0.6,
        };
    }
    flush_word(&mut word, &mut tokens);
    if spaces > 1 {
        tokens += ((spaces - 1) as f64 / 4.0).ceil();
    }
    tokens.ceil() as usize
}

fn is_cjk(c: char) -> bool {
    matches!(c as u32,
        0x3040..=0x30FF | 0x3400..=0x4DBF | 0x4E00..=0x9FFF | 0xAC00..=0xD7AF | 0xF900..=0xFAFF)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn empty_is_zero() {
        assert_eq!(estimate(""), 0);
    }

    #[test]
    fn grows_with_text() {
        assert!(estimate("hello world, this is a test") < estimate("hello world, this is a test\n".repeat(10).as_str()));
    }

    #[test]
    fn persian_costs_more_than_bytes_over_four_suggests_per_char() {
        let fa = "سلام دنیا";
        assert!(estimate(fa) >= 4);
    }
}
