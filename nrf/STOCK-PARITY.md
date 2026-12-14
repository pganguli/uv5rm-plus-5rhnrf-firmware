# Stock parity notes (5RHNRF)

Reference: stock **5RH NRF v0.14** (`5RH_NRF_Fangti_V0.14_231124.BF` from
[Baofeng-UV-5RM-5RH-RE](https://github.com/amoxu/Baofeng-UV-5RM-5RH-RE/tree/main/factory_firmware/NRF_FD6818)),
decrypted with `bao_fw_tool.py` and disassembled at base `0x08001000`. The radios this
targets ship with v0.21/v0.22, for which no image is public, so anything Baofeng changed
after v0.14 is not reflected here. The stock register-write helper is at `0x08009FF4`
(`r0` = register, `r1` = value).

## Verified identical to stock

| Area | Stock location | Values |
|---|---|---|
| FD6818 init | `0x08008AE8` | reset `0x00=0x8000,0`; `0x37=0x1D0F`; RX AGC `0x13..0x10 = 03BE,037B,027B,007A`; `0x14=0x0019`, `0x49=0x2A38`, `0x7B=0x8420`, `0x19=0x1041`, `0x2A=0x4F18`; DTMF coeffs `0x09` x16; `0x21=0x06D8`; FSK `0x72=3065`, `0x5C=5665`, `0x5D=0F00`; `0x40 = (rd & 0xF000) \| 0x04D2`; `0x7D=E952`, `0x48=B3BF`, `0x1F=5454`, `0x3E=A037`, `0x77=88EF`, `0x4F=3732`, `0x26=13A0` |
| TX AF filters | `0x08008C38..52` | `0x74=0xFA02`, `0x44=0x8F88`, `0x45=0x3201`, written once, never calibrated |
| RX AF filters | (never written) | REG `0x2B` and `0x75/0x54/0x55` left at reset defaults |
| PA drive | `0x08009DDC`, table `0x0800E0E0` | gain `{0xFF, 0xD7, 0xFF}` by power index (High, Low, Mid); `0xC3` at Low in a VHF window; PA off `0x7F` |
| PA level | `0x08009954` | APC byte from the radio's tables at SPI `0xF000/0xF040/0xF080`, same frequency indexing |
| Power words | `0x08008AFC`, `0x08009AEA`, `0x08008CAE` | awake `0x1D0F`, RX `0x1F0F`, sleep `0x1D00` |
| Band classifier | `0x08006568` | <200 MHz = 0, 200-300 = 2, 300-400 = 3, >=400 = 1 |
| RF switch GPIOs | `front_end` `0x08008DC0` | REG `0x33`: RX switch GPIO5/6, TX switch GPIO3/4, split at 300 MHz (220 MHz shares the VHF path) |
| State words | `0x08009BB8` | RX `0xBFF1`, TX `0xC1FE`, tone `0x0302`, TX tone `0xC3FA` |
| TX key-up order | `0x08008FA0` / `0x08009F48` | switches off, wake, idle, freq + bandwidth, sub-audio, TX state, APC lookup, PA on, TX switch on |
| RX return | `0x08008E48` / `0x08009AE8` | switches off, RX power word, idle, freq, squelch, sub-audio, RX state |
| Bandwidth | `0x08009738` | `0x43` = `0x4048` / `0x3028` |
| TX deviation / scrambler | `0x08009E3C` | scrambler off: `0x31 &= ~2`, `0x40 = (rd & 0xF000) \| 0x04E0`, run on every RX/TX setup (on: `0x31 \|= 2`, tone from a 9-entry table, `\| 0x0450`; not implemented) |
| Sub-audio / tail / DCS / MDC / FSK | various | `0x52=0x0292`, tail `0x0471`, DCS baud `0x0AD7`, MDC `0x37C3`/`0x00B4`/`0x1B00` |
| MCU clock | `SystemInit` `0x0800C080` -> `0x0800B5C8` | HEXT 16 MHz, PLL /2 x13 = 104 MHz, `PLL_FREF=2`, flash PSR `0x153`, buses /1; USART1 `BAUDR=0x387` (`0x0800C7FA`) confirms 104 MHz |

## Different or unverified

- **Beep volume:** stock writes `0x48=0x800F` for beeps; this firmware uses `0xB8A2`.
- **Stock TX helper `0x080096C4`** (mic setup) was matched by role, not decoded.
- **Power-save duty cycle** is the project's own.
- **DTMF decode** (stock enables `0x24=0x8A7F`): not implemented.
- **Frequency-scan register** `0x32=0x8245` (used for scan and frequency copy): unused.
- **Crystal-trim table, AM squelch:** project's own, not from stock.
- **Clock fallback:** stock stays at 8 MHz HICK without PLL if the crystal fails; this
  firmware falls back to HICK/2 x26 = 104 MHz.
- **TX power and spectrum** have never been measured on a meter or analyser.
