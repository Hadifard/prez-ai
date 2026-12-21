// PREZ: token-saving output compression for AI coding agents.
// Copyright (c) 2026 Hadi Sarhangi Fard
// GitHub: https://github.com/Hadifard · LinkedIn: https://www.linkedin.com/in/hadi-sarhangi-fard-mech-eng
// Project: https://github.com/Hadifard/prez-ai · SPDX-License-Identifier: MIT

//! Fold stack-trace frames that point into libraries, runtimes or the
//! standard library. Frames in the project's own code are kept.

/// Returns the folded lines and whether anything was folded.
pub fn fold(lines: Vec<String>) -> (Vec<String>, bool) {
    let mut out = Vec::with_capacity(lines.len());
    let mut pending: Vec<String> = Vec::new();
    let mut frames = 0usize;
    let mut folded_any = false;

    let mut flush = |out: &mut Vec<String>, pending: &mut Vec<String>, frames: &mut usize| {
        if *frames >= 2 {
            let indent: String = pending[0].chars().take_while(|c| c.is_whitespace()).collect();
            out.push(format!("{indent}… {} library frames hidden", *frames));
            folded_any = true;
        } else {
            out.append(pending);
        }
        pending.clear();
        *frames = 0;
    };

    let mut i = 0;
    while i < lines.len() {
        let line = &lines[i];
        if let Some(width) = lib_frame_width(&lines, i) {
            pending.extend(lines[i..i + width].iter().cloned());
            frames += 1;
            i += width;
            continue;
        }
        flush(&mut out, &mut pending, &mut frames);
        out.push(line.clone());
        i += 1;
    }
    flush(&mut out, &mut pending, &mut frames);
    (out, folded_any)
}

/// If `lines[i]` starts a library frame, how many lines that frame spans.
fn lib_frame_width(lines: &[String], i: usize) -> Option<usize> {
    let l = lines[i].trim_start();

    // JS / Java / Kotlin / .NET: "at ..."
    if let Some(rest) = l.strip_prefix("at ") {
        let lib = rest.contains("node_modules")
            || rest.contains("node:internal")
            || rest.contains("(internal/")
            || rest.contains("<anonymous>")
            || ["java.", "javax.", "jdk.", "sun.", "kotlin.", "kotlinx.", "org.junit.", "org.gradle.",
                "org.springframework.", "System.", "Microsoft.", "NUnit.", "Xunit."]
                .iter()
                .any(|p| rest.starts_with(p));
        return lib.then_some(1);
    }

    // Python: `File "...", line N, in f` + optional source line(s) below.
    if l.starts_with("File \"") {
        let lib = ["site-packages", "dist-packages", "/lib/python", "\\Lib\\", "\\lib\\", "<frozen"]
            .iter()
            .any(|p| l.contains(p));
        if !lib {
            return None;
        }
        let indent = indent_of(&lines[i]);
        let mut width = 1;
        while i + width < lines.len() {
            let next = &lines[i + width];
            let nt = next.trim_start();
            if indent_of(next) > indent && !nt.starts_with("File \"") && !nt.is_empty() {
                width += 1;
            } else {
                break;
            }
        }
        return Some(width);
    }

    // Rust backtrace: "  N: symbol" optionally followed by "at path:line".
    if let Some(sym) = rust_frame_symbol(l) {
        let next_at = lines.get(i + 1).map(|n| n.trim_start()).filter(|n| n.starts_with("at "));
        let lib_sym = ["std::", "core::", "alloc::", "tokio::", "<core::", "<alloc::", "<std::", "__rust", "rust_begin_unwind", "test::", "BaseThreadInitThunk", "RtlUserThreadStart"]
            .iter()
            .any(|p| sym.starts_with(p));
        let lib_path = next_at.is_some_and(|n| {
            n.contains("/rustc/") || n.contains(".cargo/registry") || n.contains(".cargo\\registry") || n.contains("library/std/src") || n.contains("library/core/src")
        });
        if lib_sym || lib_path {
            return Some(if next_at.is_some() { 2 } else { 1 });
        }
    }
    None
}

fn rust_frame_symbol(l: &str) -> Option<&str> {
    let (num, rest) = l.split_once(": ")?;
    (!num.is_empty() && num.chars().all(|c| c.is_ascii_digit())).then_some(rest)
}

fn indent_of(s: &str) -> usize {
    s.chars().take_while(|c| c.is_whitespace()).count()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn v(s: &str) -> Vec<String> {
        s.lines().map(String::from).collect()
    }

    #[test]
    fn folds_node_modules_frames() {
        let input = v("Error: boom\n    at handler (src/app.js:10:5)\n    at a (node_modules/x/i.js:1:1)\n    at b (node_modules/x/i.js:2:1)\n    at c (node:internal/process:3:1)");
        let (out, folded) = fold(input);
        assert!(folded);
        assert_eq!(out, vec!["Error: boom", "    at handler (src/app.js:10:5)", "    … 3 library frames hidden"]);
    }

    #[test]
    fn keeps_single_lib_frame() {
        let input = v("Error\n    at a (node_modules/x/i.js:1:1)\n    at mine (src/a.js:1:1)");
        let (out, folded) = fold(input.clone());
        assert!(!folded);
        assert_eq!(out, input);
    }

    #[test]
    fn folds_python_site_packages_with_source_lines() {
        let input = v("Traceback (most recent call last):\n  File \"/app/main.py\", line 3, in <module>\n    run()\n  File \"/usr/lib/python3.12/site-packages/x.py\", line 9, in run\n    y()\n  File \"/usr/lib/python3.12/site-packages/x.py\", line 12, in y\n    raise ValueError\nValueError: bad");
        let (out, _) = fold(input);
        assert_eq!(out, vec![
            "Traceback (most recent call last):",
            "  File \"/app/main.py\", line 3, in <module>",
            "    run()",
            "  … 2 library frames hidden",
            "ValueError: bad",
        ]);
    }
}
