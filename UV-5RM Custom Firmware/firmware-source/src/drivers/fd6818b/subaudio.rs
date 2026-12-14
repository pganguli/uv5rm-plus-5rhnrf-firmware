//! CTCSS / DCS encode, decode and tone scanning.

use super::*;

#[allow(dead_code)]
impl<'a> Fd6818<'a> {
    /// `REG_SUBAUDIO_FREQ`'s frequency-word encoding for an analog CTCSS
    /// tone or the DCS/CDCSS bitstream's fixed baud clock: `tenths_hz *
    /// 206489 / 100000`.
    pub(super) fn subaudio_reg_word(tenths_hz: u16) -> u16 {
        ((tenths_hz as u32 * 206_489) / 100_000) as u16
    }

    /// Standard DCS/CDCSS Golay(23,12) forward-error-correction encode.
    /// `code` is the plain-binary DCS tone value (bits 0-8ish, e.g. from
    /// `DCS_TABLE`); bit 11 is the format's fixed "always high" framing bit.
    /// Returns the 23-bit codeword the chip expects on `REG_DCS_DATA`.
    pub(super) fn dcs_encode(code: u16) -> u32 {
        let source = code | 0x0800;
        let mut remainder: u16 = 0;
        let mut bit: u16 = 1;
        for _ in 0..12 {
            let source_bit = source & bit != 0;
            let remainder_bit = remainder & 0x0002 != 0;
            let feedback = if source_bit == remainder_bit {
                0
            } else {
                DCS_GOLAY_POLY
            };
            bit <<= 1;
            remainder >>= 1;
            remainder ^= feedback;
        }
        (source as u32) | ((remainder as u32) << 11)
    }

    pub(super) fn write_dcs_codeword(&mut self, syst: &mut SYST, code: u16) {
        let word = Self::dcs_encode(code);
        self.write_reg(syst, REG_DCS_DATA, (word & 0x0FFF) as u16);
        self.write_reg(
            syst,
            REG_DCS_DATA,
            (((word >> 12) & 0x0FFF) as u16) | 0x8000,
        );
    }

    /// Configures the transmitted sub-audible tone/code.
    ///
    /// `REG_CTCSS` (0x51): bit15 `subau_en`, bit13 `dcs_polarity` (1=
    /// inverted), bit12 `ctc_dcs_sel` (1=CTCSS, 0=DCS), bits[6:0]
    /// `subau_gain`.
    pub fn set_subaudio_tx(&mut self, syst: &mut SYST, sub: SubAudio) {
        match sub {
            SubAudio::None => {
                self.write_reg(syst, REG_CTCSS, 0x0000);
            }
            SubAudio::Ctcss(tenths_hz) => {
                let gain = (self.cts_mod_depth & 0x7F) as u16;
                self.write_reg(syst, REG_CTCSS, 0x9000 | gain);
                // datasheet: ctc_freq = freq_Hz * 2^27/6500000; tenths_hz
                // is freq*10, so this is (tenths_hz/10)*20.6489 rearranged
                // to avoid the intermediate fraction.
                let word = Self::subaudio_reg_word(tenths_hz);
                self.write_reg(syst, REG_SUBAUDIO_FREQ, word & 0x1FFF);

                self.write_reg(syst, REG_SUBAUDIO_FREQ, SUBAUDIO_TAIL_WORD);
                self.write_reg(
                    syst,
                    REG_SUBAUDIO_THRESH,
                    SUBAUDIO_THRESH_VALUE,
                );
            }
            SubAudio::Dcs { code, inverted } => {
                let gain = (self.dcs_mod_depth & 0x7F) as u16;
                let mask = if inverted { 0xA000 } else { 0x8000 };
                self.write_reg(syst, REG_CTCSS, mask | gain);
                self.write_reg(syst, REG_SUBAUDIO_FREQ, DCS_BAUD_WORD);
                self.write_dcs_codeword(syst, code);
            }
        }
    }

    pub fn enable_rx_subaudio(&mut self, syst: &mut SYST, sub: SubAudio) {
        match sub {
            SubAudio::Dcs { code, inverted } => {
                self.rx_match_bit = if inverted {
                    SubaudioMatchBit::DcsInverted
                } else {
                    SubaudioMatchBit::DcsNormal
                };
                let gain = (self.dcs_mod_depth & 0x7F) as u16;
                let mask = if inverted { 0xA000 } else { 0x8000 };
                self.write_reg(syst, REG_CTCSS, mask | gain);
                self.write_reg(syst, REG_SUBAUDIO_FREQ, DCS_BAUD_WORD);
                self.write_dcs_codeword(syst, code);
            }
            _ => {
                self.rx_match_bit = SubaudioMatchBit::Ctcss;
                let primary_tenths_hz = match sub {
                    SubAudio::Ctcss(tenths_hz) => tenths_hz,
                    _ => 551, // 55.1Hz â€” same as the fixed tail tone
                };
                let gain = (self.cts_mod_depth & 0x7F) as u16;
                self.write_reg(syst, REG_CTCSS, 0x9000 | gain);
                let primary_word = Self::subaudio_reg_word(primary_tenths_hz);
                self.write_reg(syst, REG_SUBAUDIO_FREQ, primary_word & 0x1FFF);
                self.write_reg(syst, REG_SUBAUDIO_FREQ, SUBAUDIO_TAIL_WORD);
                self.write_reg(
                    syst,
                    REG_SUBAUDIO_THRESH,
                    SUBAUDIO_THRESH_VALUE,
                );
            }
        }
    }

