//! Frequency, bandwidth and the RX/TX band-switch GPIOs (stock front_end 0x08008DC0).

use super::*;

#[allow(dead_code)]
impl<'a> Fd6818<'a> {
    pub(super) fn set_gpio_bit(&mut self, syst: &mut SYST, gpiox: u16, high: bool) {
        let mut val = self.read_reg(syst, REG_GPIO);
        val &= !(gpiox << 8); // clear enable-bar: enable this GPIO's output
        if high {
            val |= gpiox;
        } else {
            val &= !gpiox;
        }
        self.write_reg(syst, REG_GPIO, val);
    }

    pub(super) fn select_band(&mut self, syst: &mut SYST) {
        let uhf = self.band_uhf;
        self.set_gpio_bit(syst, GPIO5, !uhf);
        self.set_gpio_bit(syst, GPIO6, uhf);
    }

    pub fn set_tx_band(&mut self, syst: &mut SYST) {
        let uhf = self.band_uhf;
        self.set_gpio_bit(syst, GPIO3, !uhf);
        self.set_gpio_bit(syst, GPIO4, uhf);
    }

    pub fn set_band_uhf(&mut self, syst: &mut SYST) {
        self.band_uhf = true;
        self.select_band(syst);
    }

    pub fn set_band_vhf(&mut self, syst: &mut SYST) {
        self.band_uhf = false;
        self.select_band(syst);
    }

    pub fn set_band_quiet(&mut self, uhf: bool) {
        self.band_uhf = uhf;
    }

    pub fn set_tx_band_off(&mut self, syst: &mut SYST) {
        self.set_gpio_bit(syst, GPIO3, false);
        self.set_gpio_bit(syst, GPIO4, false);
        self.set_gpio_bit(syst, GPIO5, false);
        self.set_gpio_bit(syst, GPIO6, false);
    }

    /// set freq (Hz, min step 10Hz) with calibration
    /// delta = word * table[idx] / 1e7
    pub fn set_frequency_hz(&mut self, syst: &mut SYST, freq_hz: u32) {
        let mut word = freq_hz / 10;

        let idx = if self.xtal_adjust > 16 {
            XTAL_ADJUST_ZERO_POINT
        } else {
            self.xtal_adjust
        } as usize;
        let adjust = word * XTAL_ADJUST_TABLE[idx] / 10_000_000;
        if idx as u8 > XTAL_ADJUST_ZERO_POINT {
            word += adjust;
        } else {
            word -= adjust;
        }

        self.write_reg(syst, REG_FREQ_LO, word as u16);
        self.write_reg(syst, REG_FREQ_HI, (word >> 16) as u16);
    }

    /// Inverse of the xtal correction `set_frequency_hz` applies when
    /// tuning: converts a *measured* raw frequency-counter word (deci-Hz,
    /// back into the true frequency word, for Search mode's frequency-hunt.
    pub fn correct_measured_freq_word(&self, raw_word: u32) -> u32 {
        let idx = if self.xtal_adjust > 16 {
            XTAL_ADJUST_ZERO_POINT
        } else {
            self.xtal_adjust
        } as usize;
        let adjust = raw_word * XTAL_ADJUST_TABLE[idx] / 10_000_000;
        if idx as u8 > XTAL_ADJUST_ZERO_POINT {
            raw_word - adjust
        } else {
            raw_word + adjust
        }
    }

    pub fn set_wide_bandwidth(&mut self, syst: &mut SYST, wide: bool) {
        let value = if wide {
            BANDWIDTH_WIDE
        } else {
            BANDWIDTH_NARROW
        };
        self.write_reg(syst, REG_BANDWIDTH, value);
        self.current_wide = wide;
    }

    pub(super) const STATE_PREFIX_NARROW: u16 = 0x0000;
    pub(super) const STATE_PREFIX_WIDE: u16 = 0x0200;
}
