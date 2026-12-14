//! Chip power states and the init sequence (stock 5RH NRF v0.14 0x08008AE8).

use super::*;

#[allow(dead_code)]
impl<'a> Fd6818<'a> {
    pub fn wake(&mut self, syst: &mut SYST) {
        self.write_reg(syst, REG_POWER, POWER_UP_VALUE);
    }

    pub fn sleep(&mut self, syst: &mut SYST) {
        self.write_reg(syst, REG_STATE, 0x0000);
        self.write_reg(syst, REG_POWER, POWER_SLEEP_VALUE);
    }

    /// Sets REG_POWER (0x37) to the RX-specific value.
    pub fn power_rx(&mut self, syst: &mut SYST) {
        self.write_reg(syst, REG_POWER, POWER_RX_VALUE);
    }

    pub(super) fn state_on_prefix(&self) -> u16 {
        if self.current_wide {
            Self::STATE_PREFIX_WIDE
        } else {
            Self::STATE_PREFIX_NARROW
        }
    }

    pub fn rx_on(&mut self, syst: &mut SYST) {
        let prefix = self.state_on_prefix();
        self.write_reg(syst, REG_STATE, prefix);
        self.write_reg(syst, REG_STATE, STATE_RX_ON);
        // Stock NRF firmware never writes REG 0x2B (all RX/TX AF filters and
        // de-emphasis stay at their reset-default "on" state).
        self.select_band(syst);
    }

    pub fn tx_on(&mut self, syst: &mut SYST) {
        let prefix = self.state_on_prefix();
        self.write_reg(syst, REG_STATE, prefix);
        self.write_reg(syst, REG_STATE, STATE_TX_ON);
    }

    pub fn idle(&mut self, syst: &mut SYST) {
        self.write_reg(syst, REG_STATE, Self::STATE_PREFIX_NARROW);
    }

    pub fn init(&mut self, syst: &mut SYST) {
        // soft reset
        self.write_reg(syst, REG_SOFT_RESET, 0x8000);
        self.write_reg(syst, REG_SOFT_RESET, 0x0000);

        // power up
        self.write_reg(syst, REG_POWER, POWER_UP_VALUE);

        // PA held off at boot
        self.write_reg(syst, REG_PA, PA_OFF_VALUE);

        // RX AGC
        // FD6818 register values from the stock 5RH NRF v0.14 init at 0x08008AE8.
        self.write_reg(syst, REG_RXAGC_1, 0x03BE);
        self.write_reg(syst, REG_RXAGC_2, 0x037B);
        self.write_reg(syst, REG_RXAGC_3, 0x027B);
        self.write_reg(syst, REG_RXAGC_4, 0x007A);
        self.write_reg(syst, REG_RXAGC_5, RXAGC_5_FM);
        self.write_reg(syst, REG_RXAGC_6, RXAGC_6_FM);
        self.write_reg(syst, REG_RSSI_TABLE_LO, 0x8420);

        // PA bias output: low nibble 0x1 ~= 1.4V
        self.write_reg(syst, REG_PA_BIAS, 0x1041);

        self.write_reg(syst, REG_2A, 0x4F18);

        // DTMF Goertzel coefficient table (decoder itself not implemented yet)
        for &value in DTMF_COEF_TABLE.iter() {
            self.write_reg(syst, REG_DTMF_COEF, value);
        }

        self.write_reg(syst, 0x21, 0x06D8);
        self.write_reg(syst, REG_FSK_BAUD, FSK_BAUD_1200);
        self.write_reg(syst, REG_FSK_5C, FSK_5C_VALUE);
        self.write_reg(syst, REG_FSK_5D, FSK_5D_VALUE);

        let deviation = (self.read_reg(syst, REG_DEVIATION) & 0xF000) | 0x04D2;
        self.write_reg(syst, REG_DEVIATION, deviation);

        let scramble = self.read_reg(syst, REG_SCRAMBLE) & !0x0002;
        self.write_reg(syst, REG_SCRAMBLE, scramble);

        self.write_reg(syst, REG_MIC_SENS, 0xE952);
        self.write_reg(syst, REG_VOLUME, 0xB3BF);
        self.write_reg(syst, REG_PLL_VCO_BIAS, 0x5454);
        self.write_reg(syst, REG_FIXED_3E, 0xA037);
        self.write_reg(syst, REG_ANTI_SPUR, 0x88EF);
        self.write_reg(syst, REG_OOB_NOISE, 0x3732);
        self.write_reg(syst, REG_DISTORTION, 0x13A0);

        self.write_reg(syst, REG_SUBAUDIO_FREQ, 0x61CE);

        // GPIO initial state
        self.write_reg(syst, REG_GPIO, 0x9000);
        self.write_reg(syst, REG_WORK_MODE, 0x0000);
    }
}
