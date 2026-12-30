<!--
  PREZ: token-saving output compression for AI coding agents.
  Copyright (c) 2026 Hadi Sarhangi Fard
  GitHub: https://github.com/Hadifard · LinkedIn: https://www.linkedin.com/in/hadi-sarhangi-fard-mech-eng

  At every release: replace the installers in the main folder, and the version in the links and names below
  (macOS, Ubuntu / Debian, Fedora), in `prez --version` and in the picture's address.
-->
<h1 align="center"><img src="assets/prez.svg" width="52" align="center" alt="">&nbsp; PREZ</h1>

<p align="center">
  <b>Cuts the tokens your AI coding agent spends reading command output.</b><br>
  <b>Free, for Windows, macOS and Linux.</b><br>
  <b>Works with Claude Code, OpenAI Codex, GitHub Copilot CLI, Google Antigravity and more.</b>
</p>

<p align="center">
  <b>83% fewer tokens</b> on a public benchmark · <b>70%</b> on the outputs it changed in 6 days of real use<br>
  <a href="#before-and-after">See a real before and after</a> · <a href="#connect-your-agent">Connect your agent</a> ·
  <a href="#how-much-it-saves">Benchmark</a>
</p>

<p align="center">
  <a href="https://github.com/Hadifard/prez-ai/releases/latest"><img alt="Release" src="https://img.shields.io/github/v/release/Hadifard/prez-ai?color=13a66b"></a>
  <a href="https://github.com/Hadifard/prez-ai/actions/workflows/ci.yml"><img alt="CI" src="https://github.com/Hadifard/prez-ai/actions/workflows/ci.yml/badge.svg"></a>
  <a href="LICENSE"><img alt="License: MIT" src="https://img.shields.io/badge/license-MIT-blue"></a>
</p>

## Install

**Click the file for your computer. The download starts right away.**

