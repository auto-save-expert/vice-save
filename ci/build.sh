#!/usr/bin/env bash
# Builds the ViceSave bundle for Windows (x86_64, MSVC ABI, static CRT) with cargo-xwin. Runs the tests first.
#   ci/build.sh OUT_ZIP
# The zip lays out like a larp folder, so its "bin" and "mods" can be dragged onto larp's:
#   bin/xinput1_4.dll     ViceHook's loader (ci/build-vicehook.sh)
#   mods/ViceHook.dll     the script hook
#   mods/ViceSave.asi     the plugin
#   install.bat, install.ps1, INSTALL.txt, licenses/, BUILD.json
# Env: VICEHOOK_OUT, a folder ci/build-vicehook.sh already filled (else it is built here).
set -euo pipefail
[ $# -eq 1 ] || { echo "usage: $0 OUT_ZIP" >&2; exit 2; }
OUT=$(realpath -m "$1")
cd "$(dirname "$0")/.."
T=x86_64-pc-windows-msvc

cargo test -q
cargo xwin build -q --release --target $T

S=$(mktemp -d); trap 'rm -rf "$S"' EXIT
VH=${VICEHOOK_OUT:-}
if [ -z "$VH" ]; then VH="$S/.vicehook"; ci/build-vicehook.sh "$VH"; fi
mkdir -p "$S/mods" "$S/bin" "$S/licenses"
cp target/$T/release/vicesave.dll "$S/mods/ViceSave.asi"
cp "$VH/ViceHook.dll" "$S/mods/"
cp "$VH/xinput1_4.dll" "$S/bin/"
cp install/install.bat install/install.ps1 install/INSTALL.txt "$S/"
cp LICENSE "$S/licenses/ViceSave-LICENSE.txt"
cp "$VH"/*-LICENSE.txt "$VH"/*-NOTICE.md "$S/licenses/" 2>/dev/null || true
cp ci/patches/vicehook-vodka-loader.patch "$S/licenses/"
printf '{"name":"vicesave","version":"%s","commit":"%s","vicehook":"%s","built":"%s"}\n' \
  "$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -1)" \
  "$(git rev-parse HEAD 2>/dev/null || echo unknown)" "$(cat "$VH/vicehook-commit.txt")" \
  "$(date -u +%Y-%m-%dT%H:%M:%SZ)" > "$S/BUILD.json"
mkdir -p "$(dirname "$OUT")"; rm -f "$OUT"
(cd "$S" && zip -qr "$OUT" bin mods install.bat install.ps1 INSTALL.txt licenses BUILD.json)
echo "built $OUT"
