#!/usr/bin/env bash
# Prove a source refactor didn't change compiled logic.
#
#   nrf/tools/verify_refactor.sh [BASE_REV]     (default: HEAD)
#
# Builds BASE_REV and the current working tree in "verification mode": no machine
# outliner and no identical-code folding (both are whole-program passes whose output
# depends on function order, so pure code moves perturb them), and a 512K FLASH region
# so the larger image still links. Then runs equiv_check.py on the two builds.
# The shipping build applies the same outliner to the same code afterwards.
set -euo pipefail
NRF="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
REPO="$(dirname "$NRF")"
if [ -z "${IN_NRF_DEVSHELL:-}" ]; then
  cd "$REPO" && exec nix develop "path:$NRF" -c "$NRF/tools/verify_refactor.sh" "$@"
fi
BASE="${1:-HEAD}"
WORK="${TMPDIR:-/tmp}/nrf-verify"
rm -rf "$WORK" && mkdir -p "$WORK"
git -C "$REPO" archive "$BASE" "UV-5RM Custom Firmware/firmware-source" | tar -x -C "$WORK" --one-top-level=base
mkdir "$WORK/new"
(cd "$REPO" && tar -c --exclude=target "UV-5RM Custom Firmware/firmware-source") | tar -x -C "$WORK/new"
OBJCOPY="$(rustc --print sysroot)/lib/rustlib/x86_64-unknown-linux-gnu/bin/llvm-objcopy"
export RUSTFLAGS="-C link-arg=-Tlink.x -C llvm-args=-enable-machine-outliner=never"
for v in base new; do
  FS="$WORK/$v/UV-5RM Custom Firmware/firmware-source"
  sed -i 's/LENGTH = 60K/LENGTH = 512K/' "$FS/memory.x"
  (cd "$FS" && cargo build --release --config .cargo/config.toml --target-dir "$WORK/target-$v" \
     --features ar5rm-nrf-bench-full-power -q 2>"$WORK/$v.log") || { cat "$WORK/$v.log" | grep -E "^error" ; echo "BUILD FAILED: $v"; exit 1; }
  cp "$WORK/target-$v/thumbv7em-none-eabi/release/bf5rh-fw" "$WORK/$v.elf"
  "$OBJCOPY" -O binary -j .vector_table -j .text -j .rodata -j .data "$WORK/$v.elf" "$WORK/$v.bin"
done
echo "base $BASE: $(stat -c%s "$WORK/base.bin") bytes; new (working tree): $(stat -c%s "$WORK/new.bin") bytes"
python3 -I "$NRF/tools/equiv_check.py" nm "$WORK/base.elf" "$WORK/base.bin" "$WORK/new.elf" "$WORK/new.bin"
