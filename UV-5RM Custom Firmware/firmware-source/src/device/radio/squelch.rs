//! Squelch, monitor, RSSI/AGC, RF gain and the mic / battery ADC reads.

use super::*;

impl<'a> Radio<'a> {
    pub fn read_mic_level(&mut self, syst: &mut SYST) -> u8 {
        let was_on = self.speaker_on;
        if was_on {
            self.set_speaker(false);
            delay::us(syst, Self::MIC_MUTE_SETTLE_US);
        }
        let level = (self.adc.read_channel(VOX_ADC_CHANNEL) >> 4) as u8;
        if was_on {
            self.set_speaker(true);
        }
        level
    }

    pub fn read_battery_raw(&mut self) -> u16 {
        self.adc.read_channel(BATT_ADC_CHANNEL)
    }

    pub fn toggle_monitor(&mut self) {
        self.monitor = !self.monitor;
    }

    pub fn set_monitor(&mut self, on: bool) {
        self.monitor = on;
    }

    pub fn is_monitor(&self) -> bool {
        self.monitor
    }

    // squelch / RSSI

    pub fn rssi_open(&self) -> bool {
        self.rssi_open
    }

    pub fn chip_squelch_open(&mut self, syst: &mut SYST) -> bool {
        self.fd6818.squelch_open(syst)
    }

    pub fn poll_squelch(
        &mut self,
        syst: &mut SYST,
        debounce_ticks: u8,
    ) -> bool {
        let am = self.cfg.modulation == Modulation::Am;
        if !am
            && self.audio_open
            && self.fd6818.tail_detected(syst)
            && !self.monitor
        {
            self.audio_open = false;
            self.sq_debounce = 0;
            self.fd6818.set_af_out(
                syst,
                AfOutState::Mute,
                self.cfg.wide_band,
                self.cfg.modulation,
            );
            self.set_speaker(false);
            return false;
        }

        let rssi_open = if am {
            self.fd6818.am_squelch_open(syst, self.sql_level, self.rssi_open)
        } else {
            self.fd6818.squelch_open(syst)
        };

        if rssi_open != self.rssi_open {
            self.rssi_debounce += 1;
            if self.rssi_debounce >= debounce_ticks {
                self.rssi_open = rssi_open;
                self.rssi_debounce = 0;
                board::set_rx_led(self.gpioa, rssi_open);
            }
        } else {
            self.rssi_debounce = 0;
        }

        let tone_ok = match self.cfg.subaudio_rx {
            SubAudio::None => true,
            SubAudio::Ctcss(_) | SubAudio::Dcs { .. } => {
                self.fd6818.subaudio_matched(syst)
            }
        };
        let open = self.monitor
            || ((rssi_open || (am && self.sql_level == 0)) && tone_ok);
        if open != self.audio_open {
            self.sq_debounce += 1;
            if self.sq_debounce >= debounce_ticks {
                self.audio_open = open;
                self.sq_debounce = 0;
                let state = if open {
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
                board::set_rx_led(self.gpioa, open);
                self.set_speaker(open);
            }
        } else {
            self.sq_debounce = 0;
        }
        self.audio_open
    }

    pub fn rssi(&mut self, syst: &mut SYST) -> u16 {
        self.fd6818.get_rssi(syst)
    }

    pub fn set_agc_fix(&mut self, syst: &mut SYST, rank: Option<u8>) {
        self.fd6818.set_agc_fix(syst, rank);
    }

    pub fn audio_is_open(&self) -> bool {
        self.audio_open
    }

    pub fn read_rf_gains(&mut self, syst: &mut SYST) -> (u8, u8, u8, u16) {
        self.fd6818.read_rf_gains(syst)
    }

    pub fn adjust_rf_gain(&mut self, syst: &mut SYST, menu: u8, up: bool) {
        self.fd6818.adjust_rf_gain(syst, menu, up);
    }
}
