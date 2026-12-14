# 5RHNRF firmware (Baofeng UV-5RM Plus)

Custom firmware for Baofeng UV-5RM Plus radios with the hardware ID `5RHNRF`. It is a
fork of the [AR-5RM NRF firmware](https://github.com/tpsmonitoruoche2024-web/AR-5RM-MDC1200).
The RF setup matches the stock firmware (see [STOCK-PARITY.md](STOCK-PARITY.md)).
License: GPL-3.0.

> **Warning**
> - You cannot go back to the stock firmware. No stock image exists for this hardware.
> - Make the backups in step 4 before you flash. They are the only copy of your
>   radio's calibration.
> - Transmit only on frequencies that your license permits.
> - This firmware is tested on one radio only.

## 1. Check your radio

1. Turn the radio off.
2. Hold **8** and turn the radio on.
3. Read the ID on the screen. Then turn the radio off.

Continue only if the ID is `5RHNRF`.

## 2. Get the equipment

- A Linux computer with [Nix](https://nixos.org/download) (flakes enabled).
- A K1 programming cable (CH340 USB cable or AIOC). Add your user to the group `dialout`.
- A charged battery.

## 3. Build the firmware

```sh
git clone https://github.com/amoxu/Baofeng-UV-5RM-5RH-RE ../Baofeng-UV-5RM-5RH-RE
nrf/build.sh ../Baofeng-UV-5RM-5RH-RE/factory_firmware
```

Run the commands from the root of this repository. The result is `nrf/out/fw.BF`.
The second repository supplies stock images that the packager uses to check its encoder.

## 4. Back up the radio (stock firmware only, one time)

1. Connect the cable. Push the plug fully into the radio.
2. Turn the radio on. Wait for the main screen.
3. Open the tool shell: `nix develop path:nrf`
4. Run:

```sh
T="UV-5RM Custom Firmware/source-changes"
python3 "$T/radio_read.py" /dev/ttyUSB0 backup/factory_memory.img
python3 "$T/radio_read.py" /dev/ttyUSB0 backup/calibration.img --calibration
```

Keep the `backup` folder in a safe place. The calibration read works only on the stock firmware.

## 5. Flash the firmware

1. Remove the battery.
2. Hold the two small side keys (not PTT).
3. Install the battery. The screen stays black: the radio is in bootloader mode.
4. In the tool shell, run:

```sh
python3 "$T/bootloader_probe.py" /dev/ttyUSB0
python3 "$T/flash_bf.py" nrf/out/fw.BF /dev/ttyUSB0 $(sha256sum nrf/out/fw.BF | cut -c1-64)
```

5. The radio restarts with the new firmware.

The bootloader is never changed. If a flash fails, do this step again.

## 6. Make a full flash image (one time)

Do this after the first start of the custom firmware. The radio must show the main screen.

```sh
python3 nrf/tools/spi_dump.py /dev/ttyUSB0 backup/spi_dump.bin
```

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
| `bootloader_probe.py` gets no answer | Push the plug fully in. Do the bootloader steps again. |
| "TX PROHIBITED" | Set **TXINH** to off. |
| The screen freezes after a flash | Flash a previous image. The bootloader always works. |
| The speaker is silent | Remove the plug from the K1 jack. A plug mutes the speaker. |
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
