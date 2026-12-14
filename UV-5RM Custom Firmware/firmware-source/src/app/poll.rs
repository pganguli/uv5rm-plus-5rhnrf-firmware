//! Periodic polling: VOX, signal meters, keys, PTT/TOT, squelch, scan, blink.

use super::*;

impl<'a> App<'a> {
    // VOX
    pub fn poll_vox(
        &mut self,
        syst: &mut SYST,
        mic_level: u8,
        rx_active: bool,
    ) {
        if self.vox_det_dly > 0 {
            self.vox_det_dly -= 1;
        }
        if self.vox_work_dly > 0 {
            self.vox_work_dly -= 1;
        }
        if !self.settings.vox_switch {
            return;
        }
        if self.mode != Mode::Standby || (!self.transmitting && rx_active) {
            self.vox_det_dly = VOX_HOLD_AFTER_RX_TICKS;
            return;
        }
        if self.vox_det_dly != 0 {
            return;
        }

        let level = self.settings.vox_level.clamp(1, 9) as usize;
        let mut threshold = VOX_THRESHOLD_TABLE[level];
        if self.transmitting {
            threshold = threshold.saturating_sub(VOX_TX_HYSTERESIS);
        }

        if mic_level > threshold {
            self.vox_work_dly = 50 + self.settings.vox_delay.min(15) * 10;
            if !self.transmitting {
                self.set_ptt(syst, true);
                if self.transmitting {
                    self.vox_active = true;
                } else {
                    self.vox_det_dly = VOX_HOLD_AFTER_TX_FAIL_TICKS;
                    self.vox_work_dly = 0;
                }
            }
        }
        if self.vox_active && self.vox_work_dly == 0 {
            self.vox_active = false;
            self.set_ptt(syst, false);
        }
    }

    pub fn set_rssi_raw(&mut self, val: u8) {
        self.rssi_raw = val;
    }

    pub fn rssi_dbm(&self) -> i32 {
        rssi_raw_to_dbm(self.rssi_raw as u16)
    }

    pub fn last_signal_peak(&self) -> Option<(usize, i32)> {
        self.last_signal_peak
            .map(|(side, raw)| (side as usize, rssi_raw_to_dbm(raw as u16)))
    }

    pub fn s_meter_level(&self) -> u8 {
        s_meter_level_of(self.rssi_dbm())
    }

    pub fn s_meter_s_number(&self) -> u8 {
        s_meter_s_number_of(self.rssi_dbm())
    }

    pub fn s_meter_over_s9_dbm(&self) -> i32 {
        s_meter_over_s9_of(self.rssi_dbm())
    }

    pub fn mic_level(&self) -> u8 {
        self.mic_level
    }

    pub fn set_mic_level(&mut self, level: u8) {
        self.mic_level = level;
    }

    pub fn poll_no_channels_notice(&mut self, ticks: u16) {
        self.no_channels_ticks = self.no_channels_ticks.saturating_sub(ticks);
    }

    pub fn no_channels_notice(&self) -> bool {
        self.no_channels_ticks > 0
    }

    pub fn poll_blink(&mut self) {
        self.blink_phase = self.blink_phase.wrapping_add(1);
    }

    pub fn rx_blink_on(&self) -> bool {
        (self.blink_phase / RX_BLINK_HALF_PERIOD).is_multiple_of(2)
    }

    // key dispatch
    pub fn poll_keys(&mut self, syst: &mut SYST) {
        self.keypad.poll(syst);
        while let Some(ev) = self.keypad.pop_event() {
            keys::dispatch(self, syst, ev);
        }
    }

    // PTT
    pub fn set_ptt(&mut self, syst: &mut SYST, pressed: bool) {
        tx::set_ptt(self, syst, pressed);
    }

    pub fn poll_tot(&mut self, syst: &mut SYST, ticks: u16) {
        tx::poll_tot(self, syst, ticks);
    }

    pub fn poll_squelch(&mut self, syst: &mut SYST, db: u8) {
        self.radio.poll_squelch(syst, db);
    }

    pub fn poll_scan(&mut self, syst: &mut SYST) {
        scan::poll(self, syst);
    }
}