| Your computer | Click to download | Then |
|---|---|---|
| **Windows 10 / 11** (most PCs) | ⬇ [**PREZ-Setup-Windows-x64.exe**](https://github.com/Hadifard/prez-ai/releases/latest/download/PREZ-Setup-Windows-x64.exe) | open it → **Yes** |
| Windows, 32-bit | ⬇ [**PREZ-Setup-Windows-x86.exe**](https://github.com/Hadifard/prez-ai/releases/latest/download/PREZ-Setup-Windows-x86.exe) | open it → **Yes** |
| Windows on ARM (Snapdragon, Surface Pro X) | ⬇ [**PREZ-Setup-Windows-arm64.exe**](https://github.com/Hadifard/prez-ai/releases/latest/download/PREZ-Setup-Windows-arm64.exe) | open it → **Yes** |
| **Mac** (Intel and Apple M1–M4) | ⬇ [**PREZ-0.2.10-macOS.pkg**](https://github.com/Hadifard/prez-ai/releases/download/v0.2.10/PREZ-0.2.10-macOS.pkg) | open it; if macOS blocks it: right-click → **Open** |
| **Linux**, any distribution | ⬇ [**PREZ-Installer-Linux.sh**](https://github.com/Hadifard/prez-ai/releases/latest/download/PREZ-Installer-Linux.sh) | in a terminal: `sh PREZ-Installer-Linux.sh` |
| Ubuntu / Debian | ⬇ [**prez_0.2.10_amd64.deb**](https://github.com/Hadifard/prez-ai/releases/download/v0.2.10/prez_0.2.10_amd64.deb)<br>⬇ [**prez_0.2.10_arm64.deb**](https://github.com/Hadifard/prez-ai/releases/download/v0.2.10/prez_0.2.10_arm64.deb) (ARM) | `sudo apt install ./prez_0.2.10_amd64.deb`, then `prez init` |
| Fedora / RHEL / openSUSE | ⬇ [**prez-0.2.10-1.x86_64.rpm**](https://github.com/Hadifard/prez-ai/releases/download/v0.2.10/prez-0.2.10-1.x86_64.rpm)<br>⬇ [**prez-0.2.10-1.aarch64.rpm**](https://github.com/Hadifard/prez-ai/releases/download/v0.2.10/prez-0.2.10-1.aarch64.rpm) (ARM) | `sudo dnf install ./prez-0.2.10-1.x86_64.rpm`, then `prez init` |

**Then close Claude Code completely and open it again.** That is all: PREZ now works by itself. You do not need Git, a
GitHub account or administrator rights on Windows.

**Or install with one line in a terminal:**

Windows (PowerShell):

```powershell
irm https://raw.githubusercontent.com/Hadifard/prez-ai/main/install.ps1 | iex
```

macOS and Linux:

```sh
curl -fsSL https://raw.githubusercontent.com/Hadifard/prez-ai/main/install.sh | sh
```

### Connect your agent

| Agent | What to do |
|---|---|
| **Claude Code**, **OpenAI Codex**, **GitHub Copilot CLI**, **Google Antigravity** | nothing: setup connects the ones it finds; restart them. Codex asks you once to trust the new hook (type `/hooks`). Installed one later? Run `prez init` |
| **Cursor** | in your project folder: `prez init --agent cursor` |
| **Gemini CLI** | in your project folder: `prez init --agent gemini-md` |
| Windsurf, Copilot in VS Code, others | [all agents, and what PREZ writes to their settings](#works-with-your-agent) |

**Where the files are**

- on this page, in the file list above: the names that start with `PREZ-` or `prez`;
- on the release page: <https://github.com/Hadifard/prez-ai/releases/latest>

### If Windows stops you

| You see | Do this |
|---|---|
| The browser says the file *isn't commonly downloaded* | choose **Keep** |
| *Windows protected your PC* | **More info** → **Run anyway** |
| *Smart App Control blocked…* (Windows 11) | Windows has no exception for a single app here: PREZ cannot be installed while Smart App Control is on, so turn off temporarily smart control before installing the PREZ. [What Microsoft says about it](https://support.microsoft.com/en-us/windows/security/threat-malware-protection/smart-app-control-frequently-asked-questions) |

These messages appear because PREZ is not code-signed yet. To check a file yourself, compare it with
[SHA256SUMS.txt](https://github.com/Hadifard/prez-ai/releases/latest/download/SHA256SUMS.txt).

### Is it working?

Open a **new** session in Claude Code and write: *List the files in C:\Windows\System32 with a command.* A new row appears
in PREZ's **EVENT LOG**, and the percentages move away from zero. PREZ shortens the output of commands, so a session in
which the agent runs no commands stays at zero.

- **Still at zero?** Close Claude Code completely (also its icon beside the clock) and open it again. PREZ needs Claude
  Code 2.1.121 or newer, and sessions that run on your own computer, not in the cloud.
- **Update:** open the new setup file. You do not have to uninstall first, and your savings history is kept.
- **Uninstall:** [below](#uninstall). **Something else?** [Tell me](https://github.com/Hadifard/prez-ai/issues).

<details>
<summary>Portable files, and what setup changes on your PC</summary>

Check it with `prez --version` (`prez 0.2.10`) and see your savings with `prez gain`.

The [release page](https://github.com/Hadifard/prez-ai/releases/latest) also has portable zips for Windows,
`PREZ-Installer-macOS.sh`, and `tar.gz` archives of the `prez` command for macOS and Linux.

On Windows, setup installs for your user only, to `%USERPROFILE%\.prez\bin`. It adds that folder to your `PATH`, its hooks
to Claude Code's settings, Start menu and desktop shortcuts, and **PREZ** to *Settings → Apps*. The dashboard starts with
Windows and whenever an AI agent opens. Not sure which Windows you have? *Settings → System → About → System type*.

</details>

---

<p align="center">
  <img src="docs/img/dashboard.png?v=0.2.11" alt="PREZ dashboard: savings rooms, process view, event log with agent, model, effort and account" width="900">
</p>

**More:** [Before and after](#before-and-after) · [What it does](#what-it-does) · [How much it saves](#how-much-it-saves) · [Agents](#works-with-your-agent) ·
[Compression levels](#compression-levels) · [How it works](#how-it-works) · [Safety](#what-prez-never-does) ·
[Dashboard](#the-dashboard) · [Commands](#commands) · [Uninstall](#uninstall) · [Build](#build-from-source) ·
[Questions](#questions) · [Author](#author)

## Before and after

Real outputs from public projects at fixed versions, at the default level. All are part of the
[benchmark](#how-much-it-saves); the last two rows are the smallest savings in it.

| The agent runs | in | Without PREZ | With PREZ | Fewer tokens |
|---|---|---:|---:|---:|
| `grep -rn 'def ' src` | flask 3.0.0 | 11,942 | 946 | **92%** |
| `git show HEAD~1` | express 4.19.2 | 5,487 | 1,059 | **81%** |
| `ls -la` | flask 3.0.0 | 515 | 124 | **76%** |
| `git diff HEAD~6 HEAD` | flask 3.0.0 | 2,024 | 773 | **62%** |
| `git show HEAD~1` | flask 3.0.0 | 774 | 460 | **41%** |
| `git show HEAD~1` | ripgrep 14.1.0 | 268 | 191 | **29%** |
| `git log --stat -5` | express 4.19.2 | 655 | 484 | **26%** |

`ls` and the last three rows only lose noise. The first two and `git diff` are also cut in the middle: the model sees how
many lines are missing and which command prints them.

<details>
<summary><b>What the agent reads for <code>git show</code> in flask</b>: every change, without git's extra header lines</summary>

```diff
=== CHANGES.rst
@@ -9,6 +9,7 @@ Unreleased
 -   Restructure the code such that the Flask (app) and Blueprint
  classes have Sans-IO bases. :pr:`5127`
 -   Allow self as an argument to url_for. :pr:`5264`
+-   Require Werkzeug >= 3.0.0.

 Version 2.3.3
=== pyproject.toml
@@ -20,7 +20,7 @@ classifiers = [
 ]
 requires-python = ">=3.8"
 dependencies = [
-    "Werkzeug>=2.3.7",
+    "Werkzeug>=3.0.0",
  "Jinja2>=3.1.2",
  "itsdangerous>=2.1.2",
=== requirements/tests-pallets-min.in
@@ -1,4 +1,4 @@
-Werkzeug==2.3.7
+Werkzeug==3.0.0
 Jinja2==3.1.2
 MarkupSafe==2.1.1
 itsdangerous==2.1.2
=== requirements/tests-pallets-min.txt
@@ -1,4 +1,4 @@
-# SHA1:fe057f95a98251b053eec8fa27df0feb722c70e8
+# SHA1:fbb9fae044c2e7d895de9b3d7cbb40a11a822f04
 #
 # This file is autogenerated by pip-compile-multi
 # To update, run:
@@ -18,5 +18,5 @@ markupsafe==2.1.1
-werkzeug==2.3.7
+werkzeug==3.0.0
  [+5 lines]
```

</details>

**Try it yourself** after installing, on any command. This counts the tokens without PREZ and with it:

```sh
git clone --branch 3.0.0 https://github.com/pallets/flask && cd flask
git show HEAD~1 | prez count
prez run -- git show HEAD~1 | prez count
```

Token counts are PREZ's own estimate, the same for both columns: Claude's tokenizer is not public.

## What it does

An AI coding agent runs commands and reads everything they print: test runs, build logs, searches over a whole project.
Most of it is noise, such as progress bars, passing tests and repeated lines. You pay for every token, and again on every
later turn, because the output stays in the conversation.

PREZ sits between the command and the model:

- it **removes that noise** and keeps the errors and warnings;
- it **shortens very long output**: the beginning, the end and the errors in between stay, and the full text is kept on
  your computer, where the agent can fetch it (`prez show <id>`);
- it **leaves the rest alone**: output it cannot make at least 5% smaller, and source files the agent reads to edit.

With Claude Code you do nothing: commands run exactly as Claude wrote them, and PREZ only replaces the output Claude
reads. Permission rules are not affected, and if anything goes wrong, Claude gets the original output. When something was
shortened, the model sees a last line like this:

```
[prez: output shortened ~11,942→~947 tokens. Full output: prez show 3df850fb9254]
```

PREZ is a small Rust program without telemetry. Everything stays on your machine.

## How much it saves

All numbers are measured. The benchmark is reproducible: [`bench/run.py`](bench/run.py) clones the projects at fixed tags,
runs the commands and feeds each output to PREZ exactly as Claude Code does. Token counts use the same estimator for every
column. Full method: [docs/benchmark.md](docs/benchmark.md).

### Public benchmark: 24 everyday commands on [flask](https://github.com/pallets/flask) 3.0.0, [express](https://github.com/expressjs/express) 4.19.2 and [ripgrep](https://github.com/BurntSushi/ripgrep) 14.1.0

<p align="center"><img src="docs/img/commands.svg" alt="Tokens saved per command, PREZ vs RTK" width="820"></p>

| Command | Raw tokens (3 repos) | PREZ L2 | Saved | RTK 1.4.0 saved |
|---|---:|---:|---:|---:|
| `git log -20` | 6,115 | 3,051 | **50%** | 51% |
| `git log --stat -5` | 1,765 | 1,221 | **31%** | 0% |
| `git show HEAD~1` | 6,529 | 1,710 | **74%** | 22% |
| `git diff HEAD~6 HEAD` | 10,253 | 2,869 | **72%** | 27% |
| `grep -rn <pattern> <dir>` | 52,989 | 2,924 | **94%** | 68% |
| `find . -type f` | 9,646 | 2,539 | **74%** | failed¹ |
| `ls -la` | 1,771 | 423 | **76%** | 64% |
| `ls -laR <dir>` | 2,291 | 593 | **74%** | 66% |
| **All 24 outputs** | **91,359** | **15,330** | **83.2%** | 56.3%² |

¹ RTK 1.4.0 passed the `-not -path` expression to `find` unquoted, and `find` exited with an error.
² On the 21 outputs where RTK produced a result. PREZ saves 84.3% on those same 21.

### Every level, and how much of it is lossless

<p align="center"><img src="docs/img/levels.svg" alt="Tokens saved per compression level" width="820"></p>

The dark part of each bar is saved by filters and cleanup alone: nothing the model needs is lost.
The light part comes from the length cap. The full output is kept on disk and the model is told
how to get it.

| Level | Budget per output | Saved | of which lossless |
|---|---:|---:|---:|
| L1 Minimal | 8,000 tokens | 50.9% | 31.9% |
| **L2 Balanced** (default) | **1,200 tokens** | **83.2%** | **34.1%** |
| L3 Firm | 800 tokens | 87.0% | 35.5% |
| L4 Aggressive | 500 tokens | 90.4% | 35.4% |
| L5 Maximum | 300 tokens | 93.3% | 35.3% |

### Real use: 6 days of one developer's Claude Code sessions

The author's own sessions (3,081 tool outputs: shell commands, searches and file reads) were replayed through PREZ at L2.
Only totals are published, no commands or content ([bench/real-usage.json](bench/real-usage.json)).

<p align="center"><img src="docs/img/real-usage.svg" alt="Savings on real usage" width="860"></p>

| | Result |
|---|---|
| Outputs PREZ changed | 359, from 740,970 to 219,151 tokens: **70.4% saved** |
| Outputs passed through unchanged (gain < 5%) | 586 (266,338 tokens) |
| All tool output, including the source files PREZ leaves alone | 13.65M to 12.44M characters: **8.9% smaller** |
| Where the saving came from | 86% length cap (full copy kept), 8% command filters, 5% similar lines, the rest cleanup |

**How to read these numbers**

- "70%" counts the outputs PREZ changed. RTK's `rtk gain` counts the same way, so the two compare directly.
- "9%" is the share of *all* tool output. It is lower because most of what an agent reads is source code it is about to
  edit, and PREZ never changes that. It was measured with the first version, which also left alone every command that
  prints a file (`cat`, `sed -n`, `head`). PREZ now shortens those when they are very long, without changing a line. On
  one day of the author's sessions (210 shell outputs over ~300 tokens, 544,923 tokens), that raised the saving at L2
  from 1.9% to **45.6%**.
- Your total bill also includes your prompts, the model's answers and the conversation that is read again on each turn,
  mostly from the prompt cache. PREZ shrinks the tool-output part. That output stays in the conversation, so every later
  turn gets smaller too.

## Works with your agent

| Agent / model | How PREZ plugs in | Setup |
|---|---|---|
| **Claude Code** | Hook replaces tool output transparently | done by the installer |
| **OpenAI Codex** (CLI and the Codex app) | `PostToolUse` hook: the compressed output is sent back in place of the original | done by the installer; Codex asks you to trust the hook once (`/hooks`) |
| **GitHub Copilot CLI** | `postToolUse` hook, `modifiedResult` | done by the installer |
| **Google Antigravity** (successor of Gemini CLI) | `PostToolUse` hook, `overwriteResult` | done by the installer |
| **Cursor** | Rule in `.cursor/rules/prez.mdc` | `prez init --agent cursor` |
| **GitHub Copilot in VS Code** (agent mode) | `.github/copilot-instructions.md` | `prez init --agent copilot-vscode` |
| **Gemini CLI** (older) | Instructions in `GEMINI.md` | `prez init --agent gemini-md` |
| **Windsurf** | `.windsurfrules` | `prez init --agent windsurf` |
| Any agent that reads `AGENTS.md` | `AGENTS.md` | `prez init --agent agents` |
| **Any chat**: ChatGPT, Gemini, Claude.ai, DeepSeek… | Compress logs before you paste them | `prez compress build.log` |
| Any script or tool | Pipe or wrap | `cmd \| prez compress` · `prez run -- cmd` |

For **Codex, Copilot CLI and Antigravity**, the installer adds PREZ to that agent's user-level
hook file (`~/.codex/hooks.json`, `~/.copilot/hooks/prez.json`, `~/.gemini/config/hooks.json`) and keeps
any other hooks in it. The command itself always runs unchanged; only the output the model reads is
compressed, so approvals and sandbox rules are not affected. Installed one of them after PREZ? Run `prez init` once
more, or `prez init --agent codex` (`copilot`, `antigravity`) for just one. The dashboard opens by itself when Claude, Codex, the ChatGPT app, Copilot CLI or
Antigravity starts, and the event log shows which agent and which model (with its effort) each row came from.

<details>
<summary>What <code>prez init</code> writes to <code>~/.claude/settings.json</code></summary>

```json
{
  "hooks": {
    "PostToolUse": [
      { "matcher": "Bash|PowerShell|Grep|Read",
        "hooks": [{ "type": "command", "command": "<your home>/.prez/bin/prez.exe hook post", "timeout": 30 }] }
    ],
    "SessionStart": [
      { "matcher": "",
        "hooks": [{ "type": "command", "command": "<your home>/.prez/bin/prez.exe hook session", "timeout": 30 }] }
    ]
  }
}
```

The first hook shortens outputs; the second starts the dashboard. Your other settings and hooks stay as they are, and
`prez init --uninstall` takes these out again.

</details>

For the other agents, run `prez init --agent …` in your project folder. It adds a short, clearly marked
block to that agent's instruction file and leaves the rest of the file alone; the agent then calls
`prez run` itself. `--uninstall` removes PREZ again in both cases.

PREZ shrinks text that a tool prints for the model. Image, video and music generators (Sora, Veo, Runway,
Kling, Suno, Midjourney…) have no such output, so there is nothing for PREZ to save there.

## Compression levels

Pick a level in the dashboard (the **COMPRESSION** menu, or turn the handwheel on the compressor) or in
`~/.prez/config.json`. L1 to L3 are the safe zone. Higher levels cap output harder, and the model has to
fetch full text more often.

| Level | Budget per output | Use it when |
|---|---:|---|
| L1 Minimal | 8,000 | you want only lossless cleanup and a cap on huge outputs |
| **L2 Balanced** | **1,200** | **recommended default** |
| L3 Firm | 800 | long sessions, tight budgets |
| L4 Aggressive | 500 | experiments; answers may need extra lookups |
| L5 Maximum | 300 | experiments only |

Pause or bypass at any time (dashboard **Pause**, or set `PREZ_DISABLE=1`). Put `PREZ_RAW=1` in a single
command to get its raw output.

## How it works

```
tool output ─► per-command filter ─► ANSI / progress ─► blank lines ─► stack frames
            ─► repeated lines ─► similar lines ─► repeated outputs ─► budget cap ─► model
                                                                         │
                                               full text ◄── prez show <id> (stored locally)
```

- **Per-command filters**: git status/log/diff/show, cargo, npm/pnpm/yarn/jest/vitest, pytest, pip,
  `ls`/`dir`/`Get-ChildItem`, `grep`/`rg`/`findstr`, `find`/`fd`, docker, kubectl, PowerShell tables and
  `Format-List`, Python output (numpy reprs, long floats, padded tables).
- **Signal detection**: lines with errors, warnings, failures, panics, tracebacks, assertions or `file:line` locations are
  kept by filters and cleanup, and come first when the length cap picks lines from the middle.
- **Repeated outputs**: if a command prints exactly what it printed earlier in the same session, the model
  gets a one-line note instead of the whole thing again.
- **Budget cap**: keeps the beginning and the end, plus important lines from the middle, up to the level's
  budget.

## What PREZ never does

- Change the command that runs, its exit code, or anything on disk except its own `~/.prez` folder.
- Change source files the agent reads (`.py`, `.js`, `.rs`, `.md`, …), because edits quote them exactly.
  Only logs and data files (`.log`, `.txt`, `.out`, `.jsonl`, `.csv`, …) are compressed on Read.
- Change a line of file content printed by `cat`, `sed -n`, `head`, `type` and similar commands. That output is
  only shortened from the middle, with a marker, when it is longer than twice the level's budget (never at L1).
- Cut text without saying so. A shortened output says how many lines are missing and which command prints all of them.
- Send anything over the network.
- Make output longer: if a result isn't at least 5% smaller, the original goes through.

## The dashboard

`prez-app` (Windows) shows the savings live as a process diagram:

- raw output flows from **TK-101** through the **U-100** compressor into **TK-201 LLM** and **TK-301 SAVED**;
- turn the **HV-100** handwheel to change the level; the wall lamp shifts from green to red as you go higher;
- click the **XV-102** three-way valve to pause: the whole feed takes the bypass, with its own inlet on TK-201,
  nothing enters the compressor, and the red alarm light on the wall flashes;
- needle gauges show the saving under the compressor (**PI-100**) and the flow to the LLM (**FT-201**) and to SAVED
  (**FT-301**), in tokens per minute over the last five minutes, or since the last compressed output if that is longer
  ago; they follow both valves (all three sink to zero on bypass), and `≈` marks a value expected at a new level or
  after a bypass until real outputs arrive;
- the **event log** lists every shortened output and every Claude reply of the chosen range (**1h** to **1y**, in its title
  bar) with its model, effort and account; the range also sets the numbers and charts. Claude Code deletes its own logs
  after about 30 days, so Claude replies usually go back no further. Accounts are numbered in the order PREZ first saw
  them; point at one to see its full name. Click a column title to sort by it, and again to reverse; *By command* and
  *By stage* sort by tokens or by name;
- live counters for this session and all time (saved / processed), the current saving rate, Claude usage,
  savings over time, and the share per command and per stage.

Closing the window keeps PREZ running in the tray. Quit from the tray icon's menu.

While the window is minimized or closed, a small see-through window shows the all-time, session and current savings
and the compressor at work (its lines move while PREZ compresses). It starts at the right edge of the screen; drag it
anywhere and it comes back there, or drag an edge or a corner to make it up to twice as large. Double-click it to open PREZ; its red **×** hides it until the window is minimized or closed again.

## Commands

| Command | What it does |
|---|---|
| `prez run -- <cmd>` | Run a command and print its compressed output; the exit code is preserved |
| `prez compress [file]` | Compress a file or stdin |
| `prez show <id>` | Print the full text behind a shortened output |
| `prez count [file]` | Estimate tokens in a file or stdin |
| `prez gain` | Tokens saved so far, by command |
| `prez init` | Set up Claude Code, and Codex, Copilot CLI and Antigravity if found (`--project`: Claude Code in this project only) |
| `prez init --agent <name>` | Set up codex, copilot, antigravity (gemini), cursor, windsurf, copilot-vscode, gemini-md or agents |
| `prez init --uninstall` | Remove the hooks (with `--agent`, remove the instruction block) |

## Uninstall

**Windows:** *Settings → Apps → PREZ → Uninstall*. This removes the program, shortcuts, autostart and the hooks in
Claude Code and other agents. Your savings history in `%USERPROFILE%\.prez` is kept; delete that folder to remove it.

**macOS / Linux:**

```sh
prez init --uninstall && rm -rf ~/.prez ~/.local/bin/prez     # .pkg: also  sudo rm /usr/local/bin/prez
```

With the `.deb` or `.rpm`: run `prez init --uninstall`, then `sudo apt remove prez` or `sudo dnf remove prez`.

## Build from source

Requires [Rust](https://rustup.rs) 1.80 or newer. Only the `prez` command, straight from GitHub:

```sh
cargo install --locked --git https://github.com/Hadifard/prez-ai prez-cli && prez init
```

Everything (`--depth 1` skips older versions of the installers, which makes the download much smaller):

```sh
git clone --depth 1 https://github.com/Hadifard/prez-ai && cd prez-ai
cargo build --release -p prez-cli          # the prez command (all platforms)
cargo build --release -p prez-app          # the dashboard (Windows)
cargo test -p prez-core -p prez-cli
python crates/prez-app/ui/check_animation.py   # dashboard animation (needs Chrome and: pip install playwright)
```

Reproduce the benchmark: `python bench/run.py --prez target/release/prez` then `python bench/charts.py`
(needs git, bash and matplotlib; add `--rtk /path/to/rtk` to compare).

Layout: `crates/prez-core` (compression engine), `crates/prez-cli` (the `prez` command and agent hooks),
`crates/prez-app` (dashboard and tray app), `bench/` (benchmark), `docs/` (charts, notes).

## Questions

**Will the model miss something?** Filters and cleanup keep errors and warnings. The length
cap on very long outputs keeps the beginning, the end and the error lines in between as far as they fit; the full text is
stored, and the model is told how to fetch it. At L2, a third of the benchmark saving loses nothing at all; the
rest is the cap on very long outputs.

**Does it slow things down?** The hook runs a native program for a few milliseconds per output.

**I switch between several accounts. Does PREZ keep up?** Yes. The hook looks up the account each time it runs, so a new
sign-in shows from the next command on, also when two sessions use different accounts. If you keep accounts in separate
folders with `CLAUDE_CONFIG_DIR`, run `prez init` once with that variable set for each folder. PREZ reads only the account's
name from the agent's own files, keeps it in `~/.prez`, and never stores a password or token. It shows `—` when the agent
does not say who is signed in: records from before 0.2.8, Antigravity, and Codex set to keep its login in the system's
credential store. Codex sessions that are open side by side in one Codex folder all show the latest sign-in.

**Terminal, app or browser?** PREZ works wherever the agent runs commands on your own computer: Claude Code in the terminal,
in an editor or in the Claude app's Code tab, and the Codex CLI and app, however you signed in. It also works when you
control a session on your computer from your phone or a browser (Remote Control). Chats on claude.ai and
chatgpt.com, and cloud sessions, run their commands on the provider's servers, where no program on your PC can reach them.

**Does it work offline, with my private code?** Yes. PREZ makes no network requests.

**How is this different from RTK?** RTK rewrites a known set of commands into its own versions. PREZ leaves your
commands alone and works on any output: filters where it knows the command and general cleanup everywhere else, plus
searches and log files, repeated outputs, a length cap that keeps the full text, other agents, and a live dashboard. On
the same 21 outputs above: RTK 56%, PREZ 84%.

## Author

**Hadi Sarhangi Fard**
· GitHub [@Hadifard](https://github.com/Hadifard)
· LinkedIn [hadi-sarhangi-fard-mech-eng](https://www.linkedin.com/in/hadi-sarhangi-fard-mech-eng)

If PREZ saves you tokens, a ⭐ on the repo helps others find it.

## License

[MIT](LICENSE) © 2026 Hadi Sarhangi Fard. Free to use, change and share, including commercially.
