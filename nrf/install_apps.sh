#!/usr/bin/env bash
# Install the nine apps (Settings, Text, FM, ...) after the first flash.
#
#   nrf/install_apps.sh [PORT]   (default PORT: /dev/ttyUSB0)
#
# The radio must show the main screen of the custom firmware. Writes only empty app
# slots and reads every byte back. Does not change channels or settings.
set -euo pipefail
source "$(dirname "${BASH_SOURCE[0]}")/env.sh"
nrf_enter default "$NRF/install_apps.sh" "$@"
PORT="${1:-/dev/ttyUSB0}"
[ -e "$PORT" ] || { echo "No cable found at $PORT. Plug in the cable, or give the port: nrf/install_apps.sh /dev/ttyACM0"; exit 1; }
FW="$REPO/UV-5RM Custom Firmware"
APPS=("$REPO/AR-5RM Firmware/SETTINGS_AR5RM_DAYNIGHT.app")
for a in text chanmgr searchqt spectrum bandsweep foxhunt rptfinder fm; do APPS+=("$FW/apps/$a.app"); done
"$PY" -I "$FW/source-changes/install_new_apps.py" --preserve-stock "$PORT" - 64 "${APPS[@]}"
echo "Done. Open the apps with MENU."
