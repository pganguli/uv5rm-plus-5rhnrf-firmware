# UV-5RM Plus (5RHNRF) firmware

Custom firmware for the Baofeng UV-5RM Plus. It works like the stock firmware, with
more power levels, a software volume control and the upstream apps.

> **Before you start**
> - Use it only on radios with the ID `5RHNRF`. It is tested on one radio only.
> - You cannot go back to the stock firmware.
> - Transmit only on frequencies that your license permits.

## Quick start

You need a Linux computer with [Nix](https://nixos.org/download), a K1 programming
cable, and a charged battery. Run the commands in this folder.

1. **Check the ID.** Turn the radio off. Hold **8** and turn it on. The screen must
   show `5RHNRF`.
2. **Build.**
   ```sh
   git clone https://github.com/amoxu/Baofeng-UV-5RM-5RH-RE ../Baofeng-UV-5RM-5RH-RE
   nrf/build.sh ../Baofeng-UV-5RM-5RH-RE/factory_firmware
   ```
3. **Back up.** Turn the radio on normally. Connect the cable.
   ```sh
   nrf/backup.sh
   ```
4. **Flash.** Remove the battery. Hold the two small side keys and install the battery.
   The screen stays black.
   ```sh
   nrf/flash.sh
   ```
5. **Transmit.** After each power-up, set **TXINH** to off in the Settings app.

If a step fails, see [nrf/README.md](nrf/README.md).

## More

- [nrf/README.md](nrf/README.md): full guide, troubleshooting, terms.
- [nrf/DEVELOPING.md](nrf/DEVELOPING.md): change the firmware.
- [nrf/UPSTREAM-README.md](nrf/UPSTREAM-README.md): the upstream AR-5RM documents and apps.

License: GPL-3.0. Fork of
[AR-5RM-MDC1200](https://github.com/tpsmonitoruoche2024-web/AR-5RM-MDC1200).
