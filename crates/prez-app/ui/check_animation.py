#!/usr/bin/env python3
# PREZ dashboard: does the PROCESS animation really move? Copyright (c) 2026 Hadi Sarhangi Fard
# GitHub: https://github.com/Hadifard · LinkedIn: https://www.linkedin.com/in/hadi-sarhangi-fard-mech-eng
# Project: https://github.com/Hadifard/prez-ai · SPDX-License-Identifier: MIT
"""
Opens index.html in Chrome with made-up records and compares the pixels along each
pipe between moments: with fresh output, after 20 minutes and 10 hours without any,
with nothing recorded yet, on bypass and back, after an error, and in the mini window.

    pip install playwright        # uses the Chrome that is already installed
    python crates/prez-app/ui/check_animation.py [page.html]
"""
import pathlib
import sys

from playwright.sync_api import sync_playwright

PAGE = pathlib.Path(sys.argv[1] if len(sys.argv) > 1 else pathlib.Path(__file__).with_name("index.html")).resolve()
CONFIG = """prez.config({version: 'test', paused: false, level: 2, recommended: 2, safe_max: 3,
  levels: ['Light', 'Balanced', 'Strong', 'Max', 'Ultra'].map((name, i) => ({n: i + 1, name, budget: 8000 >> i}))})"""
# Replace the records. Each number is an age in minutes: compressed, passed through, bypassed.
RECORDS = """([comp, pass, byp]) => { const n = Date.now(), row = (kind, after) => m =>
    ({kind, t: n - m * 6e4, cmd: 'x', before: 4000, after, project: '', stages: {}, agent: ''});
  flow.P.length = 0; flow.amb = 0; S.sqz.length = 0; S.pass.length = 0;
  S.sqz.push(...comp.map(row('c', 1000)), ...byp.map(row('b', 4000))); S.sqz.sort((a, b) => a.t - b.t);
  for (const m of pass) S.pass.push({t: n - m * 6e4, before: 700}); S.dirty = true; }"""
# In how many of 8 steps did the pixels along the middle of each pipe change?
MOVES = """async () => { const mini = !!window.PREZ_MINI, c = document.querySelector(mini ? '#m-flow' : '#flow'), W = c.clientWidth, H = c.clientHeight;
  const G = mini ? MG : geo(W, H), d = c.width / W, k = mini ? Math.min(W / 300, H / 80) : 1, ox = mini ? (W - 300 * k) / 2 : 0, oy = mini ? (H - 80 * k) / 2 : 0;
  const pipes = mini ? {feed: [4, 100, G.inP[0][1]], blue: [G.ox + 60, 290, 6], green: [G.ox + 60, 290, 74]}
    : {feed: [G.T1.x + G.T1.w + 4, G.bx - 26, G.ym], comp: [G.bx + 34, G.U.x - 6, G.ym], byp: [G.bx + 20, G.T2.x - 6, G.yb],
       blue: [G.ox + 12, G.fx - 14, G.yc], green: [G.ox + 12, G.fx - G.fs - 14, G.yv]};
  const grab = () => Object.fromEntries(Object.entries(pipes).map(([n, [a, b, y]]) => [n,
    c.getContext('2d').getImageData(Math.round((ox + a * k) * d), Math.round((oy + y * k) * d) - 1, Math.max(1, Math.round((b - a) * k * d)), 3).data]));
  const moved = Object.fromEntries(Object.keys(pipes).map(n => [n, 0])); let was = grab();
  for (let i = 0; i < 8; i++) {
    await new Promise(r => setTimeout(r, 150)); await new Promise(requestAnimationFrame); const now = grab();
    for (const n in pipes) { let q = 0; for (let j = 0; j < now[n].length; j += 4)
      q += Math.abs(now[n][j] - was[n][j]) + Math.abs(now[n][j + 1] - was[n][j + 1]) + Math.abs(now[n][j + 2] - was[n][j + 2]) > 60; if (q > 3) moved[n]++; }
    was = now;
  }
  return moved; }"""
# The needles against the flow counted here from the records: everything since the last compressed output, at least 5 minutes.
NEEDLES = """() => { const n = Date.now(), c = Math.max(0, ...S.sqz.filter(e => e.kind === 'c').map(e => e.t)), w = c ? Math.max(3e5, n - c + 1) : 3e5;
  return {llm: flow.g.s[0], saved: flow.g.v[0], comp: flow.g.c[0], particles: flow.P.length,
    want: [...S.sqz, ...S.pass].filter(e => n - e.t < w).reduce((t, e) => t + e.before, 0) / (w / 6e4)}; }"""
