#!/usr/bin/env python3
# PREZ dashboard: the event log. Copyright (c) 2026 Hadi Sarhangi Fard
# GitHub: https://github.com/Hadifard · LinkedIn: https://www.linkedin.com/in/hadi-sarhangi-fard-mech-eng
# Project: https://github.com/Hadifard/prez-ai · SPDX-License-Identifier: MIT
"""
Opens index.html in Chrome with made-up records and accounts and reads the event log back:
accounts, sorting, row numbers, and every row of the chosen range however long the table gets.

    python crates/prez-app/ui/check_log.py [screenshot.png]
"""
import pathlib
import re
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


def long_table(page):
    """9,000 outputs and 9,000 replies in 300 days: none may be missing, and only those in view may be drawn."""
    ms = page.evaluate("""() => { const n = Date.now(), H = 36e5, P = [], C = [], t0 = performance.now();
      for (let i = 0; i < 9000; i++) { const t = n - 1000 - i * .8 * H;
        P.push({ts_ms: t, cmd: 'long ' + i, before: 1000 + i, after: 100, source: 'hook', account: 'hadi@example.com'});
        C.push({i: 'long-' + i, t: t - 60000, m: 'claude-opus-5-5', p: '', s: false, e: '', n: 's2', a: 500 + i, o: 9, r: 0, w: 0}); }
      S.sqz = []; S.usage = new Map(); S.us = []; prez.ingest({type: 'init', claude_loaded: true, prez: P, claude: C, accounts: []});
      return performance.now() - t0; }""")
    size = lambda: page.evaluate("() => [table.list.length, document.querySelectorAll('#log .lrow').length < 90]")
    span = lambda r: page.click(f"#range [data-r='{r}']")
    top = lambda y: (page.evaluate("y => { document.querySelector('#log').scrollTop = y; }", y), page.wait_for_timeout(120))
    row = lambda i: page.evaluate(ROWS)[i]
    check("range buttons stand in the event log's title bar, between its name and PREZ/LLM/ALL", page.evaluate(
        "() => { const x = s => document.querySelector(s).getBoundingClientRect(), r = x('#range'), t = x('#ftabs'), n = document.querySelector('#range').previousElementSibling.getBoundingClientRect(); return n.right < r.left && r.right < t.left && r.top === t.top; }"), True)
    page.click("#ftabs [data-f=all]")
    want = page.evaluate("() => [36e5, 864e5, 6048e5, 2592e6, 314496e5].map(r => { S.range = r; const f = rangeWindow(Date.now()).from; S.range = 864e5; return S.sqz.filter(e => e.t >= f).length + [...S.usage.values()].filter(e => e.t >= f).length; })")
    got = []
    for r in (3600000, 86400000, 604800000, 2592000000, 31449600000):
        span(r)
        got.append(size())
    check("every row of 1h, 24h, 7d, 1m and 1y, and only those in view drawn", got, [[n, True] for n in want])
    check("1y holds all 18,000", got[-1][0], 18000)
    check("long ranges show the date", bool(re.fullmatch(r"\d\d [A-Z][a-z]{2} \d\d:\d\d", row(0)[1])), True)
    page.click("#ftabs [data-f=c]")
    check("the outputs counted above the table are its rows", page.evaluate("() => aggregate().rN === table.list.length"), True)
    top(1e9)
    check("last row", (row(-1)[0], row(-1)[3]), ("9000", "long 8999"))
    top(21 * 4000)
    first = lambda: page.evaluate("() => table.list[document.querySelector('#log').scrollTop / 21 | 0].cmd")
    held = first()
    page.evaluate("() => prez.ingest({type: 'delta', claude_loaded: true, claude: [], accounts: [], prez: [{ts_ms: Date.now(), cmd: 'just now', before: 1000, after: 30, source: 'hook'}]})")
    check("a new row does not move the rows being read", first(), held)
    top(0)
    check("the new row is number 1 and the numbers run on", ([r[0] for r in page.evaluate(ROWS)[:3]], row(0)[3]), (["1", "2", "3"], "just now"))
    page.click("#lhead [data-k=in]")
    check("sorted over the whole range", row(0)[3], "long 8999")
    cost = page.evaluate("() => { const t = performance.now(); for (let i = 0; i < 5; i++) renderLog(); return (performance.now() - t) / 5; }")
    print(f"     18,001 rows: loaded in {ms:.0f} ms, refreshed in {cost:.0f} ms")
    span(86400000)


def model_names(page):
    """The longest model names with their numbers, efforts and badges, at every window size and in long and short ranges."""
    page.evaluate("""() => { const n = Date.now(), M = ['claude-opus-5-6', 'claude-sonnet-5-6', 'claude-haiku-5-5', 'claude-fable-5-2', 'gpt-5.6-codex-max'];
      const claude = Array.from({length: 12000}, (_, i) => ({i: 'm' + i, t: n - 1000 - i * 5e4, m: M[i % 5], e: ['high', 'xhigh', 'max'][i % 3], s: i % 4 == 0, p: '', n: 's', a: 500 + i, o: 99999, r: 2e5, w: 9e3}));
      S.sqz = []; S.usage = new Map(); S.us = []; prez.ingest({type: 'init', claude_loaded: true, prez: [], claude, accounts: []}); }""")
    page.click("#ftabs [data-f=l]")
    cut = []
    for size in ((1180, 680), (1360, 690), (1440, 860), (1920, 1000)):
        page.set_viewport_size({"width": size[0], "height": size[1]})
        for r in (86400000, 31449600000):
            page.click(f"#range [data-r='{r}']")
            page.wait_for_timeout(80)
            cut += page.evaluate("""() => [...document.querySelectorAll('#log .lrow .d')].filter(d => { const end = d.getBoundingClientRect().right + .5, t = d.querySelector('.t');
              return t.scrollWidth > t.clientWidth + 1 || t.getBoundingClientRect().right > end; }).map(d => innerWidth + ': ' + d.innerText.replace(/\\n/g, ' '))""")
    check("no model name or number is cut, at any window size and range", sorted(set(cut)), [])
    page.click("#range [data-r='86400000']")


def main():
    with sync_playwright() as p:
        chrome = p.chromium.launch(channel="chrome", headless=True)
        page, errors = chrome.new_page(viewport={"width": 1440, "height": 860}), []
        page.on("pageerror", lambda e: errors.append(str(e)[:200]))
        page.goto(PAGE.as_uri())
        page.evaluate(FILL)
        page.hover("#log")  # holds the tab rotation
        col = lambda i: [r[i + 1] for r in page.evaluate(ROWS)]  # col(-1) is the row number
        head = lambda k: page.click(f"#lhead [data-k={k}]")
        check("newest first", col(2), ["git diff", "npm testCodex", "git log", "cargo test", "old record"])
        check("numbers and names", col(3), ["1 hadi", "3 hadi", "2 work (Acme)", "1 hadi", "—"])
        check("row numbers", col(-1), ["1", "2", "3", "4", "5"])
        head("acc")
        check("row numbers count from the top in every order", col(-1), ["1", "2", "3", "4", "5"])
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
        long_table(page)
        model_names(page)
        check("no script errors", errors, [])
        chrome.close()
    print("ALL PASS" if not failed else f"{len(failed)} FAILED")
    return 1 if failed else 0


if __name__ == "__main__":
    sys.exit(main())
