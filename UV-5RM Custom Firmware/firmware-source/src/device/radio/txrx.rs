//! RX/TX state transitions, PTT, PA calibration and speaker routing.

use super::*;

impl<'a> Radio<'a> {
    /// Cut all RF power immediately, for power-off.
    pub fn rf_off(&mut self, syst: &mut SYST) {
        self.fd6818.rf_off(syst);
    }

    /// Park the two-way receiver while the FM broadcast chip is active.
    pub fn park_for_fm(&mut self, syst: &mut SYST) {
        self.fd6818.idle(syst);
        self.fd6818.pa_off(syst);
        self.set_speaker(false);
        board::set_tx_led(self.gpioa, false);
        board::set_rx_led(self.gpioa, false);
    }

    pub fn set_speaker(&mut self, on: bool) {
        self.speaker_on = on;
        board::set_speaker_switch(self.gpiob, on);
    }

    /// Load PA calibration for the given TX frequency+power from flash,
    /// pushing it into the FD6818B driver. Returns `true` if a calibration
    /// address was found.
    pub fn apply_pa_calibration(
        &mut self,
        storage: &mut crate::device::storage::Storage<'_>,
        freq_hz: u32,
        power: Power,
    ) -> bool {
        // Match the bands reported by the stock AR-5RM CPS handshake.
        if !matches!(
            freq_hz,
            136_000_000..=174_000_000 | 220_000_000..=260_000_000 | 400_000_000..=520_000_000
        ) {
            return false;
        }
        if let Some(target) = storage.read_pa_calibration(freq_hz, power) {
            if target == 0 || target == 0xFF {
                return false;
            }
            self.fd6818.set_pa_calibration(target);
            true
        } else {
            false
        }
    }

    pub fn set_tx_allowed(&mut self, ranges: FreqRanges) {
        self.tx_allowed = ranges;
    }

    // PTT

    /// Poll the hardware PTT line. Returns `Some(true)` on press,
    /// `Some(false)` on release, `None` when steady.
    pub fn poll_ptt(&mut self) -> Option<bool> {
        self.ptt_debouncer.sample(board::read_ptt(self.gpioa))
    }

    /// Raw PTT state, for power-on latch timing.
    pub fn ptt_asserted(&self) -> bool {
        board::read_ptt(self.gpioa)
    }

    pub fn stop_for_app(&mut self, syst: &mut SYST) {
        self.fd6818.set_af_out(
            syst,
            AfOutState::Mute,
            self.cfg.wide_band,
            self.cfg.modulation,
        );
        self.audio_open = false;
        self.sq_debounce = 0;
        self.rssi_open = false;
        self.rssi_debounce = 0;
        board::set_rx_led(self.gpioa, false);
        self.set_speaker(false);
        self.rf_sleep(syst);
    }

    pub fn app_af_out(&mut self, syst: &mut SYST, on: bool) {
        let state = if on {
            AfOutState::RxAudio
        } else {
            AfOutState::Mute
        };
        self.fd6818.set_af_out(
            syst,
            state,
            self.cfg.wide_band,
            self.cfg.modulation,
        );
        self.audio_open = on;
        self.set_speaker(on);
    }

    // TX / RX state machine
    pub fn enter_rx(&mut self, syst: &mut SYST) {
        self.fd6818.idle(syst);
        self.fd6818.pa_off(syst);
        self.fd6818.set_tx_band_off(syst);
        self.fd6818.power_rx(syst);
        self.rf_parked = false;
        self.fd6818.set_scramble(syst, self.scramble_level);
        let tuned_freq_hz = if self.cfg.modulation == Modulation::Usb {
            self.cfg.freq_hz.saturating_add_signed(self.rit_offset_hz)
        } else {
            self.cfg.freq_hz
        };
        self.fd6818.set_frequency_hz(syst, tuned_freq_hz);
        self.fd6818.set_wide_bandwidth(syst, self.cfg.wide_band);
        self.fd6818
            .set_squelch_level(syst, self.cfg.freq_hz, self.sql_level);
        self.fd6818.enable_rx_subaudio(syst, self.cfg.subaudio_rx);
        self.fd6818.apply_modulation(syst, self.cfg.modulation);
        self.assert_band(syst, self.band());
        self.fd6818.rx_on(syst);

        self.fd6818.set_af_out(
            syst,
            AfOutState::Mute,
            self.cfg.wide_band,
            self.cfg.modulation,
        );
        self.audio_open = false;
        self.sq_debounce = 0;
        self.rssi_open = false;
        self.rssi_debounce = 0;
        board::set_rx_led(self.gpioa, false);
        board::set_tx_led(self.gpioa, false);
        self.set_speaker(false);
        self.fd6818.enter_dtmf_mode(syst, false);
        self.tx_state = false;
    }

    /// Lightweight frequency retune while staying in RX mode. Does not reset
    /// squelch, subaudio, or audio path, only programs the PLL, reasserts
    /// the front-end band, and re-enters RX.
    pub fn retune_rx(&mut self, syst: &mut SYST, freq_hz: u32, wide: bool) {
        self.cfg.freq_hz = freq_hz;
        self.cfg.wide_band = wide;
        self.assert_band(syst, Self::band_of(freq_hz));
        self.fd6818.set_frequency_hz(syst, freq_hz);
        self.fd6818.set_wide_bandwidth(syst, wide);
        self.fd6818.rx_on(syst);
    }

    #[must_use]
    pub fn enter_tx(&mut self, syst: &mut SYST) -> bool {
        if !self.tx_allowed.allows(self.cfg.tx_freq_hz)
            || self.cfg.modulation != Modulation::Fm
        {
            return false;
        }
        self.set_speaker(false);
        board::set_rx_led(self.gpioa, false);
        board::set_tx_led(self.gpioa, true);
        self.fd6818.rf_off(syst);
        self.fd6818.idle(syst);
        self.fd6818.wake(syst);
        self.rf_parked = false;
        self.fd6818.set_frequency_hz(syst, self.cfg.tx_freq_hz);
        self.fd6818.set_wide_bandwidth(syst, self.cfg.wide_band);
        self.fd6818.set_subaudio_tx(syst, self.cfg.subaudio_tx);
        self.fd6818.set_scramble(syst, self.scramble_level);
        self.fd6818.apply_tx_mic_gain(syst);
        self.fd6818.tx_on(syst);
        self.fd6818.pa_enable(syst, self.cfg.tx_freq_hz, self.cfg.power);

        self.fd6818
            .set_band_quiet(Self::band_of(self.cfg.tx_freq_hz) == Band::Uhf);
        self.fd6818.set_tx_band(syst);
        self.tx_state = true;
        true
    }

    pub fn end_tx(&mut self, syst: &mut SYST) {
        match self.roger_tone {
            RogerTone::Off => {}
            RogerTone::Roger => self.play_roger_tone(syst),
            RogerTone::Mdc1200 => self.play_mdc1200_tone(syst),
        }
        if self.tail_elimination {
            self.fd6818.send_tail(syst, true);
            delay::ms(syst, SEND_TAIL_HOLD_MS);
            self.fd6818.send_tail(syst, false);
        }
        if self.rptrl > 0 {
            delay::ms(syst, self.rptrl as u32 * 100);
        }
        self.enter_rx(syst);
    }

    pub fn rf_sleep(&mut self, syst: &mut SYST) {
        self.fd6818.sleep(syst);
        self.rf_parked = true;
    }
}
