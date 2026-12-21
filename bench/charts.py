#!/usr/bin/env python3
# PREZ benchmark charts. Copyright (c) 2026 Hadi Sarhangi Fard
# GitHub: https://github.com/Hadifard · LinkedIn: https://www.linkedin.com/in/hadi-sarhangi-fard-mech-eng
# Project: https://github.com/Hadifard/prez-ai · SPDX-License-Identifier: MIT
"""python bench/charts.py  ->  docs/img/*.svg from bench/results.json and bench/real-usage.json"""
import json, os
import matplotlib
matplotlib.use("Agg")
import matplotlib.pyplot as plt

HERE = os.path.dirname(os.path.abspath(__file__))
OUT = os.path.join(HERE, "..", "docs", "img")
os.makedirs(OUT, exist_ok=True)
G, G2, GRAY, RTK, INK, MUTED = "#13a66b", "#7fd8ae", "#c9cfd6", "#e8933a", "#1d232a", "#6b7480"
plt.rcParams.update({"font.family": "DejaVu Sans", "font.size": 10.5, "axes.edgecolor": "#d5dae0",
                     "axes.labelcolor": INK, "xtick.color": MUTED, "ytick.color": INK, "svg.fonttype": "none"})


def style(ax):
    for s in ("top", "right"):
        ax.spines[s].set_visible(False)
    ax.grid(axis="x", color="#eef1f4", zorder=0)
    ax.set_axisbelow(True)


res = json.load(open(os.path.join(HERE, "results.json")))
rows = res["rows"]

# 1. per command family: PREZ L2 vs RTK, same outputs
fams = []
for c in dict.fromkeys(r["command"] for r in rows):
    rs = [r for r in rows if r["command"] == c]
    raw = sum(r["raw"] for r in rs)
    p = 1 - sum(r["levels"]["2"] for r in rs) / raw
    rr = [r for r in rs if r.get("rtk") is not None]
    k = (1 - sum(r["rtk"] for r in rr) / sum(r["raw"] for r in rr)) if rr else None
    fams.append((c, p, k, raw))
fig, ax = plt.subplots(figsize=(8.2, 4.4), dpi=110)
y = range(len(fams))
ax.barh([i - .19 for i in y], [f[1] * 100 for f in fams], .36, color=G, label="PREZ (L2 Balanced)", zorder=3)
ax.barh([i + .19 for i in y], [(f[2] or 0) * 100 for f in fams], .36, color=RTK, label=f"RTK {res['rtk'].split()[-1] if res.get('rtk') else ''}", zorder=3)
for i, f in enumerate(fams):
    ax.text(f[1] * 100 + 1, i - .19, f"{f[1]*100:.0f}%", va="center", fontsize=9, color=INK)
    ax.text((f[2] or 0) * 100 + 1, i + .19, f"{f[2]*100:.0f}%" if f[2] is not None else "failed*", va="center", fontsize=9, color=MUTED)
ax.set_yticks(list(y)); ax.set_yticklabels([f[0] for f in fams]); ax.invert_yaxis()
ax.set_xlim(0, 105); ax.set_xlabel("tokens saved (higher is better)")
ax.set_title("Output tokens saved per command: flask, express, ripgrep", loc="left", fontsize=12, color=INK, pad=26)
ax.legend(frameon=False, loc="lower left", bbox_to_anchor=(0, 1.0), ncol=2, fontsize=9.5); style(ax)
fig.text(.01, .01, "* RTK 1.4.0 passed the find expression unquoted to find, which failed.", fontsize=8, color=MUTED)
fig.tight_layout(rect=(0, .03, 1, 1)); fig.savefig(os.path.join(OUT, "commands.svg")); plt.close(fig)

