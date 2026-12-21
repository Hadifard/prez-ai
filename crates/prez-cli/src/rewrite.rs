// PREZ: token-saving output compression for AI coding agents.
// Copyright (c) 2026 Hadi Sarhangi Fard
// GitHub: https://github.com/Hadifard · LinkedIn: https://www.linkedin.com/in/hadi-sarhangi-fard-mech-eng
// Project: https://github.com/Hadifard/prez-ai · SPDX-License-Identifier: MIT

//! Decide whether, and how, to route a shell command through `prez run`.
//!
//! Conservative by design: a command is only rewritten when every part of
//! it is understood. Anything with pipes, redirects (other than `2>&1`),
//! subshells, heredocs or background jobs is left exactly as it was, so the
//! command's meaning can never change. Only known noisy tools are wrapped,
//! and long-running or interactive forms of them are skipped.
//!
//! The original text of each command is kept byte for byte; prez only
//! inserts `<prez> run -- ` in front of it, so quoting is never re-done.

/// Rewrite `cmd`, using `prez` (already shell-quoted) as the program to call.
/// Returns None when the command should run untouched.
pub fn rewrite(cmd: &str, prez: &str) -> Option<String> {
    let segments = split(cmd)?;
    let mut out = String::with_capacity(cmd.len() + 32);
    let mut changed = false;
    let mut last = 0;
    for seg in &segments {
        if let Some(at) = wrap_point(&cmd[seg.start..seg.end]) {
            let insert = seg.start + at;
            out.push_str(&cmd[last..insert]);
            out.push_str(prez);
            out.push_str(" run -- ");
            last = insert;
            changed = true;
        }
    }
    out.push_str(&cmd[last..]);
    changed.then_some(out)
}

struct Segment {
    start: usize,
    end: usize,
}

/// Split on top-level `&&`, `||`, `;` and newlines. None if the command
/// uses anything we do not rewrite through.
fn split(cmd: &str) -> Option<Vec<Segment>> {
    let b = cmd.as_bytes();
    let mut segs = Vec::new();
    let mut start = 0;
    let mut i = 0;
    let (mut sq, mut dq) = (false, false);
    while i < b.len() {
        let c = b[i];
        if sq {
            if c == b'\'' {
                sq = false;
            }
            i += 1;
            continue;
        }
        if c == b'\\' {
            i += 2;
            continue;
        }
        if dq {
            if c == b'"' {
                dq = false;
            }
            i += 1;
            continue;
        }
        match c {
            b'\'' => sq = true,
            b'"' => dq = true,
            b'#' if i == 0 || b[i - 1].is_ascii_whitespace() => return None, // comments: keep it simple
            b'`' | b'(' | b')' | b'{' | b'}' | b'<' => return None,
            b'$' if b.get(i + 1) == Some(&b'(') => return None,
            b'>' => {
                // Only `2>&1` is allowed: prez captures both streams anyway.
                if i >= 1 && b[i - 1] == b'2' && b.get(i + 1) == Some(&b'&') && b.get(i + 2) == Some(&b'1') {
                    i += 3;
                    continue;
                }
                return None;
            }
            b'|' => {
                if b.get(i + 1) == Some(&b'|') {
                    segs.push(Segment { start, end: i });
                    i += 2;
                    start = i;
                    continue;
                }
                return None; // pipe: the next program would see compressed text
            }
            b'&' => {
                if b.get(i + 1) == Some(&b'&') {
                    segs.push(Segment { start, end: i });
                    i += 2;
                    start = i;
                    continue;
                }
                return None; // background job
            }
            b';' | b'\n' => {
                segs.push(Segment { start, end: i });
                start = i + 1;
            }
            _ => {}
        }
        i += 1;
    }
    if sq || dq {
        return None;
    }
    segs.push(Segment { start, end: b.len() });
    Some(segs)
}

/// Shell words of a segment with their byte offsets (quotes kept in place).
fn words(seg: &str) -> Vec<(usize, String)> {
    let b = seg.as_bytes();
    let mut out = Vec::new();
    let mut i = 0;
    while i < b.len() {
        while i < b.len() && b[i].is_ascii_whitespace() {
            i += 1;
        }
        if i >= b.len() {
            break;
        }
        let start = i;
        let mut word = String::new();
        let (mut sq, mut dq) = (false, false);
        while i < b.len() && (sq || dq || !b[i].is_ascii_whitespace()) {
            let c = b[i];
            match c {
                b'\'' if !dq => sq = !sq,
                b'"' if !sq => dq = !dq,
                b'\\' if !sq && i + 1 < b.len() => {
                    i += 1;
                    word.push(b[i] as char);
                }
                _ => word.push(c as char),
            }
            i += 1;
        }
        out.push((start, word));
    }
    out
}

