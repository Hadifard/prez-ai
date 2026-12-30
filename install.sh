#!/bin/sh
# PREZ installer for macOS and Linux.
# Copyright (c) 2026 Hadi Sarhangi Fard
# GitHub: https://github.com/Hadifard · LinkedIn: https://www.linkedin.com/in/hadi-sarhangi-fard-mech-eng
# Project: https://github.com/Hadifard/prez-ai · SPDX-License-Identifier: MIT
#
#   curl -fsSL https://raw.githubusercontent.com/Hadifard/prez-ai/main/install.sh | sh
#
# Installs the `prez` command to ~/.local/bin (override with PREZ_BIN=/path)
# and sets up the Claude Code hooks. Set PREZ_NO_INIT=1 to skip the hooks.
set -eu

REPO="Hadifard/prez-ai"
case "$(uname -s)" in
  Linux) os=linux ;;
  Darwin) os=macos ;;
  *) echo "prez: unsupported system $(uname -s); see https://github.com/$REPO#build-from-source" >&2; exit 1 ;;
esac
case "$(uname -m)" in
  x86_64 | amd64) arch=x64 ;;
  arm64 | aarch64) arch=arm64 ;;
  *) echo "prez: unsupported CPU $(uname -m); see https://github.com/$REPO#build-from-source" >&2; exit 1 ;;
esac

url="https://github.com/$REPO/releases/latest/download/prez-$os-$arch.tar.gz"
bin="${PREZ_BIN:-$HOME/.local/bin}"
mkdir -p "$bin"
tmp="$(mktemp -d)"
trap 'rm -rf "$tmp"' EXIT

echo "Downloading $url"
if command -v curl >/dev/null 2>&1; then
  curl -fsSL "$url" -o "$tmp/prez.tar.gz"
else
  wget -qO "$tmp/prez.tar.gz" "$url"
fi
tar -xzf "$tmp/prez.tar.gz" -C "$tmp"
install -m 755 "$tmp/prez" "$bin/prez" 2>/dev/null || { cp "$tmp/prez" "$bin/prez"; chmod 755 "$bin/prez"; }
echo "Installed $bin/prez ($("$bin/prez" --version))"

if [ "${PREZ_NO_INIT:-0}" != "1" ]; then
  "$bin/prez" init
fi

case ":$PATH:" in
  *":$bin:"*) ;;
  *) echo
     echo "Add $bin to your PATH, e.g.:  echo 'export PATH=\"$bin:\$PATH\"' >> ~/.profile" ;;
esac
echo
echo "Done. Restart Claude Code. Codex, Copilot CLI and Antigravity are set up too if found. Others: 'prez init --agent cursor|windsurf' in your project."
echo "Docs: https://github.com/$REPO"
