// PREZ: token-saving output compression for AI coding agents.
// Copyright (c) 2026 Hadi Sarhangi Fard
// GitHub: https://github.com/Hadifard · LinkedIn: https://www.linkedin.com/in/hadi-sarhangi-fard-mech-eng
// Project: https://github.com/Hadifard/prez-ai · SPDX-License-Identifier: MIT

mod agents;
mod hook;
mod hosts;
mod init;
mod rewrite;
mod store;

use clap::{Parser, Subcommand};
use prez_core::settings::Config;
use prez_core::{compress, estimate, Options};
use std::collections::HashMap;
use std::io::{self, Read, Write};
use std::process::{Command, ExitCode, Stdio};

#[derive(Parser)]
#[command(name = "prez", version, about = "PREZ: compress command output and text before an AI model reads it", after_help = "By Hadi Sarhangi Fard · https://github.com/Hadifard/prez-ai · https://www.linkedin.com/in/hadi-sarhangi-fard-mech-eng")]
struct Cli {
    #[command(subcommand)]
    cmd: Cmd,
}

#[derive(Subcommand)]
enum Cmd {
    /// Run a command and print its compressed output (exit code is preserved).
    Run {
        /// Token budget for stdout (stderr gets half).
        /// Token budget (default: from the compression level in PREZ settings).
        #[arg(long)]
        max_tokens: Option<usize>,
        /// The command and its arguments.
        #[arg(trailing_var_arg = true, allow_hyphen_values = true, required = true)]
        command: Vec<String>,
    },
    /// Compress a file, or stdin, and print the result.
    Compress {
        file: Option<String>,
        /// Token budget (default: from the compression level in PREZ settings).
        #[arg(long)]
        max_tokens: Option<usize>,
    },
    /// Print the full output that a compressed result refers to.
    Show { id: String },
    /// Estimate the tokens in a file, or stdin.
    Count { file: Option<String> },
    /// Show how many tokens prez has saved.
    Gain,
    /// Hook entry points, called by the agents, not by hand: post/pre/session for Claude Code,
    /// codex, copilot and antigravity for those agents.
    Hook {
        #[arg(value_parser = ["post", "pre", "session", "codex", "copilot", "antigravity"])]
        kind: String,
    },
    /// Install the Claude Code hooks (or remove them with --uninstall).
    Init {
        /// Install into ./.claude/settings.local.json instead of the user settings.
        #[arg(long)]
        project: bool,
        /// Use this settings file.
        #[arg(long)]
        settings: Option<std::path::PathBuf>,
        /// Also rewrite known build/test commands through `prez run`, so failing runs are compressed too.
        #[arg(long)]
        rewrite: bool,
        /// Set up another agent instead of Claude Code. codex (OpenAI Codex CLI and app), copilot
        /// (GitHub Copilot CLI) and antigravity or gemini (Google Antigravity) get hooks that compress
        /// shell output. cursor, windsurf and agents (AGENTS.md) get an instruction block in the
        /// current folder that asks the agent to use `prez run` (also gemini-md, copilot-vscode).
        #[arg(long)]
        agent: Option<String>,
        #[arg(long)]
        uninstall: bool,
    },
}

