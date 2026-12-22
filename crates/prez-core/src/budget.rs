// PREZ: token-saving output compression for AI coding agents.
// Copyright (c) 2026 Hadi Sarhangi Fard
// GitHub: https://github.com/Hadifard · LinkedIn: https://www.linkedin.com/in/hadi-sarhangi-fard-mech-eng
// Project: https://github.com/Hadifard/prez-ai · SPDX-License-Identifier: MIT

//! Fit lines into a token budget: keep the head, the tail, and as many
//! important lines from the middle as fit, in their original order.

use crate::signal::is_important;
use crate::tokens::estimate;

pub fn fit(lines: Vec<String>, max_tokens: usize) -> (Vec<String>, bool) {
    let costs: Vec<usize> = lines.iter().map(|l| estimate(l) + 1).collect();
    let total: usize = costs.iter().sum();
    if total <= max_tokens {
        return (lines, false);
    }

    let n = lines.len();
    let mut keep = vec![false; n];
    let head_budget = max_tokens * 3 / 10;
    let tail_budget = max_tokens * 3 / 10;
    let mut used = 0usize;

    let mut head_end = 0;
    let mut spent = 0;
    while head_end < n && spent + costs[head_end] <= head_budget {
        spent += costs[head_end];
        keep[head_end] = true;
        head_end += 1;
    }
    used += spent;

    let mut tail_start = n;
    spent = 0;
    while tail_start > head_end && spent + costs[tail_start - 1] <= tail_budget {
        tail_start -= 1;
        spent += costs[tail_start];
        keep[tail_start] = true;
    }
    used += spent;

    // Important middle lines, earliest first (first errors are usually the cause).
    let marker_reserve = 12;
    for i in head_end..tail_start {
        if is_important(&lines[i]) && used + costs[i] + marker_reserve <= max_tokens {
            keep[i] = true;
            used += costs[i];
        }
    }

    let mut out = Vec::new();
    let mut omitted = 0usize;
    for (i, line) in lines.into_iter().enumerate() {
        if keep[i] {
            if omitted > 0 {
                out.push(format!("… [{omitted} lines omitted]"));
                omitted = 0;
            }
            out.push(line);
        } else {
            omitted += 1;
        }
    }
    if omitted > 0 {
        out.push(format!("… [{omitted} lines omitted]"));
    }
    (out, true)
}

/// Keep a contiguous head and tail, drop the middle with one marker that
/// says which output lines are gone. For file content, where lines picked
/// from the middle would read as if they were adjacent.
pub fn cut_middle(lines: Vec<String>, max_tokens: usize) -> (Vec<String>, bool) {
    let costs: Vec<usize> = lines.iter().map(|l| estimate(l) + 1).collect();
    if costs.iter().sum::<usize>() <= max_tokens {
        return (lines, false);
    }
    let n = lines.len();
    let (mut head, mut spent) = (0, 0);
    while head < n && spent + costs[head] <= max_tokens * 6 / 10 {
        spent += costs[head];
        head += 1;
    }
    let (mut tail, mut spent) = (n, 0);
    while tail > head && spent + costs[tail - 1] <= max_tokens * 35 / 100 {
        tail -= 1;
        spent += costs[tail];
    }
    if tail <= head {
        return (lines, false);
    }
    let mut out: Vec<String> = lines[..head].to_vec();
    out.push(format!("… [{} lines omitted: output lines {}–{}]", tail - head, head + 1, tail));
    out.extend_from_slice(&lines[tail..]);
    (out, true)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn under_budget_untouched() {
        let lines = vec!["a".to_string(), "b".to_string()];
        assert_eq!(fit(lines.clone(), 100), (lines, false));
    }

    #[test]
    fn keeps_errors_from_middle() {
        let mut lines: Vec<String> = (0..500).map(|i| format!("info line number {i} doing ordinary work")).collect();
        lines[250] = "error: the real cause is here".to_string();
        let (out, cut) = fit(lines, 300);
        assert!(cut);
        assert!(out.contains(&"error: the real cause is here".to_string()));
        assert!(out[0].starts_with("info line number 0"));
        assert!(out.last().unwrap().starts_with("info line number 499"));
        let tokens: usize = out.iter().map(|l| estimate(l) + 1).sum();
        assert!(tokens <= 300 + 40, "{tokens}");
    }
}