/// Byte offset inside `seg` where `prez run -- ` should be inserted, if this
/// command should be wrapped.
fn wrap_point(seg: &str) -> Option<usize> {
    let ws = words(seg);
    let mut idx = 0;
    while idx < ws.len() && is_assignment(&ws[idx].1) {
        idx += 1;
    }
    let (at, prog_word) = ws.get(idx)?;
    let args: Vec<&str> = ws[idx + 1..].iter().map(|(_, w)| w.as_str()).collect();
    let prog = program_name(prog_word);
    should_wrap(&prog, &args).then_some(*at)
}

fn is_assignment(w: &str) -> bool {
    match w.split_once('=') {
        Some((name, _)) => !name.is_empty() && name.chars().all(|c| c.is_ascii_alphanumeric() || c == '_') && !name.starts_with(|c: char| c.is_ascii_digit()),
        None => false,
    }
}

fn program_name(w: &str) -> String {
    let base = w.rsplit(['/', '\\']).next().unwrap_or(w).to_ascii_lowercase();
    for ext in [".exe", ".cmd", ".bat"] {
        if let Some(stem) = base.strip_suffix(ext) {
            return stem.to_string();
        }
    }
    base
}

/// Flags that mean "keep running" or "interactive" for most tools.
const LIVE_FLAGS: &[&str] = &["-f", "--follow", "-w", "--watch", "-i", "--interactive", "-it", "-ti"];

fn should_wrap(prog: &str, args: &[&str]) -> bool {
    let sub = args.iter().find(|a| !a.starts_with('-')).copied().unwrap_or("");
    let has = |flags: &[&str]| args.iter().any(|a| flags.contains(a));

    match prog {
        "git" => {
            if has(LIVE_FLAGS) || has(&["--edit", "-e", "-p", "--patch"]) {
                return false;
            }
            match sub {
                "" | "mergetool" | "difftool" | "gui" | "gitk" | "daemon" | "instaweb" | "credential" | "help" => false,
                // `git commit` without -m/-F/--no-edit would open an editor.
                "commit" => has(&["-m", "-F", "--message", "--file", "--no-edit", "-C"]) || args.iter().any(|a| a.starts_with("-m") || a.starts_with("--message=") || a.starts_with("-am")),
                _ => true,
            }
        }
        "cargo" => !has(LIVE_FLAGS) && matches!(sub, "build" | "check" | "test" | "clippy" | "fmt" | "doc" | "tree" | "update" | "install" | "nextest" | "bench" | "metadata" | "fetch" | "audit" | "outdated"),
        "npm" | "pnpm" | "yarn" | "bun" => {
            if has(LIVE_FLAGS) {
                return false;
            }
            match sub {
                "install" | "i" | "ci" | "add" | "remove" | "uninstall" | "update" | "outdated" | "ls" | "list" | "audit" | "test" | "t" | "build" | "lint" | "pack" | "why" => true,
                // `npm run <script>`: only scripts that finish.
                "run" | "run-script" => args.iter().filter(|a| !a.starts_with('-')).nth(1).is_some_and(|s| finite_script(s)),
                s => prog != "npm" && finite_script(s),
            }
        }
        "npx" | "pnpx" | "bunx" => {
            let tool = sub;
            !has(LIVE_FLAGS) && matches!(tool, "jest" | "vitest" | "tsc" | "eslint" | "prettier" | "playwright" | "mocha" | "biome" | "oxlint" | "stylelint")
                && !(tool == "vitest" && !args.contains(&"run"))
        }
        "tsc" | "eslint" | "prettier" | "jest" | "mocha" | "biome" | "oxlint" | "stylelint" => !has(LIVE_FLAGS),
        "vitest" => args.contains(&"run"),
        "pytest" | "py.test" | "tox" | "nox" | "ruff" | "mypy" | "pyright" | "pylint" | "flake8" | "black" | "isort" | "bandit" => !has(LIVE_FLAGS),
        "pip" | "pip3" | "uv" | "poetry" | "pdm" | "conda" | "mamba" => {
            !has(LIVE_FLAGS) && !matches!(sub, "" | "run" | "shell" | "venv" | "init" | "new")
        }
        "python" | "python3" | "py" => {
            // Only `python -m <known tool>`.
            let m = args.iter().position(|a| *a == "-m");
            m.and_then(|i| args.get(i + 1)).is_some_and(|t| {
                matches!(*t, "pytest" | "pip" | "mypy" | "ruff" | "unittest" | "black" | "pylint" | "flake8" | "tox" | "compileall")
            })
        }
        "go" => !has(LIVE_FLAGS) && matches!(sub, "build" | "test" | "vet" | "mod" | "get" | "install" | "list" | "generate"),
        "golangci-lint" | "staticcheck" => true,
        "make" | "cmake" | "ninja" | "msbuild" | "gradle" | "gradlew" | "mvn" | "mvnw" | "ant" | "bazel" | "sbt" => {
            !has(LIVE_FLAGS) && !has(&["--continuous", "-t", "run", "bootRun", "spring-boot:run"])
        }
        "dotnet" => !has(LIVE_FLAGS) && matches!(sub, "build" | "test" | "restore" | "publish" | "pack" | "list" | "format"),
        "docker" | "podman" => !has(LIVE_FLAGS) && matches!(sub, "build" | "ps" | "images" | "pull" | "push" | "inspect" | "compose" if !args.contains(&"up") || args.contains(&"-d")),
        "kubectl" | "helm" => !has(LIVE_FLAGS) && matches!(sub, "get" | "describe" | "apply" | "delete" | "rollout" | "top" | "list" | "status" | "install" | "upgrade" | "template" | "diff"),
        "terraform" | "tofu" => !has(LIVE_FLAGS) && matches!(sub, "plan" | "validate" | "init" | "fmt" | "show" | "providers" | "output"),
        "gh" => !has(LIVE_FLAGS) && matches!(sub, "pr" | "issue" | "run" | "repo" | "release" | "api" | "search" | "workflow") && !args.contains(&"watch"),
        "ls" | "tree" | "find" | "fd" | "grep" | "rg" | "ag" | "du" | "dir" => true,
        "bundle" | "rake" | "rspec" | "rubocop" | "composer" | "phpunit" | "phpstan" | "mix" | "flutter" | "dart" | "swift" | "xcodebuild" | "zig" => {
            !has(LIVE_FLAGS) && !matches!(sub, "run" | "server" | "s" | "console" | "c" | "attach" | "serve" | "repl")
        }
        _ => false,
    }
}

