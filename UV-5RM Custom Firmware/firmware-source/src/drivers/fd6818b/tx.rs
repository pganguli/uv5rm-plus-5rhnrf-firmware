//! PA control, TX tones / AFSK, mic gain and the squelch-tail tone.

use super::*;

#[allow(dead_code)]
impl<'a> Fd6818<'a> {
    /// Enables the PA stage at the calibrated APC target with the driver gain
    /// from the stock 5RH NRF v0.14 routine at 0x08009DDC (table 0x0800E0E0):
    /// 0xFF at High/Mid, 0xD7 at Low (0xC3 inside 155-175 MHz).
    pub fn pa_enable(&mut self, syst: &mut SYST, tx_hz: u32, power: Power) {
        let gain = if cfg!(feature = "ar5rm-nrf-bench-full-power") && power != Power::Low {
            0xFF
        } else if (155_000_000..175_000_000).contains(&tx_hz) {
            0xC3
        } else {
            0xD7
        };
        self.write_reg(syst, REG_PA, (u16::from(self.pa_target) << 8) | gain);
    }

    pub fn pa_off(&mut self, syst: &mut SYST) {
        self.write_reg(syst, REG_PA, PA_OFF_VALUE);
    }

    /// called on every PTT release / RF shutdown.
    pub fn rf_off(&mut self, syst: &mut SYST) {
        // Modulation only changes the AfOutState::RxAudio path; irrelevant here.
        self.set_af_out(syst, AfOutState::Mute, true, Modulation::Fm);
        self.pa_off(syst);
        self.set_tx_band_off(syst);
    }

    /// Starts the single-tone oscillator at `hz_div_10` (frequency in units
    /// of 10Hz, e.g. `175` = 1750Hz) and routes it to the audio-out path.
    /// `key_tx = false` generates the tone purely on the local sidetone path,
    /// transmitter left alone (the UI key-beep); `key_tx = true` also keys the
    /// transmitter so the tone actually goes out over RF (the repeater-access
    /// tone and roger beep).
    pub fn tx_single_tone_on(
        &mut self,
        syst: &mut SYST,
        hz_div_10: u16,
        key_tx: bool,
    ) {
        let gain = self.read_reg(syst, REG_TONE_GAIN);
        self.write_reg(
            syst,
            REG_TONE_GAIN,
            (gain & TONE_GAIN_MASK) | TONE_GAIN_ON_BITS,
        );
        if !self.tone_active {
            self.write_reg(syst, REG_STATE, 0x0000);
        }
        self.write_reg(
            syst,
            REG_STATE,
            if key_tx { STATE_TX_TONE } else { STATE_TONE },
        );
        self.tone_active = true;
        // Beep volume is fixed regardless of modulation; irrelevant here.
        self.set_af_out(syst, AfOutState::Beep, true, Modulation::Fm);

        self.write_reg(
            syst,
            REG_TONE_FREQ,
            Self::tone_reg_word(hz_div_10 as u32 * 10),
        );
    }

    /// Stops the tone and falls back to plain RX or TX
    pub fn tx_single_tone_off(
        &mut self,
        syst: &mut SYST,
        was_transmitting: bool,
    ) {
        self.write_reg(syst, REG_TONE_FREQ, 0);
        self.write_reg(syst, REG_TONE_GAIN, 0x0000);
        self.tone_active = false;
        if was_transmitting {
            self.tx_on(syst);
        } else {
            self.rx_on(syst);
        }
    }

    pub fn tx_single_tone_off_idle(&mut self, syst: &mut SYST) {
        self.write_reg(syst, REG_TONE_FREQ, 0);
        self.write_reg(syst, REG_TONE_GAIN, 0x0000);
        self.tone_active = false;
        self.idle(syst);
    }

    /// Fixed tone gain for Bell 202 AFSK: TONE1 gain = 60, TONE2 gain = 60.
    #[allow(dead_code)]
    pub(super) const AFSK_TONE_GAIN: u16 = (60u16 << 8) | 60;
    /// REG_70 value enabling only TONE1 (1200 Hz mark).
    pub(super) const AFSK_REG70_MARK: u16 = 0x8000 | (60u16 << 8);
    /// REG_70 value enabling only TONE2 (2200 Hz space).
    #[allow(dead_code)]
    pub(super) const AFSK_REG70_SPACE: u16 = 0x0080 | 60;

    #[allow(dead_code)]
    pub fn afsk_config_tones(&mut self, syst: &mut SYST) {
        self.write_reg(syst, REG_TONE_FREQ, Self::tone_reg_word(1200));
        self.write_reg(syst, REG_FSK_BAUD, Self::tone_reg_word(2200));
    }

    #[allow(dead_code)]
    pub fn afsk_set_tone(&mut self, syst: &mut SYST, mark: bool) {
        let val = if mark {
            Self::AFSK_REG70_MARK
        } else {
            Self::AFSK_REG70_SPACE
        };
        self.write_reg(syst, REG_TONE_GAIN, val);
    }

    pub fn afsk_disable_tones(&mut self, syst: &mut SYST) {
        self.write_reg(syst, REG_TONE_GAIN, 0x0000);
        self.write_reg(syst, REG_TONE_FREQ, 0);
        self.write_reg(syst, REG_FSK_BAUD, 0);
    }

    pub fn afsk_set_tone1_freq(&mut self, syst: &mut SYST, freq_word: u16) {
        self.write_reg(syst, REG_TONE_FREQ, freq_word);
    }

    pub fn afsk_enable_tone1(&mut self, syst: &mut SYST) {
        self.write_reg(syst, REG_TONE_GAIN, Self::AFSK_REG70_MARK);
    }

    pub fn enter_tx_tone_state(&mut self, syst: &mut SYST) {
        self.write_reg(syst, REG_STATE, 0x0000);
        self.write_reg(syst, REG_STATE, STATE_TX_TONE);
    }

    /// `REG_TONE_FREQ`/`REG_FSK_BAUD`'s frequency-word encoding when used as
    /// the single-tone oscillator or DTMF's dual-tone generator: `hz *
    /// 1032444 / 100000`, `hz` in whole Hz
    pub(super) fn tone_reg_word(hz: u32) -> u16 {
        (hz * 1_032_444 / 100_000) as u16
    }

    pub fn apply_tx_mic_gain(&mut self, syst: &mut SYST) {
        let gain = (self.mic_mod_depth % 32) as u16;
        self.write_reg(syst, REG_MIC_SENS, (MIC_SENS_VALUE & 0xFFE0) | gain);
    }

    pub fn send_tail(&mut self, syst: &mut SYST, on: bool) {
        if on {
            let gain = (self.cts_mod_depth & 0x7F) as u16;
            self.write_reg(syst, REG_CTCSS, 0x9000 | gain);
            self.write_reg(syst, REG_SUBAUDIO_FREQ, SEND_TAIL_WORD);
        } else {
            self.write_reg(syst, REG_CTCSS, 0x0000);
        }
    }
}
