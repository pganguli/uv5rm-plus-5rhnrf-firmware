# UV-5RM Plus (5RHNRF) firmware

Custom firmware for the Baofeng UV-5RM Plus. It works like the stock firmware, with
more power levels, a software volume control and the upstream apps.

> **Before you start**
> - Use it only on radios with the ID `5RHNRF`. It is tested on one radio only.
> - You cannot go back to the stock firmware.
> - Transmit only on frequencies that your license permits.

## Quick start

You need a Linux computer, a K1 programming cable, and a charged battery.
Run the commands in this folder.

1. **Get the files.**
   ```sh
   git clone https://github.com/pganguli/uv5rm-plus-5rhnrf-firmware
   cd uv5rm-plus-5rhnrf-firmware
   ```
   Download `5rhnrf-firmware.BF` from the
   [latest release](https://github.com/pganguli/uv5rm-plus-5rhnrf-firmware/releases/latest)
   into this folder. To build it yourself instead, see [Build](#build).
2. **Check the ID.** Turn the radio off. Hold **8** and turn it on. The screen must
   show `5RHNRF`.
3. **Back up.** Turn the radio on normally. Connect the cable.
   ```sh
   nrf/backup.sh
   ```
4. **Flash.** Remove the battery. Hold the two small side keys and install the battery.
   The screen stays black.
   ```sh
   nrf/flash.sh 5rhnrf-firmware.BF
   ```
5. **Install the apps.** Wait for the main screen.
   ```sh
   nrf/install_apps.sh
   ```
6. **Transmit.** After each power-up, set **TXINH** to off in the Settings app.

The scripts need Python 3 with the `venv` module (Debian/Ubuntu: `sudo apt install
python3-venv`). Your user must be in the group `dialout` (Fedora/Arch: `uucp`).
If a step fails, see [nrf/README.md](nrf/README.md).

## Build

Install one of these:

- [Nix](https://nixos.org/download) with flakes. It supplies all tools.
- [rustup](https://rustup.rs), a C compiler (`build-essential` or `gcc`) and git.
  The build script installs the pinned Rust version.

Then run:

```sh
git clone https://github.com/amoxu/Baofeng-UV-5RM-5RH-RE ../Baofeng-UV-5RM-5RH-RE
nrf/build.sh ../Baofeng-UV-5RM-5RH-RE/factory_firmware
```

The result is `nrf/out/fw.BF`. It is the same file as the release. To flash it, do
step 4 with `nrf/flash.sh` (no file name).

## More

- [nrf/README.md](nrf/README.md): full guide, troubleshooting, terms.
- [nrf/DEVELOPING.md](nrf/DEVELOPING.md): change the firmware.
- [nrf/UPSTREAM-README.md](nrf/UPSTREAM-README.md): the upstream AR-5RM documents and apps.

License: GPL-3.0. Fork of
[AR-5RM-MDC1200](https://github.com/tpsmonitoruoche2024-web/AR-5RM-MDC1200).
