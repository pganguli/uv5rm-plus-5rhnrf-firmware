# Full guide

This guide gives the details for each step of the quick start in
[../README.md](../README.md). Run all commands in the repository root.

> **Warning**
> - You cannot go back to the stock firmware. No stock image exists for this hardware.
> - Make the backup in step 3 before you flash. It is the only copy of your radio's
>   calibration.
> - Transmit only on frequencies that your license permits.
> - This firmware is tested on one radio only.

## 1. Check your radio

1. Turn the radio off.
2. Hold **8** and turn the radio on.
3. Read the ID on the screen. Then turn the radio off.

Continue only if the ID is `5RHNRF`.

## 2. Get the tools and the firmware

1. Install Python 3 with the `venv` module (Debian/Ubuntu: `python3-venv`). The
   scripts put their Python packages in `nrf/.venv`. With Nix, the scripts use Nix instead.
2. Add your user to the group `dialout` (Fedora/Arch: `uucp`). Log out and in again.
3. Download `5rhnrf-firmware.BF` from the
   [latest release](https://github.com/pganguli/uv5rm-plus-5rhnrf-firmware/releases/latest).
   Or build it (see [../README.md](../README.md#build)). A build writes `nrf/out/fw.BF`.

## 3. Back up (stock firmware only, one time)

1. Connect the cable. Push the plug fully into the radio.
2. Turn the radio on. Wait for the main screen.
3. Run `nrf/backup.sh`. If the cable is not `/dev/ttyUSB0`, give the port:
   `nrf/backup.sh /dev/ttyACM0`.

The script writes `backup-<date>/`. Keep it in a safe place. The calibration read works
only on the stock firmware.

## 4. Flash

1. Remove the battery.
2. Hold the two small side keys (not PTT).
3. Install the battery. The screen stays black: the radio is in bootloader mode.
4. Run `nrf/flash.sh 5rhnrf-firmware.BF`. For your own build, run `nrf/flash.sh`.

The radio restarts with the new firmware. The bootloader is never changed. If a flash
fails, do this step again.

## 5. Install the apps (one time)

1. Wait for the main screen.
2. Run `nrf/install_apps.sh`.

The script installs nine apps (Settings, Text, FM, Spectrum, ...) into empty slots. It
reads every byte back. It does not change channels or settings.

## 6. Make a full flash image (optional, one time)

Do this after the first start of the custom firmware. The radio must show the main screen.

```sh
nix develop path:nrf -c python3 nrf/tools/spi_dump.py /dev/ttyUSB0 spi_dump.bin
```

Without Nix, use `nrf/.venv/bin/python3` instead of `nix develop path:nrf -c python3`.
The read takes about 5 minutes. It reads only.

## Use the radio

| Task | Action |
|---|---|
| Transmit | After each power-up, set **TXINH** to off in the Settings app. |
| Change the volume | On the main screen, hold **V/M**. There are four levels. |
| Change the power level | In the Settings app, assign **POWER** to a side key (long press). |
| Program channels | Open `AR-5RM_CPS.html` (repository root) in Chrome or Edge. CHIRP does not work. |

## Troubleshooting

| Problem | Action |
|---|---|
| `nrf/flash.sh` gets no answer | Push the plug fully in. Do the bootloader steps again. |
| "TX PROHIBITED" | Set **TXINH** to off. |
| The screen freezes after a flash | Flash a previous image. The bootloader always works. |
| The speaker is silent | Remove the plug from the K1 jack. A plug mutes the speaker. |
| `install_apps.sh` reports too few empty slots | The apps are already installed. Nothing to do. |
| The scripts cannot open the port | Add your user to `dialout` (or `uucp`). Log out and in again. |
| CHIRP cannot connect | This is normal. The custom firmware uses a different protocol. |

## Known gaps

These stock features are not available: DTMF decode, CHIRP, frequency copy, alarm,
NOAA alerts, volume in the FM app, and the stock PTT-ID timing. Transmit power and
spectrum are not measured.

## Terms

| Term | Meaning |
|---|---|
| `.BF` | Encrypted firmware file that the bootloader accepts |
| APC | Automatic power control: the factory value that sets transmit power |
| CPS | Programming protocol over the K1 cable |
| K1 | The two-pin (3.5 mm + 2.5 mm) Kenwood-style accessory jack |
| SPI flash | The 2 MB memory chip with channels, settings and calibration |
| TXINH | Transmit inhibit. The firmware sets it at each power-up. |

## More

- [DEVELOPING.md](DEVELOPING.md): code map, build details, how to change the firmware.
- [STOCK-PARITY.md](STOCK-PARITY.md): comparison with the stock firmware.
- [radio-backups/README.md](radio-backups/README.md): the stock backups of one radio.
