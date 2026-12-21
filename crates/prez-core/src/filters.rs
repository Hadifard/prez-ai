// PREZ: token-saving output compression for AI coding agents.
// Copyright (c) 2026 Hadi Sarhangi Fard
// GitHub: https://github.com/Hadifard · LinkedIn: https://www.linkedin.com/in/hadi-sarhangi-fard-mech-eng
// Project: https://github.com/Hadifard/prez-ai · SPDX-License-Identifier: MIT

//! Command-aware filters.
//!
//! Each tool prints its own kind of noise: per-crate `Compiling` lines,
//! one line per passing test, git hints, progress bars, `ls -l` permission
//! columns, the same file path repeated on every grep hit. These filters drop
//! or reformat exactly that, based on the programs named in the command line.
//!
//! Rules: a line that looks like an error or a warning is never dropped, and
//! reformatting keeps every name, number and message.

use crate::signal::is_important;
use regex::Regex;
use std::sync::LazyLock;

/// One program of a shell command line, e.g. `git` + `status`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Prog {
    pub name: String,
    pub sub: String,
}

/// Programs that only change the shell state; their output is not what we filter.
const SKIP: &[&str] = &[
    "cd", "set-location", "sl", "pushd", "popd", "export", "set", "source", ".", "sleep", "start-sleep", "true",
    "false", "add-type", "$env",
];
/// Wrappers whose real program is the next word.
const WRAPPERS: &[&str] = &["sudo", "time", "env", "nohup", "command", "exec", "call", "&"];

static SPLIT: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"&&|\|\||[;|\n]").unwrap());

/// The programs a command line runs, in order (shell builtins that only move
/// around or set variables are left out).
pub fn programs(command: &str) -> Vec<Prog> {
    let mut out = Vec::new();
    for seg in SPLIT.split(command) {
        let words: Vec<String> = seg
            .split_whitespace()
            .map(|w| w.trim_matches(['\'', '"', '(', ')', '{', '}', '`']).to_string())
            .filter(|w| !w.is_empty())
            .collect();
        let mut i = 0;
        // Leading `VAR=value` and `$env:X = ...` assignments.
        while i < words.len() && (words[i].contains('=') || words[i].starts_with('$')) {
            if words[i].starts_with('$') {
                i = words.len();
                break;
            }
            i += 1;
        }
        while i < words.len() && WRAPPERS.contains(&words[i].to_ascii_lowercase().as_str()) {
            i += 1;
        }
        let Some(first) = words.get(i) else { continue };
        let mut name = base(first);
        let mut rest = &words[i + 1..];
        // `python -m pytest`, `uv run pytest`, `npx jest`, `poetry run x`.
        if matches!(name.as_str(), "python" | "python3" | "py") {
            if let Some(p) = rest.iter().position(|w| w == "-m") {
                if let Some(m) = rest.get(p + 1) {
                    name = base(m);
                    rest = &rest[p + 2..];
                }
            }
        } else if matches!(name.as_str(), "uv" | "poetry" | "pipenv" | "pdm" | "hatch") && rest.first().is_some_and(|w| w == "run") {
            if let Some(m) = rest.get(1) {
                name = base(m);
                rest = &rest[2..];
            }
        } else if matches!(name.as_str(), "npx" | "bunx" | "pnpx") {
            if let Some(m) = rest.iter().find(|w| !w.starts_with('-')) {
                name = base(m);
            }
        }
        if SKIP.contains(&name.as_str()) {
            continue;
        }
        let sub = rest.iter().find(|w| !w.starts_with('-')).map(|w| w.to_ascii_lowercase()).unwrap_or_default();
        let flags = rest.iter().any(|w| w.eq_ignore_ascii_case("-recurse") || w == "-r" || w == "/s");
        out.push(Prog { name, sub: if flags && sub.is_empty() { "-recurse".into() } else { sub } });
    }
    out
}

fn base(word: &str) -> String {
    let b = word.rsplit(['/', '\\']).next().unwrap_or(word).to_ascii_lowercase();
    for ext in [".exe", ".cmd", ".bat", ".ps1"] {
        if let Some(s) = b.strip_suffix(ext) {
            return s.to_string();
        }
    }
    b
}

