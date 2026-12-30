# Changelog

PREZ by Hadi Sarhangi Fard · https://github.com/Hadifard/prez-ai

## 0.2.11 (2026-12-30)

- **Fixed: model numbers were cut off in the event log** in ranges longer than a day (*Claude Opus…* instead of *Claude Opus
  5.6*). The process drawing is a little narrower and the event log wider, so the model, its number and its effort fit at
  every window size.
- Process drawing: in small windows, labels, pipes, the wall lamp and the gauges no longer touch each other.
- README: a real before and after for seven commands, one-line install and agent setup at the top, and the benchmark
  measured again with the current version (the same 83.2%). It also said that file names and errors are never dropped;
  the length cap on very long outputs can leave some out of the middle, and the text now says so.
- GitHub now shows the license as MIT; added a form for reporting problems and a short guide for contributors.

## 0.2.10 (2026-12-30)

- **Event log: every row of the chosen range.** The table used to stop at 500 PREZ rows and 500 LLM rows. Now it holds all
  of the last hour, day, week, month or year, and stays fast because only the rows in view are drawn.
- Event log: the first column numbers the rows, from 1 at the top in every sort order.
- The range buttons (1h, 24h, 7d, 1m, 1y) moved from the window's corner to the event log's title bar. As before, they also
  set the range of the numbers and charts. In ranges longer than a day the TIME column shows the date too.
- **Fixed: LLM usage was incomplete with large Claude Code logs.** Only the last 48 MB of a log were read at start, so
  older replies were missing from the table, from *LLM usage* and from *Context avoided*. Logs are now read whole, the
  newest first.
- HV-100's label no longer touches the blue pipe in small windows.

## 0.2.9 (2026-12-30)

- The RESET button on the session card is about 30% smaller, so the numbers beside it have more room.

## 0.2.8 (2026-12-30)

- **Setup connects OpenAI Codex, GitHub Copilot CLI and Google Antigravity by itself** if they are on the computer. Until
  now only Claude Code was set up, and the others needed a command.
- **Fixed: events of parallel sessions could be lost.** Two hooks writing at the same moment could put two events on one
  line, and neither was counted. Such lines from before are now read too.
- The share PREZ saved for an LLM request no longer counts output shortened for another account or another agent.
- Event log: it keeps the last PREZ rows and the last LLM rows separately, so that one does not push the other out.

## 0.2.7 (2026-12-30, not published on its own: part of 0.2.8)

- **Event log: a new ACCOUNT column.** It shows the number and name of the account behind each output and each Claude
  reply, for Claude Code, Codex and Copilot CLI. Switching accounts shows from the next command on. Records from before
  this version show `—`.
- **Sorting.** Click any column title of the event log to sort by it, and again to reverse. *By command* and *By stage*
  sort by tokens or by name.
- Accounts kept in separate folders with `CLAUDE_CONFIG_DIR`: `prez init` now installs into that folder, and the dashboard
  also follows the Claude logs there.
- A new check, `crates/prez-app/ui/check_log.py`, reads accounts and sorting back from the event log. It runs on every push
  and before every release.

## 0.2.6 (2026-12-25)

- **Windows without Git for Windows: PREZ did nothing in Claude Code.** There, Claude Code runs hooks in PowerShell,
  which rejected the quoted path in PREZ's hook, so no output was ever compressed or counted. The hook now works in Git
  Bash and in PowerShell, also when the Windows user name has spaces. Installing this version replaces the old hook.

## 0.2.5 (2026-12-24)

- PROCESS view: the fluid keeps moving when no new output comes in. Since 0.2.3 the pipes stood still after five
  minutes without output. The flow is now measured back to the last compressed output, so it eases down instead.
- An error in one frame can no longer stop the animation.
- A new check, `crates/prez-app/ui/check_animation.py`, compares the pixels in every pipe with and without output, on
  bypass and in the mini window. It runs on every push, and a release is only published if it passes.

## 0.2.4 (2026-12-24)

- PROCESS view: the bypass is a pipe of its own, labelled BYPASS, parallel to the blue one and with its own inlet
  on TK-201. While bypassed, the blue pipe is empty and all three gauges sink to zero.
- XV-102 is now a three-way valve where the bypass leaves the feed pipe, so nothing enters the compressor while
  bypassed. Its lever points at the open way.
- A round red industrial alarm light with a wire guard, on the wall above the valve, replaces the amber beacon.

## 0.2.3 (2026-12-24)

