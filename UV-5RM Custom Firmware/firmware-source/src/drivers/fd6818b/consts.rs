//! FD6818 register addresses, bit fields, values and tables.
//! See nrf/STOCK-PARITY.md for which values come from the stock firmware.

#![allow(dead_code)]

pub(super) const BIT_DELAY_US: u32 = 1;
pub(super) const REG_FREQ_LO: u8 = 0x38;
pub(super) const REG_FREQ_HI: u8 = 0x39;
pub(super) const REG_STATE: u8 = 0x30; // REG_03H in datasheet
pub(super) const REG_BANDWIDTH: u8 = 0x43;
/// REG 0x30 is the master block-enable word (datasheet prints it as
/// "REG_03H", but the bit layout matches these values bit-for-bit):
///
/// | bit     | field                                        |
/// |---------|----------------------------------------------|
/// | [15]    | vco_cal_en                                   |
/// | [14]    | pabias_en (voltage itself is REG_PA_BIAS)    |
/// | [13:10] | rxlink_en (LNA, MIXER, FILTER, ADC)          |
/// | [9]     | afout_en â€” 1 = enable AFOUT DAC              |
/// | [8:4]   | pll_en                                       |
/// | [3]     | padrv_en                                     |
/// | [2]     | micin_en â€” 1 = enable MICIN ADC              |
/// | [1]     | txon                                         |
/// | [0]     | rxon                                         |
pub(super) const STATE_RX_ON: u16 = 0xBFF1; // 1 0 1111 1 11111 0001
pub(super) const STATE_TX_ON: u16 = 0xC1FE; // 1 1 0000 0 11111 1110
pub(super) const BANDWIDTH_WIDE: u16 = 0x3028;
pub(super) const BANDWIDTH_NARROW: u16 = 0x4048;
pub(super) const REG_SOFT_RESET: u8 = 0x00;
pub(super) const REG_POWER: u8 = 0x37;
pub(super) const REG_RXAGC_1: u8 = 0x13;
pub(super) const REG_RXAGC_2: u8 = 0x12;
pub(super) const REG_RXAGC_3: u8 = 0x11;
pub(super) const REG_RXAGC_4: u8 = 0x10;
pub(super) const REG_RXAGC_5: u8 = 0x14;
pub(super) const REG_RXAGC_6: u8 = 0x49;
pub(super) const REG_AGC_MODE: u8 = 0x7E;
pub(super) const AGC_INDEX_BY_RANK: [u16; 8] = [3, 2, 1, 0, 7, 6, 5, 4];
pub(super) const RXAGC_5_FM: u16 = 0x0019;
pub(super) const RXAGC_6_FM: u16 = 0x2A38;
pub(super) const RXAGC_5_AM: u16 = RXAGC_5_FM;
pub(super) const RXAGC_6_AM: u16 = RXAGC_6_FM;
pub(super) const REG_RSSI_TABLE_LO: u8 = 0x7B;
/// PA bias output voltage: [3:0] pabias_out, 0000=1.3V .. 1111=2.8V.
pub(super) const REG_PA_BIAS: u8 = 0x19;
pub(super) const REG_DEVIATION: u8 = 0x40;
pub(super) const REG_MIC_SENS: u8 = 0x7D;
pub(super) const REG_VOLUME: u8 = 0x48;
pub(super) const REG_PLL_VCO_BIAS: u8 = 0x1F;
pub(super) const REG_FIXED_3E: u8 = 0x3E;
pub(super) const REG_ANTI_SPUR: u8 = 0x77;
pub(super) const REG_OOB_NOISE: u8 = 0x4F;
pub(super) const REG_DISTORTION: u8 = 0x26;
pub(super) const REG_RSSI: u8 = 0x67;
// FIXME: REG_64 not work? will produce ~20dbm gap between Wide & Narrow
pub(super) const RSSI_SETTLE_US_WIDE: u32 = 3000;
pub(super) const RSSI_SETTLE_US_NARROW: u32 = 12000;
pub(super) const REG_2A: u8 = 0x2A;
pub(super) const REG_SCRAMBLE: u8 = 0x31;
pub(super) const REG_CTCSS: u8 = 0x51;
/// "CTCSS0" tone bank (the one actually transmitted/decoded); [13]=1
/// selects a second bank always held at the fixed 55.1Hz tail-elimination
pub(super) const REG_SUBAUDIO_FREQ: u8 = 0x07;
/// REG 0x68: raw CTCSS frequency word as auto-decoded off air (bit15 = "not
/// found" flag, bits[12:0] the raw word -- same units as `subaudio_reg_word`
/// produces, convert with `ctcss_raw_to_tenths_hz`). Only valid while
/// `set_subaudio_scan_filter(true)` is active.
pub(super) const REG_CTS_RAW: u8 = 0x68;
/// REG 0x69/0x6A: raw 23-bit DCS/CDCSS codeword as auto-decoded off air,
/// split as two 12-bit halves (0x69 bit15 = "not found" flag).
pub(super) const REG_DCS_HI: u8 = 0x69;
pub(super) const REG_DCS_LO: u8 = 0x6A;
/// REG 0x32: hardware wideband frequency-scan control (used by Search
/// mode's frequency-hunt). BIT0 enable; bits[15:14] scan-time (00=0.2s,
/// 01=0.4s, 10=0.8s, 11=1.6s per attempt).
pub(super) const REG_FREQ_SCAN_CTRL: u8 = 0x32;
pub(super) const FREQ_SCAN_BASE: u16 = 0x0244;
/// REG 0x0D/0x0E: raw frequency-counter readback while the hardware
/// frequency-scan circuit is hunting. 0x0D bit15 is a "not ready yet" flag;
/// bits[10:0] are the counter's high bits, 0x0E holds the low 16 bits.
pub(super) const REG_FREQ_SCAN_HI: u8 = 0x0D;
pub(super) const REG_FREQ_SCAN_LO: u8 = 0x0E;
pub(super) const REG_SUBAUDIO_THRESH: u8 = 0x52;
pub(super) const SUBAUDIO_THRESH_VALUE: u16 = 0x0292;
/// REG 0x78: RSSI-based squelch threshold, 0.5dB/step.
/// [15:8] rssi_sq_th_in (squelch opens), [7:0] rssi_sq_th_out (squelch closes).
pub(super) const REG_SQUELCH: u8 = 0x78;
pub(super) const REG_STATUS: u8 = 0x0C;
pub(super) const STATUS_SQ_OPEN: u16 = 0x0002;
pub(super) const STATUS_SUBAUDIO_MATCH: u16 = 0x0400;
pub(super) const STATUS_TAIL_DETECTED: u16 = 0x0800;
pub(super) const STATUS_DCS_MATCH_NORMAL: u16 = 0x4000;
pub(super) const STATUS_DCS_MATCH_INVERTED: u16 = 0x8000;
/// REG 0x08: the encoded 23-bit DCS/CDCSS bitstream, written as two 12-bit
/// halves (low half first, high half with bit15 set as a "this is the high
/// half" flag).
pub(super) const REG_DCS_DATA: u8 = 0x08;
/// Standard DCS/CDCSS Golay(23,12) FEC generator constant
pub(super) const DCS_GOLAY_POLY: u16 = 0x0C75;
/// `REG_SUBAUDIO_FREQ` value for the DCS/CDCSS bitstream's fixed 134.4 bit/s
/// clock: same frequency-word formula as a CTCSS tone (`tenths_hz *
/// 206489/100000`) evaluated at 134.4Hz, i.e. the digital-squelch baud rate
/// riding on the same register bank as the analog tone would.
pub(super) const DCS_BAUD_WORD: u16 = 0x0AD7;
pub(super) const SUBAUDIO_TAIL_WORD: u16 = 0x01CD | 0x2000;
/// REG 0x07 **bank0** (bit13=0), same 55.1Hz tone as the bank1 constant
/// above but written to the other bank: `send_tail()` briefly overwrites
/// whatever the channel's own CTCSS tone was with this, rather than
/// running a second tone alongside it.
pub(super) const SEND_TAIL_WORD: u16 = 0x0471;
/// REG 0x33: chip-internal GPIO. bits[15:8] = output-enable-bar (active
/// low, per bit), bits[7:0] = output value (per bit).
///
/// The stock routine is `front_end(band, mode)` with three modes, and each
/// mode touches *only one* of two independent 2-way switches:
///
/// | mode | switch driven      | low bands (<300MHz) | high bands (>=300MHz) |
/// |------|--------------------|---------------------|-----------------------|
/// | 0    | both, all released | -                   | -                     |
/// | 1 RX | GPIO5 / GPIO6      | GPIO5=1, GPIO6=0    | GPIO6=1, GPIO5=0      |
/// | 2 TX | GPIO3 / GPIO4      | GPIO3=1, GPIO4=0    | GPIO4=1, GPIO3=0      |
///
/// So GPIO5/GPIO6 is the **RX** band switch and GPIO3/GPIO4 is the **TX**
/// band switch
///
/// The band grouping is `front_end`'s own caller-side classifier
/// (`0x8006568`): `<200MHz` = 0, `200-300` = 2, `300-400` = 3, `>=400` = 1,
/// and the routine groups {0,2} against {1,3} -- i.e. a plain split at
/// 300MHz, which is exactly what `device::radio::Band::from_freq_hz` already
/// does, so `Band` maps onto this table directly.
pub(super) const REG_GPIO: u8 = 0x33;
pub(super) const GPIO3: u16 = 0x08; // TX switch, low bands (<300MHz)
pub(super) const GPIO4: u16 = 0x10; // TX switch, high bands (>=300MHz)
pub(super) const GPIO5: u16 = 0x20; // RX switch, low bands (<300MHz)
pub(super) const GPIO6: u16 = 0x40; // RX switch, high bands (>=300MHz)
/// REG 0x36: PA enable/gain register. REG_28H in Datasheet.
///
/// | bits  | field                                                     |
/// |-------|-----------------------------------------------------------|
/// | [15:8]| APC target (calibrated per-radio/per-band, from flash)    |
/// | [7]   | PACTL output enable, 1 = on                               |
/// | [6]   | reserved                                                  |
/// | [5:3] | `padrv_gain`, 111 = max .. 000 = min (BK4819 numbering)   |
/// | [2:0] | `pa_gain_vreg`, 111 = max .. 000 = min (BK4819 numbering) |
///
/// The low byte here is BK4829's own fixed gain word: not varied by power
/// level, only by band. The real per-radio/per-band level control is the APC
/// target in the top byte, read from the SPI-flash TX power tables
/// (0xF000-0xF0A0).
///
/// **This gain word tracks the vendor codebase, not the RF chip** -- worth
/// stating because two earlier revisions of this file each got it wrong in
/// a different direction. The two available lineages disagree, and each is
/// internally consistent across the axis you would expect to matter:
///
/// | lineage                            | gain word                     | indexed by      |
/// |------------------------------------|-------------------------------|-----------------|
/// | Baofeng SDK (K6 + 5RH, BK4819)     | `{0xFF, 0xD7, 0xFF}`, off `0x7F` | `txPower % 3` |
/// | Quansheng SDK (K5/K1, **both** chips) | `0x88` <280MHz / `0xA2` above | frequency      |
///
/// Two controlled comparisons pin this down:
///
/// - **Chip changes, value doesn't**: `uv-k1-k5v3-firmware-custom` carries
///   `bk4819.c` and `bk4829.c` side by side for the same board. That port
///   is real, not a copy -- it retunes `REG_37` (`0x9D1F`/`0x9F1F` against
///   `0x1D0F`/`0x1F0F`) among ~600 changed lines -- yet it leaves REG 0x36's
///   gain word byte-identical, commenting the original expression out and
///   substituting the same values in hex.
/// - **Chip same, value differs**: Baofeng's BK4819 boards use
///   `{0xFF, 0xD7, 0xFF}` (K6's stock `Rfic_SetPA()` in
///   `src/Driver/DevFD6818.c`, and the 5RH stock firmware disassembled at
///   `nrf014.dis` @ `0x8009ddc`, table `0x0800e0e0` -- the same vendor
///   function byte for byte, the 5RH only adding a `0xC3` carve-out at the
///   Low index inside 155-175MHz), while Quansheng's BK4819 board uses
///   `0x88`/`0xA2`.
///
/// So neither "copy the stock firmware for this board" nor "copy the driver
/// for this chip" is automatically right. The values below are the
/// Quansheng ones, kept identical to K6's own `fd6818b.rs` so the two Rust
/// firmwares share one recipe; on this board they measure at the rated
/// 8W/5W/2W across the three power levels, which is the actual reason to
/// trust them.
///
/// Note also that Baofeng's per-power indexing is a refinement *on top of*
/// the APC target, not the power control itself: its table is
/// `{High: 0xFF, Low: 0xD7, Mid: 0xFF}` -- only the Low entry deviates, i.e.
/// "max drive, except back the internal driver off at low power". The level
/// itself comes from `<15:8>` either way.
pub(super) const REG_PA: u8 = 0x36;
/// PACTL disabled, gain forced to the UHF word (don't-care while gated
/// off).
pub(super) const PA_OFF_VALUE: u16 = 0x007F;
/// DTMF Goertzel-style coefficient table.
/// Same physical register (0x09) is
/// written 16 times; the coefficient's table index is packed into the top
/// 4 bits of each write and the coefficient itself into the low 12 bits.
pub(super) const REG_DTMF_COEF: u8 = 0x09;
pub(super) const DTMF_COEF_TABLE: [u16; 16] = [
    0x006F, 0x106B, 0x2067, 0x3062, 0x4050, 0x5047, 0x603A, 0x702C, 0x8041,
    0x9037, 0xA025, 0xB017, 0xC0E4, 0xD0CB, 0xE0B5, 0xF09F,
];
/// REG 0x72: FSK baud-rate select while in FSK work mode, or the DTMF
/// tone-2 frequency word while in DTMF work mode, same physical register,
/// meaning depends on which mode `REG_WORK_MODE` currently selects.
pub(super) const REG_FSK_BAUD: u8 = 0x72;
pub(super) const REG_FSK_5C: u8 = 0x5C;
pub(super) const REG_FSK_5D: u8 = 0x5D;
pub(super) const FSK_BAUD_1200: u16 = 0x3065; // <<1 for 2400
pub(super) const FSK_5C_VALUE: u16 = 0x5665;
/// `(FSK_LEN * 2 - 1) << 8`, FSK_LEN = 8
pub(super) const FSK_5D_VALUE: u16 = 0x0F00; // 0d15<<8 =0b0000_1111 << 8 = 0x0F00
/// REG 0x3F: baseband work-mode select (which special demod/mod block is
/// active). `REG_STATUS` (0x0C) bit0 is the shared "new data ready"
/// interrupt flag for whichever of these is currently selected.
pub(super) const REG_WORK_MODE: u8 = 0x3F;
pub(super) const WORK_MODE_DTMF: u16 = 0x0800;
pub(super) const WORK_MODE_FSK_RX: u16 = 0x2000;
pub(super) const WORK_MODE_FSK_TX_IRQ: u16 = 0x8000;
/// REG 0x02: write 0 to clear the pending work-mode interrupt flag.
pub(super) const REG_INT_CLEAR: u8 = 0x02;
pub(super) const REG_DTMF_ENABLE: u8 = 0x24;
pub(super) const DTMF_ENABLE_BASE: u16 = 0x807F;
pub(super) const DTMF_THRESHOLD: u16 = 130; // higher to ensure acc.
/// REG 0x0B[11:8]: last decoded DTMF digit nibble (keypad order: 0-9, then
/// A-D, then *, #, matching `DTMF_KEYPAD`'s index order).
pub(super) const REG_DTMF_RESULT: u8 = 0x0B;
/// Fixed TX gain for the dual-tone oscillator while dialing DTMF (tone1
/// bits[14:8], tone2/FSK bits[6:0]).
pub(super) const DTMF_TX_GAIN: u16 = 0xE0E0;
/// Standard telephone DTMF row/column tone pairs (Hz) for keypad digits in
/// `0..=9, A..=D, *, #` order -- the public DTMF standard, identical on
/// every phone and radio that supports it, not specific to this hardware.
pub(super) const DTMF_KEYPAD: [(u16, u16); 16] = [
    (941, 1336), // 0
    (697, 1209), // 1
    (697, 1336), // 2
    (697, 1477), // 3
    (770, 1209), // 4
    (770, 1336), // 5
    (770, 1477), // 6
    (852, 1209), // 7
    (852, 1336), // 8
    (852, 1477), // 9
    (697, 1633), // A
    (770, 1633), // B
    (852, 1633), // C
    (941, 1633), // D
    (941, 1209), // *
    (941, 1477), // #
];
/// REG 0x58/0x59/0x5A-0x5D/0x5F: generic raw FSK modem (preamble, sync,
/// framing length, and the TX/RX FIFO). Shared substrate for any
/// byte-oriented FSK signaling; the DTMF/single-tone oscillator lives on
/// different registers entirely.
pub(super) const REG_FSK_PREAMBLE: u8 = 0x58;
pub(super) const REG_FSK_CONTROL: u8 = 0x59;
pub(super) const REG_FSK_FIFO: u8 = 0x5F;
pub(super) const FSK_CONTROL_BASE: u16 = 0x0028;
pub(super) const FSK_CONTROL_RX_FIFO_CLEAR: u16 = 0x4000;
pub(super) const FSK_CONTROL_TX_FIFO_CLEAR: u16 = 0x8000;
pub(super) const FSK_CONTROL_RX_EN: u16 = 0x1000;
pub(super) const FSK_CONTROL_TX_EN: u16 = 0x0800;
/// Raw FSK word count per frame (8 x 16-bit words = 16 bytes).
pub(super) const FSK_FRAME_LEN: usize = 8;
/// MDC1200 roger tone
pub(super) const MDC_PREAMBLE: u16 = 0x37C3;
pub(super) const MDC_GAIN: u16 = 0x00B4;
/// REG 0x3F value while armed to receive the MDC1200 TX-complete ack.
pub(super) const WORK_MODE_MDC_ARM: u16 = 0x3000;
pub(super) const MDC_LEN: usize = 14;
/// `(MDC_LEN * 2 - 1) << 8`
pub(super) const MDC_FRAME_LEN_FIELD: u16 = 0x1B00;
pub(super) const REG_MDC_SYNC_HI: u8 = 0x5A;
pub(super) const REG_MDC_SYNC_MID: u8 = 0x5B;
pub(super) const MDC_SYNC: [u8; 5] = [0xFB, 0x72, 0x40, 0x99, 0xA7];
pub(super) const MDC_TXDATA: [u16; MDC_LEN] = [
    0xB604, 0x37D9, 0x8388, 0xE28E, 0x66EC, 0xAEE4, 0xC3DB, 0x158F, 0x19A7,
    0x499F, 0x82D4, 0xFAE5, 0x1A96, 0xC9C0,
];
pub(super) const REG_AF_TX_3K: u8 = 0x74;
pub(super) const REG_AF_TX_300_D1: u8 = 0x44;
pub(super) const REG_AF_TX_300_D2: u8 = 0x45;
pub(super) const REG_AF_RX_3K: u8 = 0x75;
pub(super) const REG_AF_RX_300_D1: u8 = 0x54;
pub(super) const REG_AF_RX_300_D2: u8 = 0x55;
/// REG 0x47: audio-out routing. Base value 0x6040 ORed with one of the
/// state bitfields below -- confirmed against the *stock* K6/5RH firmware's
/// own `Rfic_SetAfout()` (`src/Driver/DevFD6818.c`), same base, same state
/// table. `REG_VOLUME` (0x48) is switched alongside it.
pub(super) const REG_AF_OUT: u8 = 0x47;
pub(super) const AF_OUT_BASE: u16 = 0x6040;
pub(super) const AF_STATE_MUTE: u16 = 0x0000;
pub(super) const AF_STATE_RX_AUDIO: u16 = 0x0100;
pub(super) const AF_STATE_RX_ALARM_TONE: u16 = 0x0200;
pub(super) const AF_STATE_BEEP: u16 = 0x0300;
pub(super) const AF_STATE_CTC_DCS_TEST: u16 = 0x0600;
pub(super) const AF_STATE_FSK_TEST: u16 = 0x0800;
/// Beep tone volume is independent of the calibrated wideband/narrowband
/// levels: fixed digital gain 10, analog gain 2.
pub(super) const AF_OUT_BEEP_VOLUME: u16 = 0xB800 | (10 << 4) | 2;
/// Extra REG 0x47 bit `set_af_out()` ORs in for RX audio while demodulating
/// AM, based on this board's own disassembly of the stock firmware's
/// `Rfic_SetAfout()`, and matching K6's working `fd6818.rs` (BK4819) driver.
pub(super) const AM_AF_OUT_BIT: u16 = 0x0600;
/// REG_VOLUME is fixed to this value in AM mode instead of the calibrated
/// wideband/narrowband level.
pub(super) const AM_VOLUME_FIXED: u16 = 0xB3AA;
/// Extra REG 0x47 bit `set_af_out()` ORs in for RX audio while demodulating
/// `Modulation::Usb`/`Cw`. See `AM_AF_OUT_BIT`'s doc comment.
pub(super) const USB_AF_OUT_BIT: u16 = 0x0400;
pub(super) const REG_IF_SEL: u8 = 0x3D;
pub(super) const IF_SEL_8K46: u16 = 0x2AAB;
pub(super) const IF_SEL_ZERO: u16 = 0x0000;
pub(super) const REG_AFC_DISABLE: u8 = 0x73;
pub(super) const AFC_DISABLE_BIT: u16 = 0x0010;
/// REG 0x71: single-tone oscillator frequency (shared by the UI key-beep,
/// the 1750Hz repeater tone, and the roger beep).
/// REG 0x70: its gain/enable.
pub(super) const REG_TONE_FREQ: u8 = 0x71;
pub(super) const REG_TONE_GAIN: u8 = 0x70;
pub(super) const TONE_GAIN_MASK: u16 = 0x70FF;
/// Fixed tone gain (60) plus the enable bit; only bits outside the mask
/// above are forced, the rest of whatever REG 0x70 already held survives.
pub(super) const TONE_GAIN_ON_BITS: u16 = 0x8000 | (60 << 8);
/// REG_STATE values for the two tone-oscillator run modes:
/// `false`: sidetone only, transmitter left alone, what the UI key-beep uses
/// `true`: also keys the transmitter so the tone actually goes out over RF,
/// what the repeater-access tone and roger beep use
pub(super) const STATE_TONE: u16 = 0x0302;
pub(super) const STATE_TX_TONE: u16 = 0xC3FA;
/// Voice-inversion scramble groups.
/// FIXME: the 4th value
pub(super) const SCRAMBLE_TABLE: [u16; 3] = [0x8517, 0x770E, 0x7A90];
/// `REG_DEVIATION` value while a scramble group is active (vs
/// `DEVIATION_VALUE` normally). Not sourced from a confirmed BK4829
/// reference (the driver this was cross-checked against has no scramble
/// feature) -- carried over from BK4819 unverified.
pub(super) const DEVIATION_SCRAMBLE_VALUE: u16 = 0x0450;
/// 26 MHz xtal calibration table
/// The index is derived from the XTAL_ADJUST byte in spi flash
/// Entry 8 corresponds to the nominal frequency (no correction)
pub(super) const XTAL_ADJUST_TABLE: [u32; 17] = [
    40, 35, 30, 25, 20, 15, 10, 5, 0, 5, 10, 15, 20, 25, 30, 35, 40,
];
pub(super) const XTAL_ADJUST_ZERO_POINT: u8 = 8;
/// REG_37 power words from the stock 5RH NRF v0.14 (0x08008AFC / 0x08009AEA).
pub(super) const POWER_UP_VALUE: u16 = 0x1D0F;
pub(super) const POWER_RX_VALUE: u16 = 0x1F0F;
/// REG_POWER (0x37) value for RX duty-cycle power-save: same base as
/// `POWER_UP_VALUE` but with the low nibble (xtal-osc enable + bandgap-ref
/// enable) cleared
pub(super) const POWER_SLEEP_VALUE: u16 = POWER_UP_VALUE & 0xFFF0;
pub(super) const DEVIATION_VALUE: u16 = 0x3516;
pub(super) const MIC_SENS_VALUE: u16 = 0xE920;
pub(super) const DAC_GAIN: u16 = 15;