fn main() -> ExitCode {
    match Cli::parse().cmd {
        Cmd::Run { max_tokens, command } => run(&command, max_tokens),
        Cmd::Compress { file, max_tokens } => match read_input(file.as_deref()) {
            Ok(text) => {
                let max_tokens = max_tokens.unwrap_or_else(|| Config::load().budget());
                let out = compress(&text, &Options { max_tokens, ..Options::default() });
                let mut body = out.text;
                if out.lossy {
                    if let Ok(id) = store::save_blob(&text) {
                        body.push_str(&note(out.tokens_in, out.tokens_out, &id));
                    }
                }
                let cwd = std::env::current_dir().map(|d| d.display().to_string()).unwrap_or_default();
                store::record("compress", out.tokens_in, estimate(&body), store::Extra { source: "compress", project: &cwd, stages: &out.stages });
                print!("{body}");
                ExitCode::SUCCESS
            }
            Err(e) => fail(&e.to_string()),
        },
        Cmd::Show { id } => match store::load_blob(&id) {
            Ok(text) => {
                print!("{text}");
                ExitCode::SUCCESS
            }
            Err(e) => fail(&format!("no stored output with id {id}: {e}")),
        },
        Cmd::Count { file } => match read_input(file.as_deref()) {
            Ok(text) => {
                println!("{}", estimate(&text));
                ExitCode::SUCCESS
            }
            Err(e) => fail(&e.to_string()),
        },
        Cmd::Gain => {
            gain();
            ExitCode::SUCCESS
        }
        Cmd::Hook { kind } => {
            // Hooks must never break Claude Code: always exit 0.
            match kind.as_str() {
                "pre" => hook::pre(),
                "session" => hook::session(),
                "codex" | "copilot" | "antigravity" => hosts::run(&kind),
                _ => hook::post(),
            }
            ExitCode::SUCCESS
        }
        Cmd::Init { agent: Some(agent), uninstall, .. } if hosts::canonical(&agent).is_some() => {
            match hosts::install(hosts::canonical(&agent).unwrap_or_default(), uninstall) {
                Ok(report) => {
                    println!("{report}");
                    ExitCode::SUCCESS
                }
                Err(e) => fail(&e),
            }
        }
        Cmd::Init { agent: Some(agent), uninstall, .. } if !agent.eq_ignore_ascii_case("claude") => {
            let dir = std::env::current_dir().unwrap_or_default();
            match agents::install(&agent, &dir, uninstall) {
                Ok(report) => {
                    println!("{report}");
                    ExitCode::SUCCESS
                }
                Err(e) => fail(&e),
            }
        }
        Cmd::Init { project, settings, rewrite, uninstall, .. } => {
            prez_core::settings::migrate_legacy();
            let everywhere = !project && settings.is_none() && !uninstall;
            let settings = settings.unwrap_or_else(|| init::default_settings_path(project));
            match init::run(&init::InitOptions { settings, rewrite, uninstall }) {
                Ok(report) => {
                    println!("{report}");
                    if everywhere {
                        hosts::install_found(hosts::HOSTS).iter().for_each(|r| println!("\n{r}"));
                    }
                    ExitCode::SUCCESS
                }
                Err(e) => fail(&e),
            }
        }
    }
}

fn run(command: &[String], max_tokens: Option<usize>) -> ExitCode {
    let config = Config::load();
    let exact = hook::command_kind(&command.join(" ")) == hook::Kind::Exact;
    let max_tokens = max_tokens.unwrap_or_else(|| if exact { config.exact_budget() } else { config.budget() });
    let output = match spawn(command) {
        Ok(o) => o,
        Err(e) => {
            eprintln!("prez: could not run `{}`: {e}", command[0]);
            return ExitCode::from(127);
        }
    };
    let stdout_raw = String::from_utf8_lossy(&output.stdout);
    let stderr_raw = String::from_utf8_lossy(&output.stderr);

    if config.paused {
        let _ = io::stdout().write_all(&output.stdout);
        let _ = io::stderr().write_all(&output.stderr);
        return exit_code(&output.status);
    }
    let opts = |max_tokens| Options { max_tokens, command: command.join(" "), level: config.level, exact };
    let out = compress(&stdout_raw, &opts(max_tokens));
    let err = compress(&stderr_raw, &opts((max_tokens / 2).max(200)));

    let mut stdout_text = out.text;
    if out.lossy || err.lossy {
        let full = if stderr_raw.is_empty() {
            stdout_raw.to_string()
        } else {
            format!("{stdout_raw}\n--- stderr ---\n{stderr_raw}")
        };
        if let Ok(id) = store::save_blob(&full) {
            stdout_text.push_str(&note(out.tokens_in + err.tokens_in, out.tokens_out + err.tokens_out, &id));
        }
    }

    let label = label_of(command);
    let cwd = std::env::current_dir().map(|d| d.display().to_string()).unwrap_or_default();
    let stages: Vec<_> = out.stages.iter().chain(&err.stages).cloned().collect();
    store::record(&label, out.tokens_in + err.tokens_in, estimate(&stdout_text) + err.tokens_out, store::Extra { source: "run", project: &cwd, stages: &stages });

    let _ = io::stdout().write_all(stdout_text.as_bytes());
    let _ = io::stderr().write_all(err.text.as_bytes());
    let _ = io::stdout().flush();

    exit_code(&output.status)
}

