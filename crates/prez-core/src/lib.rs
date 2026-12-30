// PREZ: token-saving output compression for AI coding agents.
// Copyright (c) 2026 Hadi Sarhangi Fard
// GitHub: https://github.com/Hadifard · LinkedIn: https://www.linkedin.com/in/hadi-sarhangi-fard-mech-eng
// Project: https://github.com/Hadifard/prez-ai · SPDX-License-Identifier: MIT

//! prez-core: generic output compression for LLM context windows.
//!
//! Pipeline:
//! 1. `ansi::clean`        escapes, `\r` redraws, control chars        (lossless for meaning)
//!    `filters::apply`     command-aware noise removal / reformatting (see filters.rs)
//! 2. normalise            trailing spaces, blank-line runs            (lossless)
//! 3. `stack::fold`        library stack frames                        (lossy, low value)
//! 4. `collapse::exact`    identical consecutive lines → count         (lossless)
//! 5. `collapse::similar`  only when over budget                       (lossy)
//! 6. `budget::fit`        head + tail + important lines               (lossy)
//!
//! Guarantee: the result is never larger than the input. When the input was
//! smaller, the original is returned unchanged.

pub mod ansi;
pub mod budget;
pub mod collapse;
pub mod filters;
pub mod settings;
pub mod account;
pub mod signal;
pub mod stack;
pub mod tokens;

pub use tokens::estimate;

#[derive(Debug, Clone)]
pub struct Options {
    /// Token budget for the compressed text.
    pub max_tokens: usize,
    /// The shell command that produced the text; selects command filters.
    pub command: String,
    /// Compression level 1-5 (see `settings::LEVELS`).
    pub level: u8,
    /// Text the model may read as file content (`cat`, `sed -n`, `head`…):
    /// no filters and no merging of lines, so every line it sees is the
    /// file's own line. Only a cut from the middle, marked, when too long.
    pub exact: bool,
}

impl Default for Options {
    fn default() -> Self {
        Self { max_tokens: 1200, command: String::new(), level: settings::RECOMMENDED_LEVEL, exact: false }
    }
}

#[derive(Debug, Clone)]
pub struct Output {
    pub text: String,
    /// True when information was dropped (not just reformatted); the caller
    /// should keep the original so it can be recovered.
    pub lossy: bool,
    pub tokens_in: usize,
    pub tokens_out: usize,
    /// Tokens removed by each stage, in pipeline order (only stages that removed something).
    pub stages: Vec<(&'static str, usize)>,
}

/// Stage names, in pipeline order.
pub const STAGES: &[&str] = &["ansi", "filter", "whitespace", "stack", "dedupe", "similar", "budget"];

pub fn compress(input: &str, opts: &Options) -> Output {
    let tokens_in = estimate(input);
    let mut tracker = Tracker::new(tokens_in);
    if opts.exact {
        return exact(input, opts, tokens_in, tracker);
    }

    let cleaned = ansi::clean(input);
    tracker.step("ansi", estimate(&cleaned));
    let cleaned = if opts.command.is_empty() { cleaned } else { filters::apply(&opts.command, &cleaned, opts.level) };
    tracker.step("filter", estimate(&cleaned));

    let lines = normalise(&cleaned);
    tracker.step("whitespace", total_cost(&lines));
    let (lines, folded) = stack::fold(lines);
    tracker.step("stack", total_cost(&lines));
    let lines = collapse::exact(lines);
    tracker.step("dedupe", total_cost(&lines));

    let mut lossy = folded;
    let lines = if total_cost(&lines) > opts.max_tokens {
        lossy = true;
        let lines = collapse::similar(lines);
        tracker.step("similar", total_cost(&lines));
        let lines = budget::fit(lines, opts.max_tokens).0;
        tracker.step("budget", total_cost(&lines));
        lines
    } else {
        lines
    };

    finish(input, lines, lossy, tokens_in, tracker)
}

/// File content: colours and trailing spaces go, blank-line runs shrink to
/// one, and a too-long text loses its middle (marked). No line is altered.
fn exact(input: &str, opts: &Options, tokens_in: usize, mut tracker: Tracker) -> Output {
    let cleaned = ansi::clean(input);
    tracker.step("ansi", estimate(&cleaned));
    let lines = normalise(&cleaned);
    tracker.step("whitespace", total_cost(&lines));
    let (lines, cut) = budget::cut_middle(lines, opts.max_tokens);
    tracker.step("budget", total_cost(&lines));
    finish(input, lines, cut, tokens_in, tracker)
}

fn finish(input: &str, lines: Vec<String>, lossy: bool, tokens_in: usize, tracker: Tracker) -> Output {
    let mut text = lines.join("\n");
    if input.ends_with('\n') && !text.is_empty() {
        text.push('\n');
    }
    let tokens_out = estimate(&text);
    if tokens_out >= tokens_in {
        return Output { text: input.to_string(), lossy: false, tokens_in, tokens_out: tokens_in, stages: Vec::new() };
    }
    Output { text, lossy, tokens_in, tokens_out, stages: tracker.finish(tokens_in - tokens_out) }
}

/// Attributes the total saving to stages by how much each one shrank the text.
struct Tracker {
    last: usize,
    raw: Vec<(&'static str, usize)>,
}

impl Tracker {
    fn new(start: usize) -> Self {
        Self { last: start, raw: Vec::new() }
    }