/// Script names that usually finish (not dev servers or watchers).
fn finite_script(s: &str) -> bool {
    let s = s.to_ascii_lowercase();
    let live = ["dev", "start", "serve", "watch", "preview", "storybook"];
    if live.iter().any(|l| s == *l || s.starts_with(&format!("{l}:")) || s.ends_with(&format!(":{l}"))) {
        return false;
    }
    ["test", "build", "lint", "check", "typecheck", "type-check", "format", "fmt", "ci", "compile", "e2e", "coverage", "validate"]
        .iter()
        .any(|k| s == *k || s.starts_with(&format!("{k}:")) || s.contains(k))
}

#[cfg(test)]
mod tests {
    use super::*;

    const S: &str = "'/x/prez'";

    fn rw(c: &str) -> Option<String> {
        rewrite(c, S)
    }

    #[test]
    fn wraps_simple_commands() {
        assert_eq!(rw("git status").as_deref(), Some("'/x/prez' run -- git status"));
        assert_eq!(rw("cargo test -p core 2>&1").as_deref(), Some("'/x/prez' run -- cargo test -p core 2>&1"));
        assert_eq!(rw("python -m pytest -q").as_deref(), Some("'/x/prez' run -- python -m pytest -q"));
    }

    #[test]
    fn keeps_quotes_verbatim() {
        assert_eq!(
            rw(r#"git commit -m "fix: it's done && more""#).as_deref(),
            Some(r#"'/x/prez' run -- git commit -m "fix: it's done && more""#)
        );
    }

    #[test]
    fn wraps_each_part_of_a_chain() {
        assert_eq!(
            rw("cd app && npm test; git status").as_deref(),
            Some("cd app && '/x/prez' run -- npm test; '/x/prez' run -- git status")
        );
    }

    #[test]
    fn keeps_env_prefix_in_front() {
        assert_eq!(rw("RUST_LOG=debug cargo test").as_deref(), Some("RUST_LOG=debug '/x/prez' run -- cargo test"));
    }

    #[test]
    fn leaves_unsafe_shapes_alone() {
        for c in [
            "git log | head -5",
            "cargo build > out.txt",
            "npm test &",
            "echo $(git rev-parse HEAD)",
            "git diff `cat x`",
            "(cd a && make)",
            "cat <<EOF\nx\nEOF",
            "pytest 'unterminated",
        ] {
            assert_eq!(rw(c), None, "{c}");
        }
    }

    #[test]
    fn leaves_live_and_unknown_commands_alone() {
        for c in [
            "npm run dev",
            "npm start",
            "cargo run",
            "cargo watch -x test",
            "git commit",
            "git rebase -i HEAD~3",
            "git add -p",
            "kubectl logs -f pod",
            "vitest",
            "python script.py",
            "cat README.md",
            "echo hi",
            "prez run -- git status",
            "rtk git status",
            "docker compose up",
        ] {
            assert_eq!(rw(c), None, "{c}");
        }
    }

    #[test]
    fn finite_npm_scripts_are_wrapped() {
        assert!(rw("npm run build").is_some());
        assert!(rw("pnpm test:unit").is_some());
        assert!(rw("yarn lint").is_some());
        assert!(rw("npm run dev:server").is_none());
    }

    #[test]
    fn windows_style_program_paths() {
        assert!(rw(r"C:/tools/git.exe status").is_some());
    }
}