- The version number is shown beside the PREZ name at the top left of the window.
- PROCESS view: three needle gauges. One under the compressor shows the saving; one on the blue pipe and one on the
  green pipe show the flow to the LLM and to SAVED, in tokens per minute over the last five minutes.
- The gauges and pipes follow the valves: with the bypass open the compressor gauge sinks slowly to zero, and it jumps
  back when the bypass closes. After a turn of the handwheel the gauges show the saving expected at that level
  (marked with ≈) until real outputs arrive.
- The wall and floor behind the PROCESS view no longer vanish when the graphics driver restarts, as after sleep.
- Mini window: it could stop moving until PREZ was restarted, after one quick drag. PREZ now moves it itself.
- Windows: only one PREZ icon stays beside the clock. Each time PREZ was closed by force (an update, Task Manager,
  a crash), Windows kept its dead icon until the pointer passed over it, so they piled up. Setup and uninstall now
  remove the icon of the copy they close, and PREZ removes one left by an interrupted run when it starts.

## 0.2.2 (2026-12-24)

- **Mini window.** While the dashboard is minimized or closed, a small frameless, see-through window (a fifth of
  the screen wide, a sixth high) shows all-time, session and range savings with full counts, and a compressor with
  one pipe in and two out whose lines move as in the PROCESS view. It opens at the right edge, a sixth of the screen
  from the top, grows up to twice that size when an edge or a corner is dragged, remembers its place and size, opens
  PREZ on a double-click and hides with its red ×.
- Dashboard: *Saved · all time* is a fixed total again (the range buttons change only SAVING, Context avoided and
  LLM usage). Both room cards show the share saved in larger blue type above when the count started.

## 0.2.1 (2026-12-23)

- Dashboard: the first card shows tokens saved over the chosen range (1h … 1y), matching the SAVING percentage;
  the all-time total moves to its subline. When a range reaches back before PREZ's first record, SAVING says
  "all PREZ data · since …" instead of implying more history. Range changes show new numbers at once.
- Context avoided now counts LLM input only from the time PREZ was recording, so longer ranges no longer
  understate it.

## 0.2.0 (2026-12-22)

- **One-file installers for every system:** `PREZ-Setup-Windows-x64.exe`, `-x86.exe` (32-bit) and `-arm64.exe`
  (double-click, confirm; registers in *Settings → Apps* with an uninstaller), a universal macOS `.pkg`, a one-file
  Linux installer (x64 and ARM64), `.deb` and `.rpm` packages, plus portable zips and tar.gz archives.
- Windows uninstall removes the program, shortcuts, autostart and every PREZ hook, and keeps the savings history.

- **More agents:** hooks for OpenAI Codex (CLI and app), GitHub Copilot CLI and Google Antigravity (Gemini):
  `prez init --agent codex|copilot|antigravity`. Shell output is compressed before the model reads it; the
  command itself runs unchanged.
- The dashboard opens when Claude, Codex, the ChatGPT app, Copilot CLI or Antigravity starts.
- Event log: LLM rows show the provider, the model and its effort (`Claude Opus 5.5 · med`); PREZ rows show
  which agent the output came from.
- Process view: the compressor columns are numbered 1–8, with a small legend.
- The *all time* and *this session* cards are drawn as two dimly lit ship basement rooms; the RESET button is
  bolted to the facing wall with four screws and an exposed conduit.
- Event log: keeps the last 500 rows (scroll down); shows PREZ first and then rotates PREZ → LLM → ALL every
  10 seconds (paused while the pointer is over it). LLM rows show in SAVED how much smaller PREZ made that request.
- Savings chart: green (saved) and brick (sent to the LLM).
- Dashboard: RESET button resets only this session's counters; ranges 1h/24h/7d/1m/1y (default 24h) apply at once;
  fixed time buckets, so past bars no longer move; pipe particles follow the real flow and saved share; the
  word "Claude" is replaced by "LLM" in the UI.

## 0.1.1 (2026-12-22)

- **Fix: almost nothing was compressed in real work.** Any command chain containing `cat`, `sed -n`, `head` and
  similar was skipped entirely, so the compression levels had no visible effect. Such output now goes through an
  *exact* mode: no line is changed; output longer than twice the level's budget loses its middle, with a marker and
  the full text kept (`prez show <id>`). L1 never cuts it.
- `prez run` uses the same rule.
- Windows: installing over a running PREZ closes the old dashboard first, so updating is the same one command.
- On one day of real sessions: 45.6% saved at L2 (was 1.9%), 79.6% at L5 (was 3.5%).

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
