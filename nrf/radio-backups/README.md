# Radio backups

Data from **one** radio: Baofeng UV-5RM Plus, ID `5RHNRF`, stock firmware v0.22.
No stock firmware image exists for this hardware, so this is a reference for the
factory state.

> **Warning**
> This data is specific to one unit. The calibration sets transmit power, squelch,
> crystal trim and deviation for that unit only. Do not write it to another radio.
> Read your own radio instead (see [../README.md](../README.md), step 4).

`5rhnrf-v0.22-stock/` (check with `sha256sum -c SHA256SUMS`):

| File | Contents |
|---|---|
| `calibration.img` | 448 bytes from SPI `0xF000-0xF27F`: transmit power (APC) tables, squelch tables, calibration block. Read with `radio_read.py --calibration` on the stock firmware. |
| `spi_dump.bin` | The full 2 MB SPI flash, read with `tools/spi_dump.py` after the first start of the custom firmware. Two reads were identical. |

Erased in `spi_dump.bin` (set to `0xFF`) to remove the owner's personal data:

| Address | Contents removed |
|---|---|
| `0x0000-0x7FFF`, `0x1A0000-0x1A7FFF` | Channel list (stock and firmware copy) |
| `0x8000-0x8FFF` | VFO frequencies |
| `0xA000-0xAFFF`, `0x1AA000-0x1AAFFF` | ANI code, DTMF settings, PTT-ID codes |
| `0xC000-0xCFFF` | Frequency records |

All other bytes are as read.
