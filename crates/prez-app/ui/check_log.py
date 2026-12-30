#!/usr/bin/env python3
# PREZ dashboard: accounts and sorting in the event log. Copyright (c) 2026 Hadi Sarhangi Fard
# GitHub: https://github.com/Hadifard · LinkedIn: https://www.linkedin.com/in/hadi-sarhangi-fard-mech-eng
# Project: https://github.com/Hadifard/prez-ai · SPDX-License-Identifier: MIT
"""
Opens index.html in Chrome with made-up records and accounts and reads the event log back.

    python crates/prez-app/ui/check_log.py [screenshot.png]
"""
import pathlib
import sys

from playwright.sync_api import sync_playwright

PAGE = pathlib.Path(__file__).with_name("index.html").resolve()
FILL = """() => { const n = Date.now(), m = 6e4;
  prez.config({version: 'test', paused: false, level: 2, recommended: 2, safe_max: 3, levels: ['Light', 'Balanced', 'Strong', 'Max', 'Ultra'].map((name, i) => ({n: i + 1, name, budget: 8000 >> i}))});
  const r = (min, cmd, before, after, account, agent) => ({ts: (n - min * m) / 1000 | 0, ts_ms: n - min * m, cmd, before, after, source: 'hook', stages: {filter: before - after}, agent, account});
  const u = (i, min, session, a, x) => ({i, t: n - min * m, m: 'claude-opus-5-5', p: '', s: false, e: 'high', n: session, a, o: 100, r: 0, w: 0, x});
  prez.ingest({type: 'init', claude_loaded: true, now: n,
    prez: [r(50, 'old record', 900, 100), r(40, 'cargo test', 4000, 400, 'hadi@example.com'), r(30, 'git log', 3000, 1500, 'work@example.com (Acme)'),
           r(20, 'npm test', 2000, 100, 'hadi@example.com', 'codex'), r(10, 'git diff', 5000, 4000, 'hadi@example.com')],
    accounts: [{ts_ms: n - 41 * m, agent: 'claude', session: '', account: 'hadi@example.com'}, {ts_ms: n - 31 * m, agent: 'claude', session: 's2', account: 'work@example.com (Acme)'},
           {ts_ms: n - 15 * m, agent: 'claude', session: 's2', account: 'hadi@example.com'}],
    claude: [u('before', 60, 's0', 1), u('login', 35, 's1', 2), u('second', 25, 's2', 3), u('switched', 12, 's2', 4), u('first', 32, 's2', 5), u('elsewhere', 11, 's9', 6, 1)]}); }"""
ROWS = "() => [...document.querySelectorAll('#log .lrow')].map(r => [...r.children].map(c => c.textContent.trim().replace(/\\s+/g, ' ')))"
failed = []


def check(name, got, want):
    print("PASS" if got == want else "FAIL", name, "" if got == want else f"got {got}, want {want}", flush=True)
    if got != want:
        failed.append(name)


def main():
    with sync_playwright() as p:
        chrome = p.chromium.launch(channel="chrome", headless=True)
        page, errors = chrome.new_page(viewport={"width": 1440, "height": 860}), []
        page.on("pageerror", lambda e: errors.append(str(e)[:200]))
        page.goto(PAGE.as_uri())
        page.evaluate(FILL)
        page.hover("#log")  # holds the tab rotation
        col = lambda i: [r[i] for r in page.evaluate(ROWS)]
        head = lambda k: page.click(f"#lhead [data-k={k}]")
        check("newest first", col(2), ["git diff", "npm testCodex", "git log", "cargo test", "old record"])
        check("numbers and names", col(3), ["1 hadi", "3 hadi", "2 work (Acme)", "1 hadi", "—"])
        head("acc")
        check("sorted by account, newest first inside each", col(2), ["git diff", "cargo test", "git log", "npm testCodex", "old record"])
        if len(sys.argv) > 1:
            page.screenshot(path=sys.argv[1])
        head("cmd")
        check("sorted by command", col(2), ["cargo test", "git diff", "git log", "npm testCodex", "old record"])
        head("cmd")
        check("reversed", col(2), ["old record", "npm testCodex", "git log", "git diff", "cargo test"])
        head("in")
        check("largest input first", col(4), ["5,000", "4,000", "3,000", "2,000", "900"])
        head("out")
        check("largest output first", col(5), ["4,000", "1,500", "400", "100", "100"])
        head("sav")
        check("largest saving first", col(6), ["−95%", "−90%", "−89%", "−50%", "−20%"])
        page.evaluate("""() => prez.ingest({type: 'delta', claude_loaded: true, claude: [], accounts: [], prez: [{ts_ms: Date.now(), cmd: 'new one', before: 1000, after: 30, source: 'hook', account: 'third@example.com'}]})""")
        check("a new row lands in its sorted place, with the next number", (col(2)[0], col(3)[0]), ("new one", "4 third"))
        page.click("#ftabs [data-f=l]")
        head("t")
        check("LLM rows: session account, login, unknown", list(zip(col(4), col(3))),
              [("6", "—"), ("4", "1 hadi"), ("3", "2 work (Acme)"), ("5", "2 work (Acme)"), ("2", "1 hadi"), ("1", "—")])
        page.evaluate("""() => { const n = Date.now(), one = (s, cmd, after, account, agent) => ({ts_ms: n - s * 1000, cmd, before: 1000, after, source: 'hook', account, agent});
          prez.ingest({type: 'delta', claude_loaded: true, accounts: [{ts_ms: n - 9000, agent: 'claude', session: 'a', account: 'hadi@example.com'}, {ts_ms: n - 9000, agent: 'claude', session: 'b', account: 'third@example.com'}],
            prez: [one(-1, 'for hadi', 100, 'hadi@example.com'), one(-2, 'for third', 600, 'third@example.com'), one(-3, 'for codex', 10, 'hadi@example.com', 'codex')],
            claude: ['b', 'a'].map((s, i) => ({i: 'save-' + s, t: n + 4000 + i, m: 'claude-opus-5-5', p: '', s: false, e: '', n: s, a: 600, o: 1, r: 0, w: 0}))}); }""")
        check("each request counts the savings of its own account", list(zip(col(3), col(6)))[:2], [("1 hadi", "−76%"), ("4 third", "−70%")])  # 900 + 1,000 (git diff) and 400 + 970 (new one) waiting, 600 sent
        page.click("#s-cmd [data-s=n]")
        page.wait_for_timeout(1500)
        names = page.evaluate("() => [...document.querySelectorAll('#b-cmd .top span:first-child')].map(x => x.textContent)")
        check("bars by name", names[:-1], sorted(names[:-1]))
        check("no script errors", errors, [])
        chrome.close()
    print("ALL PASS" if not failed else f"{len(failed)} FAILED")
    return 1 if failed else 0


if __name__ == "__main__":
    sys.exit(main())