/// Apply every filter that matches a program of `command`.
pub fn apply(command: &str, text: &str, level: u8) -> String {
    let progs = programs(command);
    if progs.is_empty() || text.is_empty() {
        return text.to_string();
    }
    let has = |names: &[&str]| progs.iter().any(|p| names.contains(&p.name.as_str()));
    let has_sub = |name: &str, subs: &[&str]| progs.iter().any(|p| p.name == name && subs.contains(&p.sub.as_str()));
    let mut lines: Vec<String> = text.lines().map(str::to_string).collect();

    if has(&["git"]) {
        lines = git(lines, level);
    }
    if has(&["cargo", "rustc"]) {
        lines = cargo(lines);
    }
    if has(&["npm", "pnpm", "yarn", "bun", "jest", "vitest", "node", "deno", "tsc", "eslint", "next", "vite"]) {
        lines = javascript(lines);
    }
    if has(&["pytest", "py.test", "tox", "nox"]) || has_sub("python", &["-m"]) {
        lines = pytest(lines);
    }
    if has(&["pip", "pip3", "uv", "conda", "pipx"]) {
        lines = pip(lines);
    }
    if has(&["python", "python3", "py", "ipython", "jupyter", "pytest", "py.test"]) {
        lines = python(lines, level);
    }
    if has(&["ls", "dir", "get-childitem", "gci", "ll"]) {
        lines = listing(lines, level);
    }
    if has(&["grep", "rg", "ag", "ack", "findstr"]) || has_sub("git", &["grep"]) {
        lines = group_hits(lines, level);
    }
    if has(&["find", "fd", "fdfind"]) || has_sub("git", &["ls-files"]) || progs.iter().any(|p| p.sub == "-recurse") {
        lines = group_paths(lines);
    }
    if has(&[
        "docker", "kubectl", "tasklist", "get-process", "gps", "ps", "get-service", "gsv", "get-ciminstance", "gcim",
        "get-wmiobject", "netstat", "get-nettcpconnection", "wmic", "systeminfo", "get-itemproperty", "format-table",
        "ft", "format-list", "fl", "select-object", "select", "get-scheduledtask", "get-package", "get-module",
        "get-command", "conda", "pip", "pip3", "winget", "choco", "scoop", "sc", "net",
    ]) {
        lines = tables(lines);
    }

    let mut out = lines.join("\n");
    if text.ends_with('\n') && !out.is_empty() {
        out.push('\n');
    }
    out
}

/// Drop lines matching `noise`, unless they carry signal.
fn drop_noise(lines: Vec<String>, noise: &Regex) -> Vec<String> {
    lines.into_iter().filter(|l| !noise.is_match(l) || is_important(l)).collect()
}

// ---------------------------------------------------------------- git

static GIT_HINT: LazyLock<Regex> = LazyLock::new(|| Regex::new(r#"^\s*\(use "git |^\s*\(commit or discard the untracked"#).unwrap());
static GIT_TRAILING_HINT: LazyLock<Regex> = LazyLock::new(|| Regex::new(r#"\s*\(use "git [^)]*\)\s*$"#).unwrap());
static GIT_STATUS: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"^\t(modified|new file|deleted|renamed|copied|typechange|both modified|both added|both deleted|added by us|added by them|deleted by us|deleted by them):\s+(.*)$").unwrap()
});
static GIT_TRANSFER: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"^(remote: )?(Enumerating|Counting|Compressing|Writing|Receiving|Resolving|Unpacking) objects:|^(remote: )?Total \d+ \(delta|^Delta compression using|^(remote: )?Updating files:")
        .unwrap()
});
static GIT_COMMIT: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^commit ([0-9a-f]{40})(.*)$").unwrap());

fn git(lines: Vec<String>, level: u8) -> Vec<String> {
    let lines = drop_noise(lines, &GIT_TRANSFER);
    let lines = git_log(lines, level);
    let lines = git_diff(lines);
    git_status(lines)
}

static BRANCH: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^On branch (\S+)$|^HEAD detached at (\S+)$").unwrap());

/// Long `git status` → porcelain-like lines: `* main`, `M  staged`, ` M changed`, `?? new`.
fn git_status(lines: Vec<String>) -> Vec<String> {
    if !lines.iter().any(|l| BRANCH.is_match(l)) {
        return lines.into_iter().filter(|l| !GIT_HINT.is_match(l)).collect();
    }
    #[derive(PartialEq)]
    enum Sec { None, Staged, Unstaged, Untracked, Unmerged }
    let mut sec = Sec::None;
    let mut out = Vec::with_capacity(lines.len());
    for l in lines {
        if GIT_HINT.is_match(&l) || l.trim().is_empty() {
            continue;
        }
        if let Some(c) = BRANCH.captures(&l) {
            out.push(format!("* {}", c.get(1).or(c.get(2)).map(|m| m.as_str()).unwrap_or("")));
            continue;
        }
        match l.as_str() {
            "Changes to be committed:" => { sec = Sec::Staged; continue }
            "Changes not staged for commit:" => { sec = Sec::Unstaged; continue }
            "Untracked files:" | "Ignored files:" => { sec = Sec::Untracked; continue }
            "Unmerged paths:" => { sec = Sec::Unmerged; continue }
            _ => {}
        }
        if l.starts_with("Your branch is up to date") || l.starts_with("no changes added to commit") {
            continue;
        }
        if let Some(c) = GIT_STATUS.captures(&l) {
            let code = match &c[1] {
                "modified" => "M", "new file" => "A", "deleted" => "D", "renamed" => "R", "copied" => "C",
                "typechange" => "T", "both modified" => "UU", "both added" => "AA", "both deleted" => "DD",
                "added by us" => "AU", "added by them" => "UA", "deleted by us" => "DU", _ => "UD",
            };
            out.push(match sec {
                Sec::Staged => format!("{code}  {}", &c[2]),
                Sec::Unmerged => format!("{code} {}", &c[2]),
                _ => format!(" {code} {}", &c[2]),
            });
            continue;
        }
        if sec == Sec::Untracked && l.starts_with('\t') {
            out.push(format!("?? {}", &l[1..]));
            continue;
        }
        out.push(GIT_TRAILING_HINT.replace(&l, "").into_owned());
    }
    out
}

