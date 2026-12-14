//! Squelch, RSSI, AGC / RF gain and the frequency-scan engine.

use super::*;

#[allow(dead_code)]
impl<'a> Fd6818<'a> {
    /// Enables/disables the hardware wideband frequency-scan circuit used
    /// by Search mode's frequency-hunt.
    pub fn freq_scan_enable(&mut self, syst: &mut SYST) {
        self.write_reg(syst, REG_FREQ_SCAN_CTRL, FREQ_SCAN_BASE | 0x0001);
    }

    pub fn freq_scan_disable(&mut self, syst: &mut SYST) {
        self.write_reg(syst, REG_FREQ_SCAN_CTRL, FREQ_SCAN_BASE);
    }

    /// Raw frequency-counter reading while the hardware frequency-scan
    /// circuit is hunting; `None` while it hasn't locked onto a candidate
    /// yet.
    pub fn check_freq_scan(&mut self, syst: &mut SYST) -> Option<u32> {
        let hi = self.read_reg(syst, REG_FREQ_SCAN_HI);
        if hi & 0x8000 != 0 {
            return None;
        }
        let lo = self.read_reg(syst, REG_FREQ_SCAN_LO);
        Some((((hi & 0x07FF) as u32) << 16) | lo as u32)
    }

    pub fn set_squelch_level(
        &mut self,
        syst: &mut SYST,
        freq_hz: u32,
        level: u8,
    ) {
        let cal = &self.squelch_cal;
        let level = (level as usize).min(cal.th_in.len() - 1);
        let (th_in, th_out) = match Self::squelch_band_offset(freq_hz) {
            Some((table, idx)) => {
                let offset = match table {
                    SqlBand::U400 => cal.off_u400[idx],
                    SqlBand::U350 => cal.off_u350[idx],
                    SqlBand::V136 => cal.off_v136[idx],
                    SqlBand::V200 => cal.off_v200[idx],
                };
                if cal.th_in[level] > offset {
                    (
                        cal.th_in[level] - offset,
                        cal.th_out[level].saturating_sub(offset),
                    )
                } else {
                    (cal.th_in[level], cal.th_out[level])
                }
            }
            None => {
                let th = cal.th_in[9].saturating_sub(cal.off_v136[0]);
                (th, th.saturating_sub(3))
            }
        };
        self.write_reg(
            syst,
            REG_SQUELCH,
            ((th_in as u16) << 8) | th_out as u16,
        );
    }

    pub(super) fn squelch_band_offset(freq_hz: u32) -> Option<(SqlBand, usize)> {
        let mhz = freq_hz / 1_000_000;
        if freq_hz >= 400_000_000 {
            Some((SqlBand::U400, (((mhz - 400) / 10) as usize).min(15)))
        } else if freq_hz >= 350_000_000 {
            Some((SqlBand::U350, (((mhz - 350) / 5) as usize).min(15)))
        } else if (130_000_000..180_000_000).contains(&freq_hz) {
            Some((SqlBand::V136, (((mhz - 130) / 5) as usize).min(9)))
        } else if freq_hz >= 200_000_000 {
            Some((SqlBand::V200, (((mhz - 200) / 5) as usize).min(15)))
        } else {
            None
        }
    }

    /// REG 0x0C bit1 (`sq_out`, read-only): true while squelch is open.
    pub fn squelch_open(&mut self, syst: &mut SYST) -> bool {
        self.read_reg(syst, REG_STATUS) & STATUS_SQ_OPEN != 0
    }

    /// AM carrier detection uses the measured noise floor because the
    /// hardware gate also demands FM-oriented RSSI and glitch thresholds.
    pub fn am_squelch_open(
        &mut self,
        syst: &mut SYST,
        level: u8,
        was_open: bool,
    ) -> bool {
        const REG_RX_NOISE: u8 = 0x65;
        // The NRF's stock 0x4F sets the open and close noise limits to 50 and 55.
        let threshold = if was_open { 55 } else { 50 };
        let threshold = threshold - 3 * level.saturating_sub(1).min(8);
        self.read_reg(syst, REG_RX_NOISE) as u8 <= threshold
    }

    /// Read all four RF gain values. Returns `(lnas, lna, pga, if_gain)`.
    /// LNAs (0-3), LNA (0-7), PGA (0-7) from REG_RXAGC_1; IF from REG_IF_SEL.
    pub fn read_rf_gains(&mut self, syst: &mut SYST) -> (u8, u8, u8, u16) {
        let reg13 = self.read_reg(syst, REG_RXAGC_1);
        let lnas = ((reg13 >> 8) & 0b11) as u8;
        let lna = ((reg13 >> 5) & 0b111) as u8;
        let pga = (reg13 & 0b111) as u8;
        let if_gain = self.read_reg(syst, REG_IF_SEL);
        (lnas, lna, pga, if_gain)
    }

    /// Adjust a single RF gain stage.
    /// `menu`: 1=LNAs (REG_RXAGC_1[9:8]), 2=LNA (REG_RXAGC_1[7:5]),
    /// 3=PGA (REG_RXAGC_1[2:0]), 4=IF (REG_IF_SEL, step IF_SEL_STEP).
    pub fn adjust_rf_gain(&mut self, syst: &mut SYST, menu: u8, up: bool) {
        const IF_SEL_STEP: u16 = 0x2AAA;

        if (1..=3).contains(&menu) {
            let (offset, mask): (u8, u16) = match menu {
                1 => (8, 0b11),
                2 => (5, 0b111),
                _ => (0, 0b111),
            };
            let reg = self.read_reg(syst, REG_RXAGC_1);
            let val = (reg >> offset) & mask;
            let new_val = if up {
                val.saturating_add(1).min(mask)
            } else {
                val.saturating_sub(1)
            };
            let cleared = reg & !(mask << offset);
            self.write_reg(syst, REG_RXAGC_1, cleared | (new_val << offset));
        } else if menu == 4 {
            let reg = self.read_reg(syst, REG_IF_SEL);
            let new_val = if up {
                reg.saturating_add(IF_SEL_STEP)
            } else {
                reg.saturating_sub(IF_SEL_STEP)
            };
            self.write_reg(syst, REG_IF_SEL, new_val);
        }
    }

    /// REG 0x67[8:1]ï¼šRSSI
    pub fn get_rssi(&mut self, syst: &mut SYST) -> u16 {
        (self.read_reg(syst, REG_RSSI) & 0x01FF) >> 1
    }

    pub fn set_agc_fix(&mut self, syst: &mut SYST, rank: Option<u8>) {
        let cur = self.read_reg(syst, REG_AGC_MODE);
        let base = cur & 0x0FFF;
        let value = match rank {
            Some(r) => {
                0x8000 | (AGC_INDEX_BY_RANK[(r as usize).min(7)] << 12) | base
            }
            None => (0b011 << 12) | base,
        };
        self.write_reg(syst, REG_AGC_MODE, value);
    }

    pub fn wait_rssi_settled(&mut self, syst: &mut SYST) {
        let us = if self.current_wide {
            RSSI_SETTLE_US_WIDE
        } else {
            RSSI_SETTLE_US_NARROW
        };
        delay::us(syst, us);
    }
}
