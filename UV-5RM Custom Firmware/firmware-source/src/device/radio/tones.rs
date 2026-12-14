//! Beeps, cues, roger/MDC1200 tones, repeater tone, sidetone, DTMF and ANI.

use super::*;

impl<'a> Radio<'a> {
    // DTMF
    pub fn send_dtmf_digits(&mut self, syst: &mut SYST, digits: &[u8]) {
        const LEAD_IN_MS: u32 = 100;
        const TONE_MS: u32 = 80;
        const GAP_MS: u32 = 80;
        self.fd6818.enter_dtmf_mode(syst, true);
        delay::ms(syst, LEAD_IN_MS);
        for &digit in digits {
            self.fd6818.set_dtmf_digit(syst, Some(digit));
            delay::ms(syst, TONE_MS);
            self.fd6818.set_dtmf_digit(syst, None);
            delay::ms(syst, GAP_MS);
        }
        self.fd6818.exit_dtmf_mode(syst);
        self.fd6818.set_scramble(syst, self.scramble_level);
        self.fd6818.enter_dtmf_mode(syst, false);
    }

    pub fn send_ani(&mut self, syst: &mut SYST, target: [u8; 3]) {
        let digits = [
            target[0],
            target[1],
            target[2],
            self.ani.separator,
            self.ani.machine_id[0],
            self.ani.machine_id[1],
            self.ani.machine_id[2],
        ];
        self.send_dtmf_digits(syst, &digits);
    }

    // tones
    pub fn play_beep(&mut self, syst: &mut SYST) {
        if !self.beeps_enabled || self.audio_open {
            return;
        }
        if self.rf_parked {
            self.fd6818.wake(syst);
            self.rf_parked = false;
        }
        self.play_tone_sequence(syst, &BEEP_TONES, false, true);
    }

    /// Local-speaker-only tone sequence; never keys the transmitter.
    pub fn play_cue(&mut self, syst: &mut SYST, tones: &[(u16, u32)]) {
        if !self.beeps_enabled || self.audio_open {
            return;
        }
        if self.rf_parked {
            self.fd6818.wake(syst);
            self.rf_parked = false;
        }
        self.play_tone_sequence(syst, tones, false, true);
    }

    pub(super) fn play_roger_tone(&mut self, syst: &mut SYST) {
        self.play_tone_sequence(syst, &ROGER_TONES, true, false);
    }

    /// Plays a boot-tune melody: `(tone_index, duration)` pairs,
    /// `tone_index` 0 = rest (silence for `duration` periods), 1..=45
    /// indexes `BOOT_TUNE_HZ_DIV_10`. A `(0, 0)` pair ends the tune early,
    /// and so does any `tone_index` outside `0..=45`. Sidetone only (never
    /// keys the transmitter) -- called once at boot, before the radio has
    /// entered RX. See `bfk6-fw/src/device/radio.rs`'s copy of this function
    /// for the full rationale (unchanged here).
    #[inline(never)]
    pub fn play_boot_tune(
        &mut self,
        syst: &mut SYST,
        tune: &[(u8, u8); 48],
        mut should_abort: impl FnMut(&mut SYST) -> bool,
    ) -> bool {
        let mut speaker_connected = false;

        for &(tone_index, duration) in tune {
            if tone_index == 0 && duration == 0 {
                break;
            }
            let hz_div_10 = if tone_index == 0 {
                0 // rest
            } else {
                match BOOT_TUNE_HZ_DIV_10.get((tone_index - 1) as usize) {
                    Some(&hz) => hz,
                    None => break,
                }
            };
            self.fd6818.tx_single_tone_on(syst, hz_div_10, false);
            if !speaker_connected {
                delay::ms(syst, TONE_SETTLE_MS);
                self.set_speaker(true);
                speaker_connected = true;
            }

            for _ in 0..duration {
                delay::ms(syst, BOOT_TUNE_PERIOD_MS);
                if should_abort(syst) {
                    self.set_speaker(false);
                    self.fd6818.tx_single_tone_off(syst, false);
                    return true;
                }
            }
        }
        self.set_speaker(false);
        self.fd6818.tx_single_tone_off(syst, false);

        let state = if self.audio_open {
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
        self.fd6818.set_scramble(syst, self.scramble_level);
        self.set_speaker(self.audio_open);
        false
    }

    pub(super) fn play_mdc1200_tone(&mut self, syst: &mut SYST) {
        self.fd6818.enter_mdc1200_mode(syst);
        self.fd6818.mdc1200_tone_tx(syst);
        self.fd6818.exit_mdc1200_mode(syst);
    }

    pub(super) fn play_tone_sequence(
        &mut self,
        syst: &mut SYST,
        tones: &[(u16, u32)],
        key_tx: bool,
        local_speaker: bool,
    ) {
        let mut speaker_connected = false;
        for &(hz_div_10, duration_ms) in tones {
            self.fd6818.tx_single_tone_on(syst, hz_div_10, key_tx);
            if local_speaker && !speaker_connected {
                delay::ms(syst, TONE_SETTLE_MS);
                self.set_speaker(true);
                speaker_connected = true;
            }
            delay::ms(syst, duration_ms);
        }
        if local_speaker {
            self.set_speaker(false);
        }
        self.fd6818.tx_single_tone_off(syst, key_tx);

        let state = if self.audio_open {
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
        self.fd6818.set_scramble(syst, self.scramble_level);
        if local_speaker {
            self.set_speaker(self.audio_open);
        }
    }

    pub fn rtone_on(&mut self, syst: &mut SYST, hz_div_10: u16) {
        self.fd6818.tx_single_tone_on(syst, hz_div_10, true);
    }

    pub fn rtone_off(&mut self, syst: &mut SYST) {
        self.fd6818.tx_single_tone_off(syst, true);
        self.fd6818.set_scramble(syst, self.scramble_level);
    }

    /// Local-only sidetone
    pub fn sidetone_on(&mut self, syst: &mut SYST, hz_div_10: u16) {
        self.fd6818.tx_single_tone_on(syst, hz_div_10, false);
        self.set_speaker(true);
    }

    pub fn sidetone_off(&mut self, syst: &mut SYST) {
        self.set_speaker(false);
        self.fd6818.tx_single_tone_off(syst, false);
        self.fd6818.set_scramble(syst, self.scramble_level);
    }
}