/// `git log` (medium format) → one line per commit, body indented below.
fn git_log(lines: Vec<String>, level: u8) -> Vec<String> {
    if !lines.iter().any(|l| GIT_COMMIT.is_match(l)) {
        return lines;
    }
    let mut out = Vec::with_capacity(lines.len());
    let mut i = 0;
    while i < lines.len() {
        let Some(c) = GIT_COMMIT.captures(&lines[i]) else {
            out.push(lines[i].clone());
            i += 1;
            continue;
        };
        let sha = c[1][..8].to_string();
        let deco = c[2].trim().to_string();
        i += 1;
        let (mut author, mut date, mut merge) = (String::new(), String::new(), false);
        while i < lines.len() && !lines[i].is_empty() && !lines[i].starts_with("    ") && !GIT_COMMIT.is_match(&lines[i]) {
            let l = &lines[i];
            if let Some(a) = l.strip_prefix("Author:") {
                author = a.split('<').next().unwrap_or("").trim().to_string();
            } else if let Some(d) = l.strip_prefix("Date:") {
                date = short_date(d.trim());
            } else if l.starts_with("Merge:") {
                merge = true;
            } else {
                // Unknown header (e.g. a notes line): keep it.
                out.push(l.clone());
            }
            i += 1;
        }
        let mut body = Vec::new();
        while i < lines.len() && !GIT_COMMIT.is_match(&lines[i]) {
            let l = &lines[i];
            if let Some(b) = l.strip_prefix("    ") {
                body.push(b.to_string());
            } else if !l.is_empty() {
                // `--stat` lines or a diff after the message.
                body.push(format!("\u{0}{l}"));
            }
            i += 1;
        }
        let subject = body.iter().position(|b| !b.trim().is_empty() && !b.starts_with('\u{0}'));
        let mut head = sha;
        if !date.is_empty() {
            head.push(' ');
            head.push_str(&date);
        }
        if !author.is_empty() {
            head.push(' ');
            head.push_str(&author);
        }
        if merge {
            head.push_str(" (merge)");
        }
        if !deco.is_empty() {
            head.push(' ');
            head.push_str(&deco);
        }
        if let Some(s) = subject {
            head.push_str(": ");
            head.push_str(body[s].trim());
        }
        out.push(head);
        let mut kept = 0;
        let mut omitted = 0;
        for (k, b) in body.iter().enumerate() {
            if Some(k) == subject {
                continue;
            }
            if let Some(raw) = b.strip_prefix('\u{0}') {
                out.push(raw.to_string());
                continue;
            }
            let t = b.trim();
            if t.is_empty() {
                continue;
            }
            let trailer = t.starts_with("Co-Authored-By:") || t.starts_with("Signed-off-by:") || t.starts_with("Change-Id:");
            if trailer {
                continue;
            }
            // Level 1 keeps the whole message, 2 the first 3 lines, 3+ only the subject.
            let cap = match level { 0 | 1 => usize::MAX, 2 => 3, _ => 0 };
            if kept >= cap {
                omitted += 1;
                continue;
            }
            kept += 1;
            out.push(format!("  {t}"));
        }
        if omitted > 0 {
            out.push(format!("  [+{omitted} lines]"));
        }
    }
    out
}

/// `Mon Dec 21 05:56:26 2026 +0100` → `2026-12-21 05:56`; other formats unchanged.
fn short_date(d: &str) -> String {
    let p: Vec<&str> = d.split_whitespace().collect();
    const M: [&str; 12] = ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"];
    if p.len() >= 5 {
        if let Some(m) = M.iter().position(|m| *m == p[1]) {
            if let (Ok(day), Some(hm)) = (p[2].parse::<u32>(), p[3].get(..5)) {
                return format!("{}-{:02}-{:02} {hm}", p[4], m + 1, day);
            }
        }
    }
    d.to_string()
}

static DIFF_GIT: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^diff --git a/(.*) b/(.*)$").unwrap());

