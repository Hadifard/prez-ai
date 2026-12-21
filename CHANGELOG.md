# Changelog

PREZ by Hadi Sarhangi Fard · https://github.com/Hadifard/prez-ai

## 0.1.0 (2026-12-21)

First public release.

- `prez` command-line tool for Windows, macOS and Linux: `run`, `compress`, `show`, `count`, `gain`, `init`.
- Claude Code integration through a `PostToolUse` hook: Bash, PowerShell, Grep and log/data Reads are compressed
  transparently; commands, exit codes and permissions are untouched.
- `prez init --agent` for Codex CLI, Gemini CLI, Cursor, GitHub Copilot, Windsurf and any `AGENTS.md` agent.
- Per-command filters: git, cargo, npm/pnpm/yarn/jest/vitest, pytest, pip, ls/dir/Get-ChildItem, grep/rg/findstr,
  find/fd, docker, kubectl, PowerShell tables, Python output.
- Generic stages: ANSI and progress bars, blank lines, library stack frames, repeated and similar lines,
  repeated outputs within a session, and a token budget with the full text kept (`prez show <id>`).
- Five compression levels (L2 Balanced, 1,200 tokens per output, recommended).
- Windows dashboard with tray icon: live savings, process diagram with level handwheel and bypass valve,
  usage and per-command charts; starts with Claude and with Windows.
- Reproducible benchmark (`bench/`): 83.2% fewer tokens at L2 on 24 everyday commands.
