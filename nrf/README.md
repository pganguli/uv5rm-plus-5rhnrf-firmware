# 5RHNRF custom firmware (Baofeng UV-5RM Plus)

A fork of the [AR-5RM NRF firmware](https://github.com/tpsmonitoruoche2024-web/AR-5RM-MDC1200)
(itself built on [bf-5rh-firmware-open](https://github.com/sophiel-meow/bf-5rh-firmware-open)),
for radios whose hold-**8** ID screen reads `5RHNRF`. Based on upstream release commit
`271f9a6`. GPL-3.0, like upstream (see `../LICENSE`).

The aim is a firmware that drives the hardware **the way stock does**, so RF behaviour
matches the factory radio. See [STOCK-PARITY.md](STOCK-PARITY.md) for what was compared
against the stock firmware and what is still open.

## Hardware this was checked on

| Part | Marking |
|---|---|
| MCU | `S17WA-001` (AT32F421C8T7-compatible, LQFP48) |
| RF transceiver | FD6818 |
| PA | HTL7G06S011P |
| SPI flash | Giantec GT25Q16-class (2 MB) |
| FM receiver | RDA5807M |
| MCU crystal | 16.000 MHz on PF0/PF1 |

## Changes from upstream 271f9a6

In order (see `git log 271f9a6..main` for the reasoning and stock addresses):

1. **High/Mid TX power** (port of upstream f944812): factory APC tables, driver gain
   0xFF at High/Mid as in the stock PA routine. TX inhibit still forced on at boot.
2. **Volume control:** hold **V/M** on the standby screen to cycle four AF DAC gain
   levels. Resets to loudest when the Settings app saves.
3. **Stock TX AF filter values** (0x74/0x44/0x45).
4. **No boot logo or startup tune.**
5. **Stock RX AF filters** (REG 0x2B and RX response registers left at defaults:
   de-emphasis and 3 kHz LPF on).
6. **MCU clocked from the 16 MHz crystal at 104 MHz** like stock, with a HICK fallback.
7. **5RHNRF-only source:** the non-NRF board code is removed.
8. **Dead code removed**, including code hidden behind `allow(dead_code)` (driver
   register maps and the SPI-flash format description are kept on purpose).
9. **Reorganised:** the RF driver, `Radio`, `App`, the app API (`app/overlay`) and the
   standby screen are split into topic modules (pure moves, checked with
   `tools/move_check.py`).
10. **ANI / PTT-ID machine ID and separator** read from the stored DTMF settings
    (was hard-coded to 000).
11. **Scrambler removed; stock TX deviation:** every RX/TX setup now does what the
    stock routine at 0x08009E3C does with the scrambler off.
12. **Toolchain:** crates updated, Rust 1.100.1 stable, and a pinned nightly build
    (default) that rebuilds `core` for size with immediate-abort panics: about 4 KB of
    flash free. No compiler warnings.

## Build

Needs Nix with flakes. From the repo root:

```sh
nrf/build.sh                                   # -> nrf/out/fw.bin, fw.elf
nrf/build.sh ~/src/Baofeng-UV-5RM-5RH-RE/factory_firmware   # also -> nrf/out/fw.BF
NRF_STABLE=1 nrf/build.sh                      # same, with the stable toolchain
```

The default build uses the nightly toolchain pinned in `flake.nix` (2026-12-13) with
`-Zbuild-std=core` and `-Cpanic=immediate-abort`; `NRF_STABLE=1` uses pinned stable
Rust 1.100.1 (about 3.5 KB larger). Both use `opt-level="z"`, fat LTO, one codegen unit,
the machine outliner and identical-code folding. Don't add `-machine-outliner-reruns`:
it miscompiled this firmware (an outlined helper returned through an unset register and
the radio froze while drawing the battery icon). `build.sh` runs
`tools/check_outliner.py` after every build and refuses images with that pattern. Builds reproduce
byte-for-byte for a given commit and toolchain.

A panic (firmware bug) stops the radio either way: immediate-abort traps to the fault
handler, which loops.

## Flash (Linux, any K1 programming cable)

Tools are upstream's, in `UV-5RM Custom Firmware/source-changes/`.

1. **Back up first, on stock firmware** (radio on, main screen). The calibration read
   only works on stock:
   ```sh
   python3 radio_read.py /dev/ttyUSB0 backup/factory_memory.img
   python3 radio_read.py /dev/ttyUSB0 backup/calibration.img --calibration
   ```
2. Battery out, hold **both side buttons**, battery in: black screen = bootloader.
3. ```sh
   python3 bootloader_probe.py /dev/ttyUSB0
   python3 flash_bf.py nrf/out/fw.BF /dev/ttyUSB0 $(sha256sum nrf/out/fw.BF | cut -c1-64)
   ```
4. With the custom firmware running, take a full SPI flash image (read-only, ~5 min):
   ```sh
   python3 nrf/tools/spi_dump.py /dev/ttyUSB0 spi_dump.bin
   ```

**There is no way back to the stock firmware** (no stock 5RHNRF v0.21/v0.22 image is
public). The bootloader is never touched, so a bad custom image can always be
reflashed.

After every power-up, turn **TXINH** off in the Settings app before transmitting. You
are responsible for staying in bands you are licensed for.

## Tools

| Tool | Purpose |
|---|---|
| `tools/spi_dump.py` | Read-only 2 MB SPI flash dump via the firmware's raw-read command |
| `tools/equiv_check.py` | Show two builds are functionally equivalent (same functions and code modulo addresses) |
| `tools/check_outliner.py` | Rejects images where an outlined helper calls out without saving its return address |
| `tools/move_check.py` | Proves a refactor only moved items (same text, other files), for code moves the binary check can't judge |
| `tools/verify_refactor.sh` | Builds a base commit and the working tree without outliner/ICF and runs `equiv_check.py` |
| `tools/split_impl.py`, `tools/split_free.py` | Split a type's `impl` / a module's functions into topic files (`tools/splits/*.json`) |
| `tools/split_fd6818b.py` | The one-off splitter used for the RF driver |
| `tools/prune_nrf_cfg.py` | The script that folded the `ar5rm-nrf` feature in |
| `tools/remove_dead.py` | Deletes items rustc reports as dead code, from `--message-format=json` output |

## Known gaps vs stock

DTMF decoding, CHIRP support, frequency copy, alarm, NOAA alerts, volume for the FM
broadcast app, and stock PTT-ID timing (the ANI machine ID and separator are read from
the stored DTMF settings, but sending follows this firmware's ANI setting rather than the
stock BOT/EOT "when to send" field). TX power and spectrum have not been measured.
