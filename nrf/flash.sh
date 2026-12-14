#!/usr/bin/env bash
# Flash a firmware image. Put the radio in bootloader mode first:
# remove the battery, hold the two small side keys, install the battery (screen stays black).
#
#   nrf/flash.sh [PORT] [IMAGE]   (defaults: /dev/ttyUSB0, nrf/out/fw.BF)
set -euo pipefail
NRF="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
REPO="$(dirname "$NRF")"
if [ -z "${IN_NRF_DEVSHELL:-}" ]; then
  cd "$REPO" && exec nix develop "path:$NRF" -c "$NRF/flash.sh" "$@"
fi
PORT="${1:-/dev/ttyUSB0}"
[ -e "$PORT" ] || { echo "No cable found at $PORT. Plug in the cable, or give the port: nrf/flash.sh /dev/ttyACM0"; exit 1; }
IMAGE="$(realpath "${2:-$NRF/out/fw.BF}")"
TOOLS="$REPO/UV-5RM Custom Firmware/source-changes"
[ -f "$IMAGE" ] || { echo "No image at $IMAGE. Run nrf/build.sh first."; exit 1; }
python3 -I "$TOOLS/bootloader_probe.py" "$PORT" | tail -1
python3 -I "$TOOLS/flash_bf.py" "$IMAGE" "$PORT" "$(sha256sum "$IMAGE" | cut -c1-64)"
echo "Done. The radio restarts with the new firmware."
