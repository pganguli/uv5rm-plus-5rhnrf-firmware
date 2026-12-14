//! AF output routing, volume, demodulation mode, AF filters and scrambler.

use super::*;

#[allow(dead_code)]
impl<'a> Fd6818<'a> {
    /// Selects a voice-inversion scramble group. `group == 0` turns
    /// scrambling off; `1..=3` selects a group
    pub fn set_scramble(&mut self, syst: &mut SYST, group: u8) {
        let scramble_reg = self.read_reg(syst, REG_SCRAMBLE);
        if group == 0 {
            self.write_reg(syst, REG_SCRAMBLE, scramble_reg & !0x0002);
            self.write_reg(syst, REG_DEVIATION, DEVIATION_VALUE);
        } else {
            let idx = (group.min(3) - 1) as usize;
            self.write_reg(syst, REG_SCRAMBLE, scramble_reg | 0x0002);
            self.write_reg(syst, REG_TONE_FREQ, SCRAMBLE_TABLE[idx]);
            let dev = self.read_reg(syst, REG_DEVIATION) & 0xF000;
            self.write_reg(syst, REG_DEVIATION, dev | DEVIATION_SCRAMBLE_VALUE);
        }
    }

    pub fn set_dac_gain(&mut self, gain: u8) {
        self.dac_gain = gain;
    }

    pub fn set_af_out(
        &mut self,
        syst: &mut SYST,
        state: AfOutState,
        wide: bool,
        modulation: Modulation,
    ) {
        let state_bits = match state {
            AfOutState::Mute => AF_STATE_MUTE,
            AfOutState::RxAudio => AF_STATE_RX_AUDIO,
            AfOutState::RxAlarmTone => AF_STATE_RX_ALARM_TONE,
            AfOutState::Beep => AF_STATE_BEEP,
            AfOutState::CtcDcsTest => AF_STATE_CTC_DCS_TEST,
            AfOutState::FskTest => AF_STATE_FSK_TEST,
        };

        let mut af_out = AF_OUT_BASE | state_bits;
        if state == AfOutState::RxAudio {
            match modulation {
                Modulation::Am => af_out |= AM_AF_OUT_BIT,
                Modulation::Usb => af_out |= USB_AF_OUT_BIT,
                Modulation::Fm => {}
            }
        }
        self.write_reg(syst, REG_AF_OUT, af_out);

        let vol_reg = if state == AfOutState::Beep {
            AF_OUT_BEEP_VOLUME
        } else if modulation == Modulation::Am {
            AM_VOLUME_FIXED
        } else {
            let vol = (if wide {
                self.vol_wideband
            } else {
                self.vol_narrowband
            } & 0x3F) as u16;
            0x8000 | (vol << 4) | self.dac_gain as u16
        };
        self.write_reg(syst, REG_VOLUME, vol_reg);
    }

    pub fn apply_modulation(
        &mut self,
        syst: &mut SYST,
        modulation: Modulation,
    ) {
        let if_sel = if modulation == Modulation::Usb {
            IF_SEL_ZERO
        } else {
            IF_SEL_8K46
        };
        self.write_reg(syst, REG_IF_SEL, if_sel);

        let afc_disable = self.read_reg(syst, REG_AFC_DISABLE);
        let afc_disable =
            if modulation != Modulation::Fm {
                afc_disable | AFC_DISABLE_BIT
            } else {
                afc_disable & !AFC_DISABLE_BIT
            };
        self.write_reg(syst, REG_AFC_DISABLE, afc_disable);

        let (agc5, agc6) = if modulation == Modulation::Am {
            (RXAGC_5_AM, RXAGC_6_AM)
        } else {
            (RXAGC_5_FM, RXAGC_6_FM)
        };
        self.write_reg(syst, REG_RXAGC_5, agc5);
        self.write_reg(syst, REG_RXAGC_6, agc6);
    }

    /// (d1, d2) register payload for one AF response trim step.
    /// `db` is a per-radio calibration byte: 0 = default, 1..4 = +1..+4dB,
    /// 5..7 = -1..-3dB. `d2` is unused (0) for the 3kHz corner, which is a
    /// single-register trim.
    pub(super) fn af_response_coeffs(f3k: bool, db: u8) -> (u16, u16) {
        if f3k {
            let d1 = match db {
                1 => 0xE61C,
                2 => 0xDF22,
                3 => 0xD42D,
                4 => 0xCC35,
                5 => 0xFA02,
                6 => 0xFCFA,
                7 => 0xFEF0,
                _ => 0xF50B,
            };
            (d1, 0)
        } else {
            match db {
                1 => (0x8F90, 0x31F3),
                2 => (0x8F46, 0x31E7),
                3 => (0x8ED8, 0x3232),
                4 => (0x8D8F, 0x3359),
                5 => (0x91C1, 0x3040),
                6 => (0x920B, 0x3010),
                7 => (0x935A, 0x2EFF),
                _ => (0x9009, 0x31A9),
            }
        }
    }

    /// `tx`=true for the transmit path, false for receive;
    /// `f3k`=true for the 3kHz corner, false for the 300Hz corner.
    pub fn set_af_response(
        &mut self,
        syst: &mut SYST,
        tx: bool,
        f3k: bool,
        db: u8,
    ) {
        let (d1, d2) = Self::af_response_coeffs(f3k, db);
        match (tx, f3k) {
            (true, true) => self.write_reg(syst, REG_AF_TX_3K, d1),
            (true, false) => {
                self.write_reg(syst, REG_AF_TX_300_D1, d1);
                self.write_reg(syst, REG_AF_TX_300_D2, d2);
            }
            (false, true) => self.write_reg(syst, REG_AF_RX_3K, d1),
            (false, false) => {
                self.write_reg(syst, REG_AF_RX_300_D1, d1);
                self.write_reg(syst, REG_AF_RX_300_D2, d2);
            }
        }
    }

    pub fn apply_af_calibration(
        &mut self,
        syst: &mut SYST,
        af_rx_300hz: u8,
        af_rx_3khz: u8,
        af_tx_300hz: u8,
        af_tx_3khz: u8,
    ) {
        // Stock NRF firmware never writes the RX AF response registers
        // (0x75/0x54/0x55): leave them at the chip's reset defaults.
        let _ = (af_rx_300hz, af_rx_3khz);
        // TX AF response: fixed values from the stock 5RH NRF v0.14 init
        // (0x08008C38..0x08008C52), which never calibrates these.
        let _ = (af_tx_300hz, af_tx_3khz);
        self.write_reg(syst, REG_AF_TX_3K, 0xFA02);
        self.write_reg(syst, REG_AF_TX_300_D1, 0x8F88);
        self.write_reg(syst, REG_AF_TX_300_D2, 0x3201);
    }
}
