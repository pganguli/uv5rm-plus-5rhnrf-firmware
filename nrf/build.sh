#!/usr/bin/env bash
# Build the 5RHNRF firmware and, optionally, package it as a flashable .BF.
#
#   nrf/build.sh                       -> nrf/out/fw.bin
#   nrf/build.sh /path/to/factory_firmware
#                                      -> nrf/out/fw.bin + nrf/out/fw.BF
#
# factory_firmware is the folder from github.com/amoxu/Baofeng-UV-5RM-5RH-RE; the
# packager validates its encoder against those stock images before writing a .BF.
# Works with Nix (pinned shell) or without (rustup + Python venv); see env.sh.
set -euo pipefail
source "$(dirname "${BASH_SOURCE[0]}")/env.sh"
# Default: pinned nightly, which can rebuild `core` for size (-Zbuild-std) and use
# the immediate-abort panic strategy (~3.5 KB smaller). NRF_STABLE=1 uses the pinned
# stable toolchain with the same profile instead.
SHELL_ATTR="nightly"; TC="$NRF_NIGHTLY"
[ -n "${NRF_STABLE:-}" ] && { SHELL_ATTR="default"; TC="$NRF_STABLE_TC"; }
[ $# -ge 1 ] && set -- "$(realpath "$1")"
nrf_enter "$SHELL_ATTR" "$NRF/build.sh" "$@"
nrf_rust "$TC"

FEATURES="ar5rm-nrf-bench-full-power"
SRC="$REPO/UV-5RM Custom Firmware"
OUT="$NRF/out"
TARGET="$REPO/target"
ELF="$TARGET/thumbv7em-none-eabi/release/bf5rh-fw"
mkdir -p "$OUT"
rm -f "$ELF" "$OUT/fw.bin" "$OUT/fw.BF"

# Size flags: whole-program machine outliner and identical-code folding. Cargo.toml's
# release profile adds opt-level="z", fat LTO and one codegen unit.
# Do NOT add -machine-outliner-reruns: it miscompiled this firmware (helpers that
# return through an unset register; the radio froze). tools/check_outliner.py below
# rejects that pattern.
RUSTFLAGS="-C link-arg=-Tlink.x -C link-arg=--icf=all"
RUSTFLAGS+=" -C llvm-args=-enable-machine-outliner=always"
if [ -z "${NRF_STABLE:-}" ]; then
  RUSTFLAGS+=" -Zunstable-options -Cpanic=immediate-abort"
  export CARGO_UNSTABLE_BUILD_STD=core
fi
export RUSTFLAGS
(cd "$SRC" && cargo build --release --manifest-path firmware-source/Cargo.toml \
   --config firmware-source/.cargo/config.toml --target-dir "$TARGET" --features "$FEATURES")
"$PY" -I "$SRC/source-changes/elf2bin.py" "$ELF" "$OUT/fw.bin" | grep -E "image|wrote"
cp "$ELF" "$OUT/fw.elf"
"$PY" -I "$NRF/tools/check_outliner.py" "$NM" "$OUT/fw.elf" "$OUT/fw.bin" || {
  rm -f "$OUT/fw.bin"; echo "refusing to produce an image with unsafe outlined code"; exit 1; }

if [ $# -ge 1 ]; then
  "$PY" -I "$SRC/source-changes/wrap_bf.py" "$OUT/fw.bin" "$OUT/fw.BF" "$1" | tail -1
  sha256sum "$OUT/fw.BF"
fi
