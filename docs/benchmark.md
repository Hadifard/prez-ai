<!-- PREZ · Hadi Sarhangi Fard · https://github.com/Hadifard · https://www.linkedin.com/in/hadi-sarhangi-fard-mech-eng -->
# Benchmark method

Every number in the README comes from a script in this folder, so anyone can check it.

## Public benchmark (`bench/run.py`)

1. Clone three public projects at fixed tags: **flask 3.0.0** (Python), **express 4.19.2** (JavaScript) and
   **ripgrep 14.1.0** (Rust).
2. In each, run 8 everyday commands through `bash` and capture stdout and stderr together:
   `git log -20`, `git log --stat -5`, `git show HEAD~1`, `git diff HEAD~6 HEAD`,
   `grep -rn <pattern> <source dir>`, `find . -type f -not -path './.git/*'`, `ls -la`, `ls -laR <source dir>`.
3. Feed each output to `prez hook post` with the same JSON Claude Code sends to a `PostToolUse` hook, once per
   compression level (L1 to L5), with an empty, temporary PREZ home. The result is exactly what the model would read,
   including the `[prez: … prez show <id>]` note when an output was shortened.
4. If `rtk` is given (`--rtk`), run `rtk <same command>` in the same folder. An error message (for example a
   quoting failure) is recorded as "no result", not as a compressed output.
5. Count tokens of the raw output, the PREZ result and the RTK result with `prez count`, the same estimator for all.
6. Write `bench/results.json` (it names the PREZ version that was measured); `bench/charts.py` draws `docs/img/*.svg` from it.

Each PREZ result also records which stage saved how much, so the README can show how much of the saving is
lossless (filters and cleanup) and how much comes from the length cap (full text stored and retrievable).

```sh
cargo build --release -p prez-cli
python bench/run.py --prez target/release/prez [--rtk /path/to/rtk]
python bench/charts.py
```

## Real usage (`bench/real-usage.json`)

The author's own Claude Code sessions over 6 days were replayed through the same hook at L2, one session at a
time (so repeated outputs are detected as they would be live). Only the totals are published. They include every
Bash, PowerShell, Grep and text Read result of 320 characters or more; PREZ itself decides what it changes,
passes through or skips (source-file reads, `cat`/`sed`/`head`-style commands).

## Limits

- Token counts are an estimate (`prez count`), not a model tokenizer; the ratios are what matter.
- The public set has 24 outputs on three projects. Your mix of commands decides your saving: grep, find, listings,
  diffs and test runs compress a lot; short outputs and source files are left alone.
- RTK numbers are for RTK 1.4.0 as installed at the time of measurement.