# 2. levels, with the lossless share
raw = sum(r["raw"] for r in rows)
fig, ax = plt.subplots(figsize=(8.2, 3.3), dpi=110)
names = ["L1 Minimal", "L2 Balanced\n(default)", "L3 Firm", "L4 Aggressive", "L5 Maximum"]
for i, L in enumerate("12345"):
    saved = 1 - sum(r["levels"][L] for r in rows) / raw
    st = {}
    for r in rows:
        for k, v in r["stages"][L].items():
            st[k] = st.get(k, 0) + v
    tot = sum(st.values()) or 1
    lossless = saved * (1 - st.get("budget", 0) / tot)
    ax.barh(i, lossless * 100, color=G, zorder=3, label="filters and cleanup (lossless)" if i == 0 else None)
    ax.barh(i, (saved - lossless) * 100, left=lossless * 100, color=G2, zorder=3, label="length cut, full copy kept" if i == 0 else None)
    ax.text(saved * 100 + 1, i, f"{saved*100:.1f}%", va="center", fontsize=9.5, color=INK, fontweight="bold")
ax.set_yticks(range(5)); ax.set_yticklabels(names); ax.invert_yaxis(); ax.set_xlim(0, 105)
ax.set_xlabel(f"tokens saved over all {len(rows)} outputs ({raw:,} tokens raw)")
ax.set_title("Compression level vs. tokens saved", loc="left", fontsize=12, color=INK, pad=26)
ax.legend(frameon=False, loc="lower left", bbox_to_anchor=(0, 1.0), ncol=2, fontsize=9); style(ax)
fig.tight_layout(); fig.savefig(os.path.join(OUT, "levels.svg")); plt.close(fig)

# 3. real usage
u = json.load(open(os.path.join(HERE, "real-usage.json")))
h = u["handled"]; hs = 1 - h["tokens_after"] / h["tokens_before"]
a = u["all_tool_output_chars"]; as_ = 1 - a["after"] / a["before"]
fig, (ax1, ax2) = plt.subplots(1, 2, figsize=(9.4, 3.3), dpi=110, gridspec_kw={"width_ratios": [1.25, 1]})
labels = ["outputs PREZ changed\n(RTK's way of counting)", "all tool output\n(incl. untouched source reads)"]
ax1.barh([0, 1], [hs * 100, as_ * 100], .5, color=[G, G2], zorder=3)
for yv, v in [(0, hs), (1, as_)]:
    ax1.text(v * 100 + 1, yv, f"{v*100:.1f}%", va="center", fontsize=9.5, color=INK, fontweight="bold")
ax1.set_yticks([0, 1]); ax1.set_yticklabels(labels); ax1.invert_yaxis(); ax1.set_xlim(0, 100)
ax1.set_xlabel("tokens saved")
ax1.set_title(f"Real usage: {u['outputs']:,} outputs, 6 days", loc="left", fontsize=11.5, color=INK)
style(ax1)
st = u["stages_tokens_saved"]; names = {"budget": "length cut (full copy kept)", "filter": "command filters", "similar": "similar lines",
                                         "ansi": "colors / progress", "dedupe": "repeated lines", "stack": "stack frames", "whitespace": "blank lines"}
items = sorted(st.items(), key=lambda i: -i[1]); tot = sum(st.values())
cols = [G2, G, "#0f7f52", "#5bbf94", "#9adfc0", "#c5ecd9", "#e3f6ec"]
ax2.pie([v for _, v in items], colors=cols[:len(items)], startangle=90, counterclock=False, wedgeprops={"width": .38, "edgecolor": "white"})
ax2.legend([f"{names[k]}  {v/tot*100:.0f}%" for k, v in items], frameon=False, loc="center left", bbox_to_anchor=(.95, .5), fontsize=8.5)
ax2.set_title("Where the saving came from", fontsize=11.5, color=INK)
fig.tight_layout(); fig.savefig(os.path.join(OUT, "real-usage.svg"), bbox_inches="tight"); plt.close(fig)
print("charts written to", os.path.abspath(OUT))
