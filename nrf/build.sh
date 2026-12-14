#!/usr/bin/env bash
# Build the 5RHNRF firmware and, optionally, package it as a flashable .BF.
#
#   nrf/build.sh                       -> nrf/out/fw.bin
#   nrf/build.sh /path/to/factory_firmware
#                                      -> nrf/out/fw.bin + nrf/out/fw.BF
#
# factory_firmware is the folder from github.com/amoxu/Baofeng-UV-5RM-5RH-RE; the
# packager validates its encoder against those stock images before writing a .BF.
# Re-enters itself inside the pinned Nix dev shell when needed.
set -euo pipefail
NRF="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
REPO="$(dirname "$NRF")"
if [ -z "${IN_NRF_DEVSHELL:-}" ]; then
  # The dev shell breaks if started from a path containing spaces, so start it from REPO.
  cd "$REPO" && exec nix develop "path:$NRF" -c "$NRF/build.sh" "$@"
fi

FEATURES="ar5rm-nrf-bench-full-power"
SRC="$REPO/UV-5RM Custom Firmware"
OUT="$NRF/out"
TARGET="$REPO/target"
ELF="$TARGET/thumbv7em-none-eabi/release/bf5rh-fw"
mkdir -p "$OUT"
rm -f "$ELF" "$OUT/fw.bin" "$OUT/fw.BF"

export RUSTFLAGS="-C link-arg=-Tlink.x -C link-arg=--icf=all -C llvm-args=-enable-machine-outliner=always"
(cd "$SRC" && cargo build --release --manifest-path firmware-source/Cargo.toml \
   --config firmware-source/.cargo/config.toml --target-dir "$TARGET" --features "$FEATURES")
python3 -I "$SRC/source-changes/elf2bin.py" "$ELF" "$OUT/fw.bin" | grep -E "image|wrote"
cp "$ELF" "$OUT/fw.elf"

if [ $# -ge 1 ]; then
  python3 -I "$SRC/source-changes/wrap_bf.py" "$OUT/fw.bin" "$OUT/fw.BF" "$1" | tail -1
  sha256sum "$OUT/fw.BF"
fi
