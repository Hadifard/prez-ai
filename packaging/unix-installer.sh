#!/bin/sh
# PREZ one-file installer for @OSNAME@.
# Copyright (c) 2026 Hadi Sarhangi Fard
# GitHub: https://github.com/Hadifard · LinkedIn: https://www.linkedin.com/in/hadi-sarhangi-fard-mech-eng
# Project: https://github.com/Hadifard/prez-ai · SPDX-License-Identifier: MIT
#
#   sh @FILE@
#
# Installs the `prez` command (PREZ @VERSION@) to ~/.local/bin, puts that folder on your PATH and
# sets up Claude Code. Options: PREZ_BIN=/other/folder, PREZ_NO_INIT=1 (skip the Claude Code setup).
# The program itself is attached below this script.
set -eu

case "$(uname -s)" in
  Linux) os=linux ;;
  Darwin) os=macos ;;
  *) os=other ;;
esac
if [ "$os" != "@OS@" ]; then
  echo "This installer is for @OSNAME@. Get the right one for your system at" >&2
  echo "https://github.com/Hadifard/prez-ai/releases/latest" >&2
  exit 1
fi
case "$(uname -m)" in
  x86_64 | amd64) arch=x64 ;;
  arm64 | aarch64) arch=arm64 ;;
  *) echo "PREZ: unsupported processor $(uname -m)" >&2; exit 1 ;;
esac

bin="${PREZ_BIN:-$HOME/.local/bin}"
tmp="$(mktemp -d)"
trap 'rm -rf "$tmp"' EXIT
line=$(awk '/^__PREZ_PAYLOAD_BELOW__$/ { print NR + 1; exit }' "$0")
tail -n +"$line" "$0" | tar -xzf - -C "$tmp"
src="$tmp/prez-$arch"
[ -f "$src" ] || src="$tmp/prez"
[ -f "$src" ] || { echo "PREZ: no program for $arch in this installer" >&2; exit 1; }

mkdir -p "$bin"
install -m 755 "$src" "$bin/prez" 2>/dev/null || { cp "$src" "$bin/prez"; chmod 755 "$bin/prez"; }
if [ "$os" = macos ]; then xattr -d com.apple.quarantine "$bin/prez" 2>/dev/null || true; fi
echo "Installed $bin/prez ($("$bin/prez" --version))"

case ":$PATH:" in
  *":$bin:"*) ;;
  *)
    for rc in "$HOME/.profile" "$HOME/.bashrc" "$HOME/.zshrc"; do
      if [ -f "$rc" ] || [ "$rc" = "$HOME/.profile" ]; then
        grep -qs '# added by PREZ' "$rc" || printf '\nexport PATH="%s:$PATH"  # added by PREZ\n' "$bin" >> "$rc"
      fi
    done
    echo "Added $bin to your PATH (open a new terminal to use it)." ;;
esac

if [ "${PREZ_NO_INIT:-0}" != "1" ]; then
  "$bin/prez" init
fi
echo
echo "Done. Restart Claude Code to use PREZ."
echo "Other agents: prez init --agent codex | copilot | antigravity     Docs: https://github.com/Hadifard/prez-ai"
exit 0
__PREZ_PAYLOAD_BELOW__
