#!/bin/sh
# PREZ · https://github.com/Hadifard/prez-ai · by Hadi Sarhangi Fard (https://github.com/Hadifard)
# make-installer.sh <linux|macos> <version> <output> <file>... : one self-extracting installer
# holding the given programs (named prez-x64 / prez-arm64, or prez for a universal binary).
set -eu
os=$1; ver=$2; out=$3; shift 3
here=$(cd "$(dirname "$0")" && pwd)
case $os in linux) name=Linux ;; macos) name=macOS ;; esac
tmp=$(mktemp -d); trap 'rm -rf "$tmp"' EXIT
for f in "$@"; do cp "$f" "$tmp/"; done
sed -e "s/@OS@/$os/g" -e "s/@OSNAME@/$name/g" -e "s/@VERSION@/$ver/g" -e "s/@FILE@/$(basename "$out")/g" "$here/unix-installer.sh" > "$out"
(cd "$tmp" && tar -czf - *) >> "$out"
chmod +x "$out"
echo "$out: $(wc -c < "$out") bytes"