/// Unified diff headers → one `=== path` line; hunks stay as they are.
fn git_diff(lines: Vec<String>) -> Vec<String> {
    if !lines.iter().any(|l| DIFF_GIT.is_match(l)) {
        return lines;
    }
    let mut out = Vec::with_capacity(lines.len());
    let mut header = false;
    let mut path = String::new();
    let mut i = 0;
    while i < lines.len() {
        let l = &lines[i];
        if let Some(c) = DIFF_GIT.captures(l) {
            header = true;
            path = c[2].to_string();
            i += 1;
            continue;
        }
        if header {
            if l.starts_with("@@") {
                header = false;
            } else if l.starts_with("index ") || l.starts_with("new file mode") || l.starts_with("deleted file mode") {
                i += 1;
                continue;
            } else if l.starts_with("--- ") && lines.get(i + 1).is_some_and(|n| n.starts_with("+++ ")) {
                let old = &l[4..];
                let new = &lines[i + 1][4..];
                let what = if old == "/dev/null" {
                    " (new)"
                } else if new == "/dev/null" {
                    " (deleted)"
                } else {
                    ""
                };
                out.push(format!("=== {path}{what}"));
                i += 2;
                continue;
            } else if l.starts_with("Binary files") || l.starts_with("similarity") || l.starts_with("rename ") || l.starts_with("old mode") || l.starts_with("new mode") {
                if !out.last().is_some_and(|o: &String| o.starts_with("=== ")) {
                    out.push(format!("=== {path}"));
                }
            }
        }
        out.push(l.clone());
        i += 1;
    }
    out
}

// ---------------------------------------------------------------- cargo

static CARGO_NOISE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"^\s{0,12}(Compiling|Checking|Downloaded|Downloading|Fresh|Blocking|Updating|Locking|Adding|Unpacking|Packaging|Verifying|Archiving|Documenting|Updated|Removing|Removed|Installing|Locked|Packaged|Uploading|Uploaded|Waiting|Scraping|Downgrading|Upgrading) \S")
        .unwrap()
});
static TEST_OK: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^test .+ \.\.\. ok$").unwrap());
static TEST_ZEROS: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"; 0 (failed|ignored|measured|filtered out)|; finished in [\d.]+s").unwrap());
static RUNNING_PATH: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^(\s*Running .+?) \([^)]*\)$").unwrap());

fn cargo(lines: Vec<String>) -> Vec<String> {
    let lines = drop_noise(lines, &CARGO_NOISE);
    let lines: Vec<String> = lines.into_iter().filter(|l| !TEST_OK.is_match(l)).collect();
    // Test binaries with no tests: `Running x` / `Doc-tests x`, `running 0 tests`, blank, `test result: ok. 0 passed`.
    let mut out: Vec<String> = Vec::with_capacity(lines.len());
    let mut i = 0;
    while i < lines.len() {
        if lines[i].trim() == "running 0 tests" {
            while out.last().is_some_and(|p| p.trim().is_empty()) {
                out.pop();
            }
            if out.last().is_some_and(|p| {
                let t = p.trim_start();
                t.starts_with("Running ") || t.starts_with("Doc-tests ")
            }) {
                out.pop();
            }
            let mut j = i + 1;
            while j < lines.len() && lines[j].trim().is_empty() {
                j += 1;
            }
            if j < lines.len() && lines[j].starts_with("test result: ok. 0 passed") {
                j += 1;
                while j < lines.len() && lines[j].trim().is_empty() {
                    j += 1;
                }
            }
            i = j;
            continue;
        }
        let l = &lines[i];
        if l.starts_with("test result:") {
            out.push(TEST_ZEROS.replace_all(l, "").into_owned());
        } else if let Some(c) = RUNNING_PATH.captures(l) {
            out.push(c[1].to_string());
        } else if l.trim() == "running 1 test" || l.trim().starts_with("running ") && l.trim().ends_with(" tests") {
            // The result line says how many ran.
        } else {
            out.push(l.clone());
        }
        i += 1;
    }
    out
}

// ---------------------------------------------------------------- javascript

static JS_NOISE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"^\s*(✓|√|✔)\s|^\s*PASS\s|^npm (timing|http|sill|verb)\b|packages are looking for funding|run `npm fund` for details|^\s*[⸨\[][#░▓█=>\-. ]{6,}[⸩\]]|^\s*\d+ (packages|package) (are|is) looking")
        .unwrap()
});

fn javascript(lines: Vec<String>) -> Vec<String> {
    drop_noise(lines, &JS_NOISE)
}

// ---------------------------------------------------------------- pytest

static PYTEST_NOISE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"^(platform \w+ -- Python|rootdir: |plugins: |cachedir: |configfile: |cacheprovider|testpaths: )|^\S+\.py [.sx]+\s*(\[\s*\d+%\])?$|^\S+::\S+.* PASSED(\s+\[\s*\d+%\])?$")
        .unwrap()
});