fn exit_code(status: &std::process::ExitStatus) -> ExitCode {
    match status.code() {
        Some(0) => ExitCode::SUCCESS,
        Some(c) => ExitCode::from(c.clamp(1, 255) as u8),
        None => ExitCode::from(1),
    }
}

fn spawn(command: &[String]) -> io::Result<std::process::Output> {
    let attempt = Command::new(&command[0])
        .args(&command[1..])
        .stdin(Stdio::inherit())
        .output();
    match attempt {
        // On Windows, npm/yarn/etc. are .cmd scripts that CreateProcess won't find by bare name.
        Err(e) if cfg!(windows) && e.kind() == io::ErrorKind::NotFound => Command::new("cmd")
            .arg("/C")
            .args(command)
            .stdin(Stdio::inherit())
            .output(),
        other => other,
    }
}

/// "git status --short" -> "git status"; "cargo test -p x" -> "cargo test".
fn label_of(command: &[String]) -> String {
    let mut parts = vec![command[0].as_str()];
    if let Some(sub) = command.get(1).filter(|s| !s.starts_with('-')) {
        parts.push(sub);
    }
    parts.join(" ")
}

fn note(before: usize, after: usize, id: &str) -> String {
    format!("\n[prez: ~{before}→~{after} tokens; full output: prez show {id}]\n")
}

fn read_input(file: Option<&str>) -> io::Result<String> {
    match file {
        Some(path) if path != "-" => {
            let bytes = std::fs::read(path)?;
            Ok(String::from_utf8_lossy(&bytes).into_owned())
        }
        _ => {
            let mut bytes = Vec::new();
            io::stdin().read_to_end(&mut bytes)?;
            Ok(String::from_utf8_lossy(&bytes).into_owned())
        }
    }
}

fn gain() {
    let records = store::records();
    if records.is_empty() {
        println!("No data yet. Run commands through `prez run -- <cmd>`.");
        return;
    }
    let before: usize = records.iter().map(|r| r.before).sum();
    let after: usize = records.iter().map(|r| r.after).sum();
    let saved = before.saturating_sub(after);
    println!("Commands: {}", records.len());
    println!("Tokens:   ~{before} → ~{after}  (saved ~{saved}, {:.1}%)", pct(saved, before));
    println!();

    let mut by: HashMap<&str, (usize, usize, usize)> = HashMap::new();
    for r in &records {
        let e = by.entry(r.cmd.as_str()).or_default();
        e.0 += 1;
        e.1 += r.before;
        e.2 += r.after;
    }
    let mut rows: Vec<_> = by.into_iter().collect();
    rows.sort_by_key(|(_, (_, b, a))| std::cmp::Reverse(b.saturating_sub(*a)));
    println!("{:<28} {:>6} {:>10} {:>7}", "command", "runs", "saved", "rate");
    for (cmd, (n, b, a)) in rows.into_iter().take(15) {
        let s = b.saturating_sub(a);
        println!("{:<28} {:>6} {:>10} {:>6.1}%", truncate(cmd, 28), n, s, pct(s, b));
    }
}

fn pct(part: usize, whole: usize) -> f64 {
    if whole == 0 { 0.0 } else { part as f64 * 100.0 / whole as f64 }
}

fn truncate(s: &str, n: usize) -> String {
    if s.chars().count() <= n { s.to_string() } else { s.chars().take(n - 1).collect::<String>() + "…" }
}

fn fail(msg: &str) -> ExitCode {
    eprintln!("prez: {msg}");
    ExitCode::from(1)
}
