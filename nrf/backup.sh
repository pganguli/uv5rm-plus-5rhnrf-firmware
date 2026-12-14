#!/usr/bin/env bash
# Back up a radio that still runs the STOCK firmware.
#
#   nrf/backup.sh [PORT]        (default PORT: /dev/ttyUSB0)
#
# Writes backup-<date>/factory_memory.img and calibration.img. Reads only.
# The radio must be on, at the main screen, with the cable fully in.
set -euo pipefail
NRF="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
REPO="$(dirname "$NRF")"
if [ -z "${IN_NRF_DEVSHELL:-}" ]; then
  cd "$REPO" && exec nix develop "path:$NRF" -c "$NRF/backup.sh" "$@"
fi
PORT="${1:-/dev/ttyUSB0}"
[ -e "$PORT" ] || { echo "No cable found at $PORT. Plug in the cable, or give the port: nrf/backup.sh /dev/ttyACM0"; exit 1; }
TOOLS="$REPO/UV-5RM Custom Firmware/source-changes"
OUT="$REPO/backup-$(date +%Y%m%d-%H%M%S)"
mkdir -p "$OUT"
python3 -I "$TOOLS/radio_read.py" "$PORT" "$OUT/factory_memory.img"
python3 -I "$TOOLS/radio_read.py" "$PORT" "$OUT/calibration.img" --calibration
(cd "$OUT" && sha256sum ./*.img > SHA256SUMS)
echo "Backup saved in $OUT. Keep a copy in a safe place."