    fn step(&mut self, name: &'static str, now: usize) {
        if now < self.last {
            self.raw.push((name, self.last - now));
        }
        self.last = now;
    }

    /// Scale so the parts add up to the real saving (estimates per line and
    /// per text differ slightly).
    fn finish(self, saved: usize) -> Vec<(&'static str, usize)> {
        let sum: usize = self.raw.iter().map(|(_, n)| n).sum();
        if sum == 0 {
            return Vec::new();
        }
        let mut out: Vec<(&'static str, usize)> =
            self.raw.iter().map(|(name, n)| (*name, n * saved / sum)).filter(|(_, n)| *n > 0).collect();
        let assigned: usize = out.iter().map(|(_, n)| n).sum();
        if let Some(biggest) = out.iter_mut().max_by_key(|(_, n)| *n) {
            biggest.1 += saved - assigned;
        }
        out
    }
}

fn normalise(s: &str) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for line in s.lines() {
        let line = line.trim_end();
        if line.is_empty() && out.last().is_none_or(|l| l.is_empty()) {
            continue;
        }
        out.push(line.to_string());
    }
    while out.last().is_some_and(|l| l.is_empty()) {
        out.pop();
    }
    out
}

fn total_cost(lines: &[String]) -> usize {
    lines.iter().map(|l| estimate(l) + 1).sum()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn exact_keeps_every_line_it_shows() {
        let code: String = (0..400).map(|i| format!("    x_{i} = compute(x_{}, 1)  \n\n\n", i % 7)).collect();
        let out = compress(&code, &Options { max_tokens: 600, exact: true, command: "sed -n 1,400p a.py".into(), ..Options::default() });
        assert!(out.lossy && out.tokens_out <= 700, "{}", out.tokens_out);
        let shown: Vec<&str> = out.text.lines().filter(|l| !l.is_empty() && !l.starts_with("… [")).collect();
        assert!(shown.iter().all(|l| code.contains(&format!("{l}  \n"))), "lines are unchanged");
        assert!(out.text.contains("x_0 = ") && out.text.contains("x_399 = ") && out.text.contains("lines omitted"));
        let short = compress("a = 1\n\n\n\nb = 2\n", &Options { exact: true, ..Options::default() });
        assert_eq!(short.text, "a = 1\n\nb = 2\n");
        assert!(!short.lossy);
    }

    #[test]
    fn never_larger() {
        let out = compress("ok\n", &Options::default());
        assert_eq!(out.text, "ok\n");
        assert!(!out.lossy);
    }

    #[test]
    fn noisy_build_shrinks_and_keeps_error() {
        let mut s = String::new();
        for i in 0..300 {
            s.push_str(&format!("\x1b[32m   Compiling\x1b[0m dep{i} v0.{i}.0\n"));
        }
        s.push_str("\x1b[31merror[E0308]\x1b[0m: mismatched types\n  --> src/main.rs:4:5\n");
        let out = compress(&s, &Options { max_tokens: 400, ..Options::default() });
        assert!(out.lossy);
        assert!(out.text.contains("error[E0308]: mismatched types"));
        assert!(out.text.contains("--> src/main.rs:4:5"));
        assert!(out.tokens_out * 4 < out.tokens_in, "{} -> {}", out.tokens_in, out.tokens_out);
        let staged: usize = out.stages.iter().map(|(_, n)| n).sum();
        assert_eq!(staged, out.tokens_in - out.tokens_out);
        assert!(out.stages.iter().any(|(n, _)| *n == "ansi"));
    }

    #[test]
    fn small_output_only_loses_noise() {
        let out = compress("\x1b[1mhello\x1b[0m\n\n\n\nworld   \n", &Options::default());
        assert_eq!(out.text, "hello\n\nworld\n");
        assert!(!out.lossy);
    }
}
