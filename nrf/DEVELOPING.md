# Developing

Read [README.md](README.md) first. This file is for changes to the firmware.

## Code map

Source: `UV-5RM Custom Firmware/firmware-source/src/`. Each file starts with a one-line
description (`//!`).

| Folder | Contents |
|---|---|
| `main.rs` | Start-up and the main loop |
| `board/` | MCU pin map, one file per part |
| `hal/` | MCU helpers: clock, delay, ADC, UART, timers |
| `drivers/` | Chip drivers. `fd6818b/` is the RF chip, split by topic |
| `device/` | Wrappers that the app uses: `radio/`, storage, keypad, display |
| `app/` | Radio logic: modes, keys, PTT, scan. `overlay/` loads and runs the apps |
| `ui/` | Screens. `standby/` is the main screen |
| `cps/` | Programming protocol over the K1 cable |
| `flash_map.rs` | SPI-flash layout and record formats |

Other folders:

| Folder | Contents |
|---|---|
| `firmware-source/apps/` | Apps that run from SPI flash (Settings, Text, FM, ...) |
| `firmware-source/abi/` | The interface between the firmware and the apps |
| `source-changes/` | Upstream PC tools: flash, read, CPS, app install, packaging |
| `nrf/` | This fork: build, tools, documents, backups |

## Build

`nrf/build.sh` does all steps. `nrf/env.sh` sets up the tools: the Nix shell from
`nrf/flake.nix` if Nix is installed, else rustup and a Python venv (`nrf/.venv`).
Both give the same binary. `NRF_NO_NIX=1` forces the rustup path.

| Setting | Value |
|---|---|
| Toolchain | Nightly, pinned in `flake.nix` and `env.sh` (keep them equal). `NRF_STABLE=1` selects stable Rust (3.5 KB larger). |
| Profile | `opt-level="z"`, fat LTO, one codegen unit |
| Nightly only | `-Zbuild-std=core`, `-Cpanic=immediate-abort` |
| Flags | Machine outliner, identical-code folding (`--icf=all`) |
| Check | `tools/check_outliner.py` runs after each build |

Do not add `-machine-outliner-reruns`. It caused a miscompile that froze the radio
([llvm/llvm-project#252296](https://github.com/llvm/llvm-project/issues/252296)).

The application area is 60 KB. `build.sh` prints the free bytes.

## Make a change

1. Make a branch.
2. Change the code. Keep one topic per commit.
3. Build with `nrf/build.sh`. Fix all warnings.
4. Verify the change (see the next table).
5. Flash and do the radio test below.
6. Commit. In the message, give the reason and any stock-firmware addresses.

| Type of change | Verification |
|---|---|
| Comments or documents only | The binary is byte-identical. Compare `nrf/out/fw.bin`. |
| Code moved to other files | `tools/move_check.py OLD.rs -- NEW/*.rs` |
| Code removed or changed, same behavior | `tools/equiv_check.py`, or `tools/verify_refactor.sh BASE` |
| New behavior | Radio test |

## Radio test

1. The radio starts. The main screen shows the battery.
2. Keys work: Up/Down, MENU (app list), Band (modes list).
3. FM → AM → USB → FM.
4. Receive on a busy channel. Hold V/M: the volume changes.
5. CPS read works: `python3 "UV-5RM Custom Firmware/source-changes/backup_radio.py" /dev/ttyUSB0 DIR`.
6. Transmit into a dummy load on each power level.

If the radio freezes, flash the previous image. To find the fault, write marker bytes
with `hal::uart::write_bytes(b"x")` and read the serial port during start-up.

## Stock firmware reference

The RF code follows the stock 5RH NRF v0.14 firmware. Decrypt it with
`bao_fw_tool.py UNPACK` from
[Baofeng-UV-5RM-5RH-RE](https://github.com/amoxu/Baofeng-UV-5RM-5RH-RE). Load the result
as ARM Thumb at `0x08001000`. [STOCK-PARITY.md](STOCK-PARITY.md) lists the compared
routines and values.

## Release

1. Build with `nrf/build.sh ../Baofeng-UV-5RM-5RH-RE/factory_firmware`.
2. Flash and do the radio test.
3. Tag the commit (`vX.Y.Z`) and push the tag.
4. `gh release create vX.Y.Z` with the image as `5rhnrf-firmware.BF` and its `SHA256SUMS`.
   Keep the file name: the README links to `releases/latest`.

## Tools

| Tool | Use |
|---|---|
| `tools/spi_dump.py` | Read the full 2 MB SPI flash (read-only) |
| `tools/check_outliner.py` | Reject images with unsafe outlined code (run by `build.sh`) |
| `tools/move_check.py` | Prove that a refactor only moved items |
| `tools/equiv_check.py` | Compare two builds function by function |
| `tools/verify_refactor.sh` | Build a base commit and the working tree, then compare |
| `tools/split_impl.py`, `tools/split_free.py` | Split a module into topic files (`tools/splits/*.json`) |
| `tools/remove_dead.py` | Remove items that rustc reports as unused |
| `tools/prune_nrf_cfg.py`, `tools/split_fd6818b.py` | One-time scripts, kept as a record |
