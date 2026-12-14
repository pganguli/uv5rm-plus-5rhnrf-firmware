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


}
