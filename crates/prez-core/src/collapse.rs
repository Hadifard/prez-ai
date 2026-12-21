// PREZ: token-saving output compression for AI coding agents.
// Copyright (c) 2026 Hadi Sarhangi Fard
// GitHub: https://github.com/Hadifard · LinkedIn: https://www.linkedin.com/in/hadi-sarhangi-fard-mech-eng
// Project: https://github.com/Hadifard/prez-ai · SPDX-License-Identifier: MIT

//! Repetition removal.
//!
//! `exact` is lossless: identical consecutive lines become one line with a count.
//! `similar` is lossy and only runs when output is over budget: long runs of
//! lines with the same shape (e.g. "Compiling x v1.2", "Downloading y") keep a
//! few examples, every important line, and a count.

use crate::signal::is_important;

pub fn exact(lines: Vec<String>) -> Vec<String> {
    let mut out: Vec<String> = Vec::with_capacity(lines.len());
    let mut iter = lines.into_iter().peekable();
    while let Some(line) = iter.next() {
        let mut count = 1;
        while iter.peek() == Some(&line) {
            iter.next();
            count += 1;
        }
        if count > 1 && !line.trim().is_empty() {
            out.push(format!("{line}  [×{count}]"));
        } else {
            out.push(line);
        }
    }
    out
}

const MIN_RUN: usize = 8;
const KEEP_HEAD: usize = 3;

pub fn similar(lines: Vec<String>) -> Vec<String> {
    let mut out = Vec::with_capacity(lines.len());
    let mut i = 0;
    while i < lines.len() {
        let mut j = i + 1;
        while j < lines.len() && same_shape(&lines[i], &lines[j]) {
            j += 1;
        }
        let run = &lines[i..j];
        if run.len() >= MIN_RUN {
            out.extend(run[..KEEP_HEAD].iter().cloned());
            let mut omitted = 0usize;
            for line in &run[KEEP_HEAD..run.len() - 1] {
                if is_important(line) {
                    if omitted > 0 {
                        out.push(marker(line, omitted));
                        omitted = 0;
                    }
                    out.push(line.clone());
                } else {
                    omitted += 1;
                }
            }
            if omitted > 0 {
                out.push(marker(&run[0], omitted));
            }
            out.push(run[run.len() - 1].clone());
        } else {
            out.extend(run.iter().cloned());
        }
        i = j;
    }
    out
}

fn marker(like: &str, n: usize) -> String {
    let indent: String = like.chars().take_while(|c| c.is_whitespace()).collect();
    format!("{indent}… {n} similar lines omitted")
}

/// Same first word, same number of words, and few differing words once
/// digits are masked.
fn same_shape(a: &str, b: &str) -> bool {
    let (ma, mb) = (mask(a), mask(b));
    let wa: Vec<&str> = ma.split_whitespace().collect();
    let wb: Vec<&str> = mb.split_whitespace().collect();
    if wa.len() < 2 || wa.len() != wb.len() || wa[0] != wb[0] {
        return false;
    }
    let diff = wa.iter().zip(&wb).filter(|(x, y)| x != y).count();
    diff <= (wa.len() / 3).max(1)
}

/// Every run of digits becomes a single `#`.
fn mask(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut in_digits = false;
    for c in s.chars() {
        if c.is_ascii_digit() {
            if !in_digits {
                out.push('#');
            }
            in_digits = true;
        } else {
            out.push(c);
            in_digits = false;
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn v(s: &str) -> Vec<String> {
        s.lines().map(String::from).collect()
    }

    #[test]
    fn exact_counts_repeats() {
        assert_eq!(exact(v("a\nb\nb\nb\nc")), vec!["a", "b  [×3]", "c"]);
    }

    #[test]
    fn similar_keeps_examples_and_errors() {
        let mut input: Vec<String> = (0..20).map(|n| format!("   Compiling crate{n} v1.0.{n} ok")).collect();
        input[10] = "   Compiling crate10 v1.0.10 failed".to_string();
        let out = similar(input);
        assert_eq!(out[0], "   Compiling crate0 v1.0.0 ok");
        assert!(out.contains(&"   Compiling crate10 v1.0.10 failed".to_string()));
        assert!(out.iter().any(|l| l.contains("similar lines omitted")));
        assert_eq!(out.last().unwrap(), "   Compiling crate19 v1.0.19 ok");
        assert!(out.len() < 10, "{out:?}");
    }

    #[test]
    fn short_runs_untouched() {
        let input = v("ok 1 a\nok 2 b\nok 3 c");
        assert_eq!(similar(input.clone()), input);
    }
}
