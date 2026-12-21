#!/usr/bin/env python3
# PREZ benchmark: real commands on pinned open-source repositories.
# Copyright (c) 2026 Hadi Sarhangi Fard
# GitHub: https://github.com/Hadifard · LinkedIn: https://www.linkedin.com/in/hadi-sarhangi-fard-mech-eng
# Project: https://github.com/Hadifard/prez-ai · SPDX-License-Identifier: MIT
"""
Clones three public repositories at fixed tags, runs everyday developer
commands in them, and feeds each output to PREZ exactly the way Claude Code
does (the PostToolUse hook), at every compression level. If `rtk` is on PATH
it is run on the same commands for comparison.

    python bench/run.py --prez target/release/prez     # writes bench/results.json

Requirements: git, bash with grep/find/ls (Git Bash on Windows), Python 3.9+.
Token counts use PREZ's estimator (`prez count`), the same for every column.
"""
import argparse, json, os, shutil, subprocess, sys, tempfile

REPOS = [
    # name, url, tag, grep pattern, grep path
    ("flask", "https://github.com/pallets/flask", "3.0.0", "def ", "src"),
    ("express", "https://github.com/expressjs/express", "4.19.2", "function", "lib"),
    ("ripgrep", "https://github.com/BurntSushi/ripgrep", "14.1.0", "fn ", "crates/core"),
]
COMMANDS = [
    # label, command template
    ("git log", "git log -20"),
    ("git log --stat", "git log --stat -5"),
    ("git show", "git show HEAD~1"),
    ("git diff", "git diff HEAD~6 HEAD"),
    ("grep -rn", "grep -rn '{pat}' {path}"),
    ("find", "find . -type f -not -path './.git/*'"),
    ("ls -la", "ls -la"),
    ("ls -laR", "ls -laR {path}"),
]


def bash():
    if os.name == "nt":
        for c in (r"C:\Program Files\Git\bin\bash.exe", r"C:\Program Files (x86)\Git\bin\bash.exe"):
            if os.path.exists(c):
                return c
    return shutil.which("bash") or "bash"


def sh(cmd, cwd):
    r = subprocess.run([bash(), "-c", cmd], cwd=cwd, capture_output=True)
    return (r.stdout + r.stderr).decode("utf-8", "replace")


def count(prez, text):
    r = subprocess.run([prez, "count"], input=text.encode("utf-8"), capture_output=True)
    return int(r.stdout.decode().strip().split()[0])


def prez_hook(prez, home, level, command, text):
    with open(os.path.join(home, "config.json"), "w") as f:
        json.dump({"paused": False, "level": level}, f)
    payload = {"tool_name": "Bash", "tool_input": {"command": command},
               "tool_response": {"stdout": text, "stderr": "", "interrupted": False, "isImage": False}}
    r = subprocess.run([prez, "hook", "post"], input=json.dumps(payload).encode(), capture_output=True,
                       env=dict(os.environ, PREZ_HOME=home))
    out = r.stdout.decode("utf-8", "replace").strip()
    stages = {}
    stats = os.path.join(home, "stats.jsonl")
    if out and os.path.exists(stats):
        with open(stats, encoding="utf-8") as f:
            stages = json.loads(f.read().strip().splitlines()[-1]).get("stages", {})
    return (json.loads(out)["hookSpecificOutput"]["updatedToolOutput"]["stdout"] if out else text), stages


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--prez", default="prez")
    ap.add_argument("--rtk", default=shutil.which("rtk"))
    ap.add_argument("--out", default=os.path.join(os.path.dirname(__file__), "results.json"))
    a = ap.parse_args()
    prez = shutil.which(a.prez) or os.path.abspath(a.prez)
    work = tempfile.mkdtemp(prefix="prez-bench-")
    home = os.path.join(work, "home"); os.makedirs(home)
    rows = []
    for name, url, tag, pat, path in REPOS:
        repo = os.path.join(work, name)
        print(f"clone {url} @ {tag}", file=sys.stderr)
        subprocess.run(["git", "clone", "-q", "--branch", tag, url, repo], check=True,
                       stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
        for label, tmpl in COMMANDS:
            cmd = tmpl.format(pat=pat, path=path)
            raw = sh(cmd, repo)
            row = {"repo": name, "command": label, "cmd": cmd, "raw": count(prez, raw), "levels": {}, "stages": {}}
            for level in range(1, 6):
                text, stages = prez_hook(prez, home, level, cmd, raw)
                row["levels"][str(level)] = count(prez, text)
                row["stages"][str(level)] = stages
            if a.rtk:
                rt = sh(f"'{a.rtk}' {cmd}", repo)
                # an error message (e.g. a quoting failure) is not a compressed result
                failed = not rt.strip() or "paths must precede" in rt or rt.lstrip().lower().startswith(("error", "rtk: error"))
                row["rtk"] = None if failed else count(prez, rt)
            rows.append(row)
            print(f"{name:8} {label:15} raw {row['raw']:7}  L2 {row['levels']['2']:7}  rtk {row.get('rtk')}", file=sys.stderr)
    ver = subprocess.run([prez, "--version"], capture_output=True).stdout.decode().strip()
    rtkver = subprocess.run([a.rtk, "--version"], capture_output=True).stdout.decode().strip() if a.rtk else None
    with open(a.out, "w") as f:
        json.dump({"prez": ver, "rtk": rtkver, "rows": rows}, f, indent=1)
    shutil.rmtree(work, ignore_errors=True)
    print(f"wrote {a.out}", file=sys.stderr)


if __name__ == "__main__":
    main()