    pub fn tail_detected(&mut self, syst: &mut SYST) -> bool {
        self.read_reg(syst, REG_STATUS) & STATUS_TAIL_DETECTED != 0
    }

    pub fn subaudio_matched(&mut self, syst: &mut SYST) -> bool {
        let status = self.read_reg(syst, REG_STATUS);
        let bit = match self.rx_match_bit {
            SubaudioMatchBit::Ctcss => STATUS_SUBAUDIO_MATCH,
            SubaudioMatchBit::DcsNormal => STATUS_DCS_MATCH_NORMAL,
            SubaudioMatchBit::DcsInverted => STATUS_DCS_MATCH_INVERTED,
        };
        status & bit != 0
    }

    /// Toggles the wide subaudio-filter bandwidth used while auto-detecting
    /// an unknown CTCSS/DCS tone, as opposed to decoding a specific
    /// configured one. Shares REG_CTCSS (0x51) with `set_subaudio_tx`/
    /// `enable_rx_subaudio` -- callers must re-apply the normal subaudio
    /// config after turning this back off.
    pub fn set_subaudio_scan_filter(&mut self, syst: &mut SYST, enabled: bool) {
        self.write_reg(syst, REG_CTCSS, if enabled { 0x0300 } else { 0x0000 });
    }

    /// Reads the hardware's auto-decoded CTCSS/DCS tone, if any is
    /// currently locked. Requires `set_subaudio_scan_filter(true)` to have
    /// been applied first.
    pub fn detect_subaudio_raw(&mut self, syst: &mut SYST) -> RawTone {
        let dcs_hi = self.read_reg(syst, REG_DCS_HI);
        if dcs_hi & 0x8000 == 0 {
            let dcs_lo = self.read_reg(syst, REG_DCS_LO);
            let raw =
                (((dcs_hi & 0x0FFF) as u32) << 12) | (dcs_lo & 0x0FFF) as u32;
            let bytes = [
                (raw & 0xFF) as u8,
                ((raw >> 4) & 0xFF) as u8,
                ((raw >> 8) & 0xFF) as u8,
                ((raw >> 12) & 0xFF) as u8,
                ((raw >> 16) & 0xFF) as u8,
            ];
            let stuck_ff = bytes.iter().filter(|&&b| b == 0xFF).count() >= 4;
            let stuck_00 = bytes.iter().filter(|&&b| b == 0x00).count() >= 4;
            return if stuck_ff || stuck_00 {
                RawTone::None
            } else {
                RawTone::Dcs(raw)
            };
        }

        let cts = self.read_reg(syst, REG_CTS_RAW);
        if cts & 0x8000 == 0 {
            return RawTone::Ctcss(cts & 0x1FFF);
        }

        RawTone::None
    }

    /// Reverses `subaudio_reg_word`: raw register word -> tenths of Hz.
    pub fn ctcss_raw_to_tenths_hz(raw: u16) -> u16 {
        ((raw as u32 * 100_000) / 206_489) as u16
    }

    /// Matches a detected CTCSS tone (tenths of Hz) against a standard
    /// table, +/-0.9Hz tolerance.
    pub fn find_standard_ctcss(tenths_hz: u16, table: &[u16]) -> Option<u16> {
        table.iter().copied().find(|&t| tenths_hz.abs_diff(t) < 10)
    }

    /// Matches a detected 23-bit DCS/CDCSS codeword against a standard
    /// table by re-encoding each candidate and comparing at all 23
    /// bit-rotations (the receiver can lock onto any phase of the
    /// repeating bitstream). Only checks normal polarity -- never reports
    /// an inverted-polarity match. Returns the plain DCS code.
    pub fn find_standard_dcs(raw23: u32, table: &[u16]) -> Option<u16> {
        let raw23 = raw23 & 0x007F_FFFF;
        for &code in table {
            let mut word = Self::dcs_encode(code) & 0x007F_FFFF;
            for _ in 0..23 {
                word = ((word << 1) | (word >> 22)) & 0x007F_FFFF;
                if word == raw23 {
                    return Some(code);
                }
            }
        }
        None
    }
}