fn pytest(lines: Vec<String>) -> Vec<String> {
    drop_noise(lines, &PYTEST_NOISE)
}

// ---------------------------------------------------------------- pip

static PIP_NOISE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"^\s*(Collecting|Downloading|Using cached|Obtaining|Preparing metadata|Building wheels? for|Created wheel for|Stored in directory|Getting requirements to build|Installing build dependencies|Installing backend dependencies|Building editable|Looking in indexes|Using legacy|Attempting uninstall|Found existing installation|Uninstalling|Successfully uninstalled)\b|━━|\d+(\.\d+)? [kM]B/s")
        .unwrap()
});
static PIP_TABLE_HEAD: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^Package\s+Version(\s|$)").unwrap());

fn pip(lines: Vec<String>) -> Vec<String> {
    let satisfied = lines.iter().filter(|l| l.starts_with("Requirement already satisfied:")).count();
    let mut lines: Vec<String> = drop_noise(lines, &PIP_NOISE).into_iter().filter(|l| !l.starts_with("Requirement already satisfied:")).collect();
    if satisfied > 0 {
        lines.insert(0, format!("({satisfied} requirements already satisfied)"));
    }
    // `pip list` table → name==version, several per line.
    let Some(h) = lines.iter().position(|l| PIP_TABLE_HEAD.is_match(l)) else { return lines };
    let mut out: Vec<String> = lines[..h].to_vec();
    let mut i = h + 1;
    if lines.get(i).is_some_and(|l| l.starts_with("---")) {
        i += 1;
    }
    let mut pkgs = Vec::new();
    while i < lines.len() {
        let mut w = lines[i].split_whitespace();
        match (w.next(), w.next()) {
            (Some(n), Some(v)) if !lines[i].starts_with(' ') => pkgs.push(format!("{n}=={v}")),
            _ => break,
        }
        i += 1;
    }
    out.push(format!("{} packages:", pkgs.len()));
    for chunk in pkgs.chunks(8) {
        out.push(chunk.join(", "));
    }
    out.extend_from_slice(&lines[i..]);
    out
}

// ---------------------------------------------------------------- listings

static LS_LONG: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"^([-dlcbps])[rwxsStT-]{9}[.@+]?\s+\d+\s+\S+\s+\S+\s+(\S+)\s+(\w{3}\s+\d+\s+[\d:]+|\d{4}-\d\d-\d\d \d\d:\d\d|\+\S+)\s+(.+)$").unwrap()
});
static PS_ROW: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"^([dl\-][a-z\-]{4,5})\s+(\d{1,4}[/.\-]\d{1,2}[/.\-]\d{1,4})\s+(\d{1,2}:\d\d(?:\s?[AP]M)?)\s+(\d+\s+)?(.+)$").unwrap()
});
static PS_HEAD: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^Mode\s+LastWriteTime\s+(Length\s+)?Name\s*$|^-{4}\s+-{13}").unwrap());

/// `ls -l` and PowerShell `Get-ChildItem` → `name/` or `name size date`.
fn listing(lines: Vec<String>, level: u8) -> Vec<String> {
    let mut out = Vec::with_capacity(lines.len());
    for l in lines {
        if l.starts_with("total ") && l[6..].trim().chars().all(|c| c.is_ascii_digit() || c == 'K' || c == 'M') {
            continue;
        }
        if PS_HEAD.is_match(&l) {
            continue;
        }
        if let Some(c) = LS_LONG.captures(&l) {
            let name = &c[4];
            out.push(match &c[1] {
                "d" => format!("{name}/"),
                _ if level >= 2 => format!("{name} {}", &c[2]),
                _ => format!("{name} {} {}", &c[2], c[3].split_whitespace().collect::<Vec<_>>().join(" ")),
            });
            continue;
        }
        if let Some(c) = PS_ROW.captures(&l) {
            let name = c[5].trim_end();
            out.push(if c[1].starts_with('d') {
                format!("{name}/")
            } else {
                let size = c.get(4).map(|m| m.as_str().trim()).unwrap_or("");
                if level >= 2 { format!("{name} {size}") } else { format!("{name} {size} {} {}", &c[2], &c[3]) }
            });
            continue;
        }
        out.push(l);
    }
    out
}

static HIT: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^((?:[A-Za-z]:)?[^:\n]*[^:\n\s]):(\d+)([:\-])(.*)$").unwrap());

/// Longest matched text kept per grep hit, by level; minified files make huge lines.
fn hit_max(level: u8) -> usize {
    match level { 0 | 1 => 1000, 2 => 160, 3 => 110, _ => 80 }
}

