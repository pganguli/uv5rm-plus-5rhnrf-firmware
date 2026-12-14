#!/usr/bin/env bash
# Flash a firmware image. Put the radio in bootloader mode first:
# remove the battery, hold the two small side keys, install the battery (screen stays black).
#
#   nrf/flash.sh [IMAGE] [PORT]   (defaults: nrf/out/fw.BF, /dev/ttyUSB0; any order)
set -euo pipefail
source "$(dirname "${BASH_SOURCE[0]}")/env.sh"
args=(); for a in "$@"; do case "$a" in /dev/*) args+=("$a") ;; *) args+=("$(realpath -m "$a")") ;; esac; done
set -- "${args[@]}"
nrf_enter default "$NRF/flash.sh" "$@"
PORT=/dev/ttyUSB0; IMAGE="$NRF/out/fw.BF"
for a in "$@"; do case "$a" in /dev/*) PORT="$a" ;; *) IMAGE="$a" ;; esac; done
[ -e "$PORT" ] || { echo "No cable found at $PORT. Plug in the cable, or give the port: nrf/flash.sh /dev/ttyACM0"; exit 1; }
TOOLS="$REPO/UV-5RM Custom Firmware/source-changes"
[ -f "$IMAGE" ] || { echo "No image at $IMAGE. Run nrf/build.sh, or download the .BF from the releases page."; exit 1; }
"$PY" -I "$TOOLS/bootloader_probe.py" "$PORT" | tail -1
"$PY" -I "$TOOLS/flash_bf.py" "$IMAGE" "$PORT" "$(sha256sum "$IMAGE" | cut -c1-64)"
echo "Done. The radio restarts with the new firmware."