# On bypass: particles found past the three-way valve on the way to the compressor.
ENTERING = """async () => { let k = 0; const c = document.querySelector('#flow'), G = geo(c.clientWidth, c.clientHeight), d = G.bx - G.T1.x - G.T1.w, L = plen(G.inP);
  for (let i = 0; i < 40; i++) { await new Promise(requestAnimationFrame); k += flow.P.filter(p => p.t > 0 && p.to !== 'b' && p.seg === 0 && p.t * L > d + 1).length; } return k; }"""
ALL = ("feed", "comp", "blue", "green")
failed = []


def check(name, good, info=""):
    print("PASS" if good else "FAIL", name, "" if good else info, flush=True)
    if not good:
        failed.append(name)


def until(page, test, seconds=30):
    """Wait for test(needles); a slow computer draws fewer frames, so there is no fixed time."""
    for _ in range(seconds * 5):
        n = page.evaluate(NEEDLES)
        if test(n):
            break
        page.wait_for_timeout(200)
    return n, bool(test(n))


def main():
    with sync_playwright() as p:
        chrome = p.chromium.launch(channel="chrome", headless=True)
        page, errors = chrome.new_page(viewport={"width": 1360, "height": 705}), []
        page.on("pageerror", lambda e: errors.append(str(e)[:200]))
        page.goto(PAGE.as_uri())
        page.evaluate(CONFIG)

        def running(name, *records, flow=True):
            page.evaluate(RECORDS, records)
            page.wait_for_timeout(700)
            n, equal = until(page, lambda n: abs(n["llm"] + n["saved"] - n["want"]) <= max(0.05, n["want"] * 0.02) and (n["saved"] > 0 and n["particles"] > 0) == flow)
            moved = page.evaluate(MOVES)
            check(name, equal and all(moved[k] >= 6 for k in ALL) and moved["byp"] == 0, (moved, n))

        running("output just now", [1, 2, 3], [2], [])
        running("no output for 20 minutes", [20, 21, 22], [], [])
        running("no output for 10 hours", [600, 610], [], [])
        running("only small, uncompressed outputs lately", [25], [1, 2, 3, 4], [])
        running("only bypassed outputs lately", [25], [], [1, 2])
        running("nothing recorded yet", [], [], [], flow=False)

        page.evaluate(RECORDS, [[20, 21], [], []])
        page.evaluate("prez.config({...S.cfg, paused: true})")
        page.wait_for_timeout(500)
        entering = page.evaluate(ENTERING)
        n, zero = until(page, lambda n: n["llm"] == n["saved"] == n["comp"] == 0)
        moved = page.evaluate(MOVES)
        check("bypass: nothing enters the compressor", entering == 0, entering)
        check("bypass: all three needles sink to zero", zero, n)
        check("bypass: only the feed and the bypass move", all(moved[k] >= 6 for k in ("feed", "byp")) and not any(moved[k] for k in ("comp", "blue", "green")), moved)
        page.evaluate("prez.config({...S.cfg, paused: false})")
        running("back from bypass, still no output", [20, 21], [], [])

        page.evaluate("prez.visible(false)")
        page.wait_for_timeout(400)
        page.evaluate("prez.visible(true)")
        running("hidden and shown again", [20], [], [])
        check("no page errors", not errors, errors)

        # an error in some frames, made on purpose
        page.evaluate("async () => { const u = S.usage; S.usage = null; S.dirty = true; for (let i = 0; i < 4; i++) await new Promise(requestAnimationFrame); S.usage = u; }")
        page.wait_for_timeout(500)
        moved = page.evaluate(MOVES)
        check("the animation goes on after an error", len(errors) > 0 and all(moved[k] >= 6 for k in ALL), (len(errors), moved))

        mini, errors = chrome.new_page(viewport={"width": 330, "height": 130}), []
        mini.on("pageerror", lambda e: errors.append(str(e)[:200]))
        mini.add_init_script("window.PREZ_MINI = true")
        mini.goto(PAGE.as_uri())
        mini.evaluate(CONFIG)
        mini.evaluate(RECORDS, [[600], [], []])
        mini.wait_for_timeout(1000)
        moved = mini.evaluate(MOVES)
        check("mini window, no output for 10 hours", all(v >= 6 for v in moved.values()) and not errors, (moved, errors))
        chrome.close()
    print("ALL PASS" if not failed else f"{len(failed)} FAILED")
    return 1 if failed else 0


if __name__ == "__main__":
    sys.exit(main())