/// `path:line:text` hits → the path once, then `  line:text` with the
/// indentation of the text dropped and very long lines cut.
fn group_hits(lines: Vec<String>, level: u8) -> Vec<String> {
    let shorten = |t: &str| -> String {
        let t = t.trim_start();
        let max = hit_max(level);
        if t.chars().count() > max + 20 {
            let head: String = t.chars().take(max).collect();
            format!("{head}… [+{} chars]", t.chars().count() - max)
        } else {
            t.to_string()
        }
    };
    let parsed: Vec<Option<(String, String, String)>> = lines
        .iter()
        .map(|l| HIT.captures(l).map(|c| (c[1].to_string(), format!("{}{}", &c[2], &c[3]), shorten(&c[4]))))
        .collect();
    if parsed.iter().filter(|p| p.is_some()).count() < 4 {
        return lines;
    }
    let mut out = Vec::with_capacity(lines.len());
    let mut i = 0;
    while i < lines.len() {
        let Some((path, _, _)) = &parsed[i] else {
            out.push(lines[i].clone());
            i += 1;
            continue;
        };
        let mut j = i + 1;
        while j < lines.len() && parsed[j].as_ref().is_some_and(|p| &p.0 == path) {
            j += 1;
        }
        if j - i == 1 {
            let p = parsed[i].as_ref().unwrap();
            out.push(format!("{}:{}{}", p.0, p.1, p.2));
        } else {
            out.push(format!("{path}:"));
            for p in parsed[i..j].iter().flatten() {
                out.push(format!("  {}{}", p.1, p.2));
            }
        }
        i = j;
    }
    out
}

/// A list of paths → grouped by folder: `dir/` then its entries on one line.
fn group_paths(lines: Vec<String>) -> Vec<String> {
    let pathlike = |l: &String| !l.is_empty() && !l.contains(": ") && (l.contains('/') || l.contains('\\'));
    let n = lines.iter().filter(|l| pathlike(l)).count();
    if n < 8 || n * 10 < lines.len() * 8 {
        return lines;
    }
    let mut groups: Vec<(String, Vec<String>)> = Vec::new();
    let mut other = Vec::new();
    for l in &lines {
        if !pathlike(l) {
            if !l.is_empty() {
                other.push(l.clone());
            }
            continue;
        }
        let t = l.trim_end_matches(['/', '\\']);
        let cut = t.rfind(['/', '\\']).map(|k| k + 1).unwrap_or(0);
        let (dir, name) = t.split_at(cut);
        match groups.iter_mut().find(|g| g.0 == dir) {
            Some(g) => g.1.push(name.to_string()),
            None => groups.push((dir.to_string(), vec![name.to_string()])),
        }
    }
    let mut out = other;
    for (dir, names) in groups {
        if names.len() == 1 {
            out.push(format!("{dir}{}", names[0]));
            continue;
        }
        for chunk in names.chunks(16) {
            out.push(format!("{dir} {}", chunk.join(", ")));
        }
    }
    out
}

static WIDE_GAP: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(\S) {3,}").unwrap());
static SEPARATOR: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^\s*-{2,}(\s+-{2,})+\s*$|^\s*={3,}(\s+={3,})*\s*$").unwrap());
static LIST_KEY: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^(\S[^:]*?)\s{2,}: ").unwrap());

/// Aligned tables and `Format-List` output: drop column padding and rulers.
fn tables(lines: Vec<String>) -> Vec<String> {
    lines
        .into_iter()
        .filter(|l| !SEPARATOR.is_match(l))
        .map(|l| {
            let l = LIST_KEY.replace(&l, "$1: ").into_owned();
            let indent = l.len() - l.trim_start().len();
            let (lead, body) = l.split_at(indent);
            format!("{lead}{}", WIDE_GAP.replace_all(body, "$1  "))
        })
        .collect()
}

static NP_SCALAR: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"np\.(?:float|int|uint|bool_|str_)\d*\(([^()]*)\)").unwrap());
static LONG_FLOAT: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(^|[^\w.])(-?\d+\.\d{7,})(e[+-]?\d+)?([^\w.]|$)").unwrap());

/// Script output: numpy scalar reprs → plain numbers; from level 2, floats
/// with 7+ decimals → 6 significant digits and wide column padding → 2 spaces.
fn python(lines: Vec<String>, level: u8) -> Vec<String> {
    lines
        .into_iter()
        .map(|l| {
            if is_important(&l) && l.contains("Error") {
                return l;
            }
            let mut l = NP_SCALAR.replace_all(&l, "$1").into_owned();
            if level >= 2 {
                l = LONG_FLOAT
                    .replace_all(&l, |c: &regex::Captures| {
                        let v: f64 = format!("{}{}", &c[2], c.get(3).map_or("", |m| m.as_str())).parse().unwrap_or(0.0);
                        format!("{}{}{}", &c[1], short_float(v), &c[4])
                    })
                    .into_owned();
                if l.matches("   ").count() >= 2 {
                    l = WIDE_GAP.replace_all(&l, "$1  ").into_owned();
                }
            }
            l
        })
        .collect()
}

