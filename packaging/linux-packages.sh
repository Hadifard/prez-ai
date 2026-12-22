#!/bin/sh
# PREZ · https://github.com/Hadifard/prez-ai · by Hadi Sarhangi Fard (https://github.com/Hadifard)
# linux-packages.sh <version> <dist dir>: .deb and .rpm for x64 and arm64, and the one-file
# Linux installer, from prez-linux-{x64,arm64}.tar.gz in <dist dir>.
set -eu
ver=$1; dist=$(cd "$2" && pwd); here=$(cd "$(dirname "$0")" && pwd); root=$(cd "$here/.." && pwd)
work=$(mktemp -d); trap 'rm -rf "$work"' EXIT
desc="Token-saving output compression for AI coding agents"
for spec in x64:amd64:x86_64 arm64:arm64:aarch64; do
  a=${spec%%:*}; rest=${spec#*:}; deb=${rest%%:*}; rpm=${rest#*:}
  mkdir -p "$work/$a"; tar -xzf "$dist/prez-linux-$a.tar.gz" -C "$work/$a"
  cp "$work/$a/prez" "$work/prez-$a"

  # .deb
  d="$work/deb-$a"; mkdir -p "$d/DEBIAN" "$d/usr/bin" "$d/usr/share/doc/prez"
  install -m 755 "$work/$a/prez" "$d/usr/bin/prez"
  cp "$root/LICENSE" "$d/usr/share/doc/prez/copyright"
  cat > "$d/DEBIAN/control" <<CTL
Package: prez
Version: $ver
Architecture: $deb
Maintainer: Hadi Sarhangi Fard <Hadifard@users.noreply.github.com>
Section: devel
Priority: optional
Homepage: https://github.com/Hadifard/prez-ai
Description: $desc
 PREZ shortens long command output (builds, tests, logs, git) before an AI
 coding agent such as Claude Code, Codex or Copilot CLI reads it.
 After installing, run 'prez init' as your user to set up Claude Code.
CTL
  printf '#!/bin/sh\necho "PREZ is installed. Run: prez init   (as your user) to set up Claude Code."\n' > "$d/DEBIAN/postinst"
  chmod 755 "$d/DEBIAN/postinst"
  dpkg-deb --build --root-owner-group "$d" "$dist/prez_${ver}_${deb}.deb"

  # .rpm
  r="$work/rpm-$a"; mkdir -p "$r/SPECS"
  cat > "$r/SPECS/prez.spec" <<SPEC
Name: prez
Version: $ver
Release: 1
Summary: $desc
License: MIT
URL: https://github.com/Hadifard/prez-ai
%description
PREZ shortens long command output (builds, tests, logs, git) before an AI coding agent such
as Claude Code, Codex or Copilot CLI reads it. Run 'prez init' as your user after installing.
%install
mkdir -p %{buildroot}/usr/bin
install -m 755 $work/$a/prez %{buildroot}/usr/bin/prez
%files
/usr/bin/prez
%post
echo "PREZ is installed. Run: prez init   (as your user) to set up Claude Code."
SPEC
  rpmbuild -bb --target "$rpm" --define "_topdir $r" --define "debug_package %{nil}" --define "__os_install_post %{nil}" \
    --define "_build_id_links none" "$r/SPECS/prez.spec" >/dev/null
  cp "$r"/RPMS/*/prez-*.rpm "$dist/"
done
sh "$here/make-installer.sh" linux "$ver" "$dist/PREZ-Installer-Linux.sh" "$work/prez-x64" "$work/prez-arm64"
ls -la "$dist"
