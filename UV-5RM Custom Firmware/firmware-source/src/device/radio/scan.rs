//! Search / frequency-scan / tone-scan helpers.

use super::*;

impl<'a> Radio<'a> {
    pub fn tune_search_candidate(
        &mut self,
        syst: &mut SYST,
        freq_hz: u32,
        uhf_path: bool,
    ) {
        self.fd6818.idle(syst);
        self.fd6818.set_frequency_hz(syst, freq_hz);
        self.fd6818.set_wide_bandwidth(syst, true);
        self.assert_band(syst, if uhf_path { Band::Uhf } else { Band::Vhf });
        self.fd6818.rx_on(syst);
    }

    pub fn freq_scan_enable(&mut self, syst: &mut SYST) {
        self.fd6818.freq_scan_enable(syst);
    }

    pub fn freq_scan_disable(&mut self, syst: &mut SYST) {
        self.fd6818.freq_scan_disable(syst);
    }

    pub fn check_freq_scan(&mut self, syst: &mut SYST) -> Option<u32> {
        self.fd6818.check_freq_scan(syst)
    }

    pub fn set_subaudio_scan_filter(&mut self, syst: &mut SYST, enabled: bool) {
        self.fd6818.set_subaudio_scan_filter(syst, enabled);
    }

    pub fn detect_subaudio_raw(&mut self, syst: &mut SYST) -> RawTone {
        self.fd6818.detect_subaudio_raw(syst)
    }

    pub fn correct_measured_freq_word(&self, raw_word: u32) -> u32 {
        self.fd6818.correct_measured_freq_word(raw_word)
    }
}