fn short_float(v: f64) -> String {
    if v == 0.0 || !v.is_finite() {
        return v.to_string();
    }
    let digits = (5 - v.abs().log10().floor() as i32).clamp(0, 12) as usize;
    let s = format!("{v:.digits$}");
    let s = if s.contains('.') { s.trim_end_matches('0').trim_end_matches('.').to_string() } else { s };
    if s.trim_start_matches(['-', '0', '.']).is_empty() { format!("{v:.5e}") } else { s }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn names(cmd: &str) -> Vec<String> {
        programs(cmd).into_iter().map(|p| format!("{} {}", p.name, p.sub).trim().to_string()).collect()
    }

    #[test]
    fn finds_programs() {
        assert_eq!(names(r#"cd "D:/x y" && export PATH="/c/a:$PATH"; cargo build --release 2>&1 | grep -E "^error""#), ["cargo build", "grep ^error"]);
        assert_eq!(names("python -m pytest -q tests"), ["pytest tests"]);
        assert_eq!(names("$env:Path = \"C:\\x;$env:Path\"; Get-ChildItem -Recurse"), ["get-childitem -recurse"]);
        assert_eq!(names("RUST_LOG=1 sudo git status"), ["git status"]);
        assert_eq!(names("C:\\tools\\rg.exe foo"), ["rg foo"]);
    }

    #[test]
    fn git_status_is_compact() {
        let s = "On branch main\nChanges not staged for commit:\n  (use \"git add <file>...\" to update what will be committed)\n  (use \"git restore <file>...\" to discard changes in working directory)\n\tmodified:   src/a.rs\n\tdeleted:    src/b.rs\n\nUntracked files:\n  (use \"git add <file>...\" to include in what will be committed)\n\tnew.txt\n\nno changes added to commit (use \"git add\" and/or \"git commit -a\")\n";
        assert_eq!(apply("git status", s, 2), "* main\n M src/a.rs\n D src/b.rs\n?? new.txt\n");
        let s = "On branch dev\nYour branch is ahead of 'origin/dev' by 2 commits.\n\nChanges to be committed:\n  (use \"git restore --staged <file>...\" to unstage)\n\tnew file:   x.rs\n";
        assert_eq!(apply("git status", s, 2), "* dev\nYour branch is ahead of 'origin/dev' by 2 commits.\nA  x.rs\n");
    }

    #[test]
    fn git_log_one_line_per_commit() {
        let s = "commit 01bd7bc0d1e2f3a4b5c6d7e8f9a0b1c2d3e4f5a6 (HEAD -> main)\nAuthor: Hadi <h@x.com>\nDate:   Mon Dec 21 05:56:26 2026 +0100\n\n    Rename to PREZ\n\n    - more detail\n\n    Co-Authored-By: Claude <c@x.com>\n\ncommit 6b1c8f0d1e2f3a4b5c6d7e8f9a0b1c2d3e4f5a6b\nAuthor: Hadi <h@x.com>\nDate:   Sun Dec 20 10:00:00 2026 +0100\n\n    Initial version\n";
        assert_eq!(
            apply("git log", s, 2),
            "01bd7bc0 2026-12-21 05:56 Hadi (HEAD -> main): Rename to PREZ\n  - more detail\n6b1c8f0d 2026-12-20 10:00 Hadi: Initial version\n"
        );
        assert!(apply("git log", s, 3).contains("Rename to PREZ\n  [+1 lines]\n6b1c8f0d"));
    }

    #[test]
    fn git_diff_headers() {
        let s = "diff --git a/src/a.rs b/src/a.rs\nindex 1234567..89abcde 100644\n--- a/src/a.rs\n+++ b/src/a.rs\n@@ -1,3 +1,3 @@\n fn a() {}\n--- removed comment line\n+fn b() {}\ndiff --git a/n.txt b/n.txt\nnew file mode 100644\nindex 0000000..1111111\n--- /dev/null\n+++ b/n.txt\n@@ -0,0 +1 @@\n+hi\n";
        assert_eq!(
            apply("git diff", s, 2),
            "=== src/a.rs\n@@ -1,3 +1,3 @@\n fn a() {}\n--- removed comment line\n+fn b() {}\n=== n.txt (new)\n@@ -0,0 +1 @@\n+hi\n"
        );
    }

    #[test]
    fn cargo_keeps_errors_and_results() {
        let s = "   Compiling regex v1.0.0\n   Compiling prez-core v0.1.0 (D:\\x)\nwarning: unused import\n  --> src/a.rs:1:5\n    Finished `test` profile in 2.1s\n     Running unittests src\\lib.rs (target\\debug\\deps\\prez_core-1.exe)\n\nrunning 2 tests\ntest a ... ok\ntest b ... FAILED\n\ntest result: FAILED. 1 passed; 1 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.01s\n\n     Running unittests src\\main.rs (target\\debug\\deps\\x-2.exe)\n\nrunning 0 tests\n\ntest result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s\n\n   Doc-tests prez_core\n\nrunning 0 tests\n\ntest result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s\n";
        let out = apply("cargo test", s, 2);
        assert!(!out.contains("Compiling"));
        assert!(out.contains("warning: unused import\n  --> src/a.rs:1:5"));
        assert!(out.contains("test b ... FAILED"));
        assert!(!out.contains("test a ... ok"));
        assert!(out.contains("test result: FAILED. 1 passed; 1 failed\n"), "{out}");
        assert!(!out.contains("running 0 tests") && !out.contains("Doc-tests") && !out.contains("main.rs"), "{out}");
    }

    #[test]
    fn pip_list_and_install() {
        let s = "Package    Version\n---------- -------\nnumpy      2.1.0\nrequests   2.32.3\n";
        assert_eq!(apply("pip list", s, 2), "2 packages:\nnumpy==2.1.0, requests==2.32.3\n");
        let s = "Requirement already satisfied: a in c:\\py\nRequirement already satisfied: b in c:\\py\nCollecting c\n  Downloading c-1.0.whl (10 kB)\nSuccessfully installed c-1.0\n";
        assert_eq!(apply("pip install c", s, 2), "(2 requirements already satisfied)\nSuccessfully installed c-1.0\n");
    }

    #[test]
    fn listings() {
        let s = "total 12\ndrwxr-xr-x 1 Hadi 197121    0 Dec 21 05:56 bin\n-rw-r--r-- 1 Hadi 197121 1234 Dec 21 05:27 stats.jsonl\n";
        assert_eq!(apply("ls -la ~/.prez", s, 2), "bin/\nstats.jsonl 1234\n");
        assert_eq!(apply("ls -la ~/.prez", s, 1), "bin/\nstats.jsonl 1234 Dec 21 05:27\n");
        let s = "\n    Directory: C:\\x\n\nMode                 LastWriteTime         Length Name\n----                 -------------         ------ ----\nd-----        12/21/2026   4:45 AM                bin\n-a----        12/21/2026   5:27 AM            612 stats.jsonl\n";
        assert_eq!(apply("Get-ChildItem C:\\x", s, 2), "\n    Directory: C:\\x\n\nbin/\nstats.jsonl 612\n");
    }

    #[test]
    fn grep_hits_grouped() {
        let s = "src/a.rs:1:use x;\nsrc/a.rs:9:    fn a() {}\nsrc/a.rs:12:fn b() {}\nsrc/b.rs:3:fn c() {}\n";
        assert_eq!(apply("rg -n fn", s, 2), "src/a.rs:\n  1:use x;\n  9:fn a() {}\n  12:fn b() {}\nsrc/b.rs:3:fn c() {}\n");
        let long = format!("a.js:1:{}\na.js:2:x\nb.js:1:y\nb.js:2:z\n", "q".repeat(1000));
        let out = apply("grep -n q *.js", &long, 2);
        assert!(out.contains("… [+840 chars]") && out.len() < 300, "{out}");
    }

    #[test]
    fn paths_grouped() {
        let s: String = (0..10).map(|i| format!("./src/f{i}.rs\n")).collect();
        assert_eq!(apply("find . -name '*.rs'", &s, 2), "./src/ f0.rs, f1.rs, f2.rs, f3.rs, f4.rs, f5.rs, f6.rs, f7.rs, f8.rs, f9.rs\n");
    }

    #[test]
    fn tables_lose_padding() {
        let s = "Name       Id  CPU\n----       --  ---\nclaude   1234  5.2\n\nProcessId      : 15220\nCommandLine    : rtk gain\n";
        assert_eq!(apply("Get-Process | Format-List", s, 2), "Name  Id  CPU\nclaude  1234  5.2\n\nProcessId: 15220\nCommandLine: rtk gain\n");
    }

    #[test]
    fn python_numbers() {
        let s = "hist [(0, 32, np.float64(0.5113)), (3, np.int64(7))] best 0.24118378071297983\nindex8   1.00 P18    16s    0.82 P32\n";
        assert_eq!(apply("python - <<E", s, 2), "hist [(0, 32, 0.5113), (3, 7)] best 0.241184\nindex8  1.00 P18  16s  0.82 P32\n");
        assert_eq!(apply("python x.py", "v=0.24118378071297983\n", 1), "v=0.24118378071297983\n");
        assert_eq!(short_float(1234.567891234), "1234.57");
        assert_eq!(short_float(-0.000012345678), "-0.0000123457");
    }

    #[test]
    fn unknown_commands_untouched() {
        let s = "a   b\n  (use \"git add\")\n";
        assert_eq!(apply("make all", s, 2), s);
        assert_eq!(apply("cd x", s, 2), s);
    }
}
