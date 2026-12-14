#!/usr/bin/env bash
# Cross-builds ViceHook.dll and its larp loader (bin\xinput1_4.dll) from our pinned copies of the sources, so
# ViceSave runs without Kerosene.
#   ci/build-vicehook.sh OUT_DIR
# Sources: ViceHook (MIT) and MinHook (BSD-2), each pinned to the commit below. Bump a pin only after
# reviewing the diff. Override with VICEHOOK_REPO / MINHOOK_REPO, or SRC_REPO for a combined mirror.
# ci/patches/vicehook-vodka-loader.patch (Kerosene's, MIT, pinned by SHA-256) makes the loader look for
# mods beside vodka.exe, so the same build runs under Vodka.
# Env: VICEHOOK_DIR, MINHOOK_DIR (existing checkouts; else cloned), XWIN_DIR (default /opt/xwin/xwin, or
#      cargo-xwin's cache), JOBS.
set -euo pipefail
[ $# -eq 1 ] || { echo "usage: $0 OUT_DIR" >&2; exit 2; }
OUT=$(realpath -m "$1")

VICEHOOK_REPO=${VICEHOOK_REPO:-${SRC_REPO:-https://github.com/mods-and-performance/lisan-mp.git}}
MINHOOK_REPO=${MINHOOK_REPO:-${SRC_REPO:-https://github.com/TsudaKageyu/minhook.git}}
VICEHOOK_SHA=1f455cf52d5d4e4d722792cc6cebd95b3d009377
MINHOOK_SHA=9fbd087432700d73fc571118d6a9697a36443d88
PATCH=$(dirname "$(realpath "$0")")/patches/vicehook-vodka-loader.patch
PATCH_SHA256=3a27e4fcd19196d1e478d93a8599c58dbcf84331940a552d1c526a6a5f87f9a9
XWIN=${XWIN_DIR:-/opt/xwin/xwin}
[ -d "$XWIN/crt" ] || XWIN="$HOME/.cache/cargo-xwin/xwin"
JOBS=${JOBS:-$(nproc)}

W=$(mktemp -d)
trap 'rm -rf "$W"' EXIT

# fetch DIR REPO SHA: a checkout of exactly that commit
fetch() {
  git init -q "$1"
  git -C "$1" fetch -q --depth 1 "$2" "$3"
  git -C "$1" checkout -q FETCH_HEAD
}
V=${VICEHOOK_DIR:-}; [ -n "$V" ] || { V=$W/vicehook; fetch "$V" "$VICEHOOK_REPO" "$VICEHOOK_SHA"; }
MH=${MINHOOK_DIR:-}; [ -n "$MH" ] || { MH=$W/minhook; fetch "$MH" "$MINHOOK_REPO" "$MINHOOK_SHA"; }
for pair in "$V:$VICEHOOK_SHA" "$MH:$MINHOOK_SHA"; do
  d=${pair%%:*} want=${pair##*:}
  got=$(git -C "$d" rev-parse HEAD)
  [ "$got" = "$want" ] || { echo "$d is at $got, not the pinned $want" >&2; exit 1; }
done

[ "$(sha256sum "$PATCH" | cut -c1-64)" = "$PATCH_SHA256" ] || { echo "$PATCH is not the reviewed patch" >&2; exit 1; }
cp -r "$V" "$W/vicehook-patched"; V=$W/vicehook-patched
git -C "$V" apply "$PATCH"

SDKV=$(ls "$XWIN/sdk/include" | grep -E '^10\.' | sort -V | tail -1 || true)
INC=(/imsvc "$XWIN/crt/include" /imsvc "$XWIN/sdk/include/ucrt" /imsvc "$XWIN/sdk/include/um" /imsvc "$XWIN/sdk/include/shared")
LIBP=("/libpath:$XWIN/crt/lib/x86_64" "/libpath:$XWIN/sdk/lib/um/x86_64" "/libpath:$XWIN/sdk/lib/ucrt/x86_64")
CL=(clang --driver-mode=cl --target=x86_64-pc-windows-msvc -fuse-ld=lld /w -DNOMINMAX -DWIN32_LEAN_AND_MEAN
    /O2 /MT /utf-8 "${INC[@]}")
SYSLIBS=(kernel32.lib user32.lib gdi32.lib advapi32.lib shell32.lib ole32.lib psapi.lib)

obj_all() {
  local d=$1 flags=$2 f; shift 2
  mkdir -p "$d"
  for f in "$@"; do
    # flags word-split on purpose
    "${CL[@]}" $flags -Fo"$d/$(basename "$f").obj" -c -- "$f" &
    while [ "$(jobs -r | wc -l)" -ge "$JOBS" ]; do wait -n || true; done
  done
  wait || true
  for f in "$@"; do [ -s "$d/$(basename "$f").obj" ] || { echo "compile failed: $f" >&2; return 1; }; done
}
link() { lld-link /nologo "$@"; }
B=$W/build; mkdir -p "$B"

# MinHook (static)
obj_all "$B/mh" "/FIintrin.h -I$MH/include" "$MH/src/buffer.c" "$MH/src/hook.c" "$MH/src/trampoline.c" "$MH/src/hde/hde64.c"
llvm-lib /nologo /out:"$B/minhook.lib" "$B"/mh/*.obj

# ViceHook.dll
VS=(core overlay console trace input spawn)
obj_all "$B/vh" "/std:c++17 /EHa -I$V/src -I$V/sdk/inc -I$MH/include" $(for s in "${VS[@]}"; do echo "$V/src/$s.cpp"; done)
link /dll /out:"$B/ViceHook.dll" /implib:"$B/ViceHook.lib" "${LIBP[@]}" "$B"/vh/*.obj "$B/minhook.lib" \
  "${SYSLIBS[@]}" d2d1.lib dwrite.lib windowscodecs.lib

# xinput1_4.dll, the loader larp picks up from its bin folder
obj_all "$B/ld" "/std:c++17 -I$V/src" "$V/loader/xinput1_4.cpp"
link /dll /out:"$B/xinput1_4.dll" /def:"$V/loader/xinput1_4.def" "${LIBP[@]}" "$B"/ld/*.obj "${SYSLIBS[@]}"

mkdir -p "$OUT"
cp "$B/ViceHook.dll" "$B/xinput1_4.dll" "$OUT/"
cp "$V/LICENSE" "$OUT/ViceHook-LICENSE.txt"
[ -f "$V/NOTICE.md" ] && cp "$V/NOTICE.md" "$OUT/ViceHook-NOTICE.md"
cp "$MH/LICENSE.txt" "$OUT/MinHook-LICENSE.txt"
printf '%s + %s\n' "$VICEHOOK_SHA" "$(basename "$PATCH")" > "$OUT/vicehook-commit.txt"
echo "built ViceHook ${VICEHOOK_SHA:0:9} in $OUT"
