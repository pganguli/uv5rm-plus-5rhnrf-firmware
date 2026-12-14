//! Power save, backlight, key auto-lock, battery, clock and dual standby.

use super::*;

impl<'a> App<'a> {
    // UTC wall clock
    pub fn utc_secs(&self) -> u32 {
        self.utc_secs
    }

    pub fn set_utc_secs(&mut self, secs: u32) {
        self.utc_secs = secs;
        self.utc_frac = 0;
    }

    /// `ticks` is 10ms units, same cadence as `poll_tot`. An unset clock stays
    /// unset rather than counting up from the epoch.
    pub fn poll_clock(&mut self, ticks: u16) {
        if self.utc_secs == bf5rh_abi::UTC_NOT_SET {
            return;
        }
        self.utc_frac += ticks;
        while self.utc_frac >= 100 {
            self.utc_frac -= 100;
            self.utc_secs = self.utc_secs.wrapping_add(1);
        }
    }

    // dual standby
    pub fn set_dual_standby(&mut self, syst: &mut SYST, enabled: bool) {
        self.dual_standby = enabled;
        self.dual_hold_ticks = DUAL_STANDBY_HOLD_TICKS;

        // force radio to watch current master side
        if !enabled && self.watching != self.master {
            self.watching = self.master;
            self.apply_watching_to_radio(syst);
        }
    }

    pub fn poll_dual_standby(&mut self, syst: &mut SYST, signal_present: bool) {
        if signal_present {
            self.last_signal_side = Some(self.watching);
        }
        if signal_present
            && !self.radio.is_monitor()
            && !matches!(self.mode, Mode::External(_))
        {
            let peak = match self.last_signal_peak {
                Some((_, peak)) if self.signal_held => peak.max(self.rssi_raw),
                _ => self.rssi_raw,
            };
            self.last_signal_peak = Some((self.watching as u8, peak));
            self.signal_held = true;
        } else {
            self.signal_held = false;
        }
        if !self.dual_standby || self.mode != Mode::Standby || self.transmitting
        {
            return;
        }
        if self.power_save {
            return;
        }
        if self.radio.is_monitor() {
            if self.watching != self.master {
                self.watching = self.master;
                self.apply_watching_to_radio(syst);
            }
            self.dual_hold_ticks = DUAL_STANDBY_HOLD_TICKS;
            return;
        }
        if signal_present {
            self.dual_hold_ticks = DUAL_STANDBY_HOLD_TICKS;
            return;
        }
        if self.dual_hold_ticks > 0 {
            self.dual_hold_ticks -= 1;
            return;
        }
        self.dual_hold_ticks = DUAL_STANDBY_HOLD_TICKS;
        self.watching = 1 - self.watching;
        self.apply_watching_to_radio(syst);
    }

    pub(super) fn note_power_save_activity(&mut self, syst: &mut SYST) {
        if self.ps_asleep {
            self.radio.enter_rx(syst);
            self.ps_asleep = false;
        }
        self.power_save = false;
        self.ps_idle_ticks = POWER_SAVE_IDLE_TICKS;
        self.ps_cycle_ticks = 0;
    }

    pub fn power_save_is_asleep(&self) -> bool {
        self.ps_asleep
    }

    pub fn poll_power_save(&mut self, syst: &mut SYST) {
        if self.settings.save_level == 0
            || self.mode != Mode::Standby
            || self.transmitting
        {
            if self.ps_idle_ticks != POWER_SAVE_IDLE_TICKS || self.ps_asleep {
                self.note_power_save_activity(syst);
            }
            return;
        }

        if !self.ps_asleep
            && (self.radio.rssi_open() || self.radio.audio_is_open())
        {
            self.power_save = false;
            self.ps_idle_ticks = POWER_SAVE_IDLE_TICKS;
            self.ps_cycle_ticks = 0;
            return;
        }

        if self.ps_idle_ticks > 0 {
            self.ps_idle_ticks -= 1;
            return;
        }

        self.power_save = true;
        if self.ps_cycle_ticks > 0 {
            self.ps_cycle_ticks -= 1;
            return;
        }

        if self.ps_asleep {
            self.radio.enter_rx(syst);
            self.ps_asleep = false;
            self.ps_cycle_ticks = POWER_SAVE_AWAKE_TICKS;
        } else {
            // About to sleep: if dual-standby is on, hand the *next* wake
            // to the other side. Only the cached config is pushed here,
            // the side we just woke up on already got its fair squelch
            // check during the awake window that's ending now.
            if self.dual_standby {
                self.watching = 1 - self.watching;
                self.push_watching_config();
            }
            self.radio.rf_sleep(syst);
            self.ps_asleep = true;
            self.ps_cycle_ticks = self.settings.save_level as u16
                * POWER_SAVE_SLEEP_TICKS_PER_LEVEL;
        }
    }

    // backlight
    pub(super) fn note_backlight_activity(&mut self) {
        self.bl_idle_ticks =
            self.settings.backlight_time as u16 * BACKLIGHT_STEP_TICKS;
    }

    pub fn poll_backlight(&mut self) {
        if self.radio.audio_is_open() {
            self.note_backlight_activity();
        }
        if self.bl_idle_ticks > 0 {
            self.bl_idle_ticks -= 1;
        }
    }

    pub fn backlight_should_be_on(&self) -> bool {
        self.transmitting
            || self.settings.backlight_time == 0
            || self.bl_idle_ticks > 0
    }

    // auto-lock
    pub(super) fn reset_key_idle(&mut self) {
        self.key_idle_ticks = self.settings.key_auto_lock as u16 * 50;
    }

    pub fn poll_auto_lock(&mut self, syst: &mut SYST, rx_active: bool) {
        if self.settings.key_auto_lock == 0
            || self.key_lock
            || self.mode != Mode::Standby
            || self.transmitting
            || rx_active
        {
            return;
        }
        if self.key_idle_ticks > 0 {
            self.key_idle_ticks -= 1;
            if self.key_idle_ticks == 0 {
                self.key_lock = true;
                self.radio.play_beep(syst);
            }
        }
    }

    // battery
    pub fn poll_battery(&mut self) {
        let raw12 = self.radio.read_battery_raw();

        // Ring buffer write
        self.battery_samples[self.battery_sample_idx] = raw12;
        self.battery_sample_idx = (self.battery_sample_idx + 1) & 3; // wrap at 4

        // Bars still use the instantaneous 8-bit sample for responsiveness
        let raw = (raw12 >> 4) as u8;
        let t = &self.battery_cal;
        self.battery_bars = if raw > t[5] {
            4
        } else if raw > t[4] {
            3
        } else if raw > t[3] {
            2
        } else if raw > t[2] {
            1
        } else {
            0
        };
    }

    pub fn init_battery_samples(&mut self) {
        for i in 0..4 {
            self.battery_samples[i] = self.radio.read_battery_raw();
        }
        self.battery_sample_idx = 0;
        let raw = (self.battery_samples[3] >> 4) as u8;
        let t = &self.battery_cal;
        self.battery_bars = if raw > t[5] {
            4
        } else if raw > t[4] {
            3
        } else if raw > t[3] {
            2
        } else if raw > t[2] {
            1
        } else {
            0
        };
    }

    pub fn battery_raw12_avg(&self) -> u16 {
        let sum: u32 = self.battery_samples.iter().map(|&v| v as u32).sum();
        (sum / 4) as u16
    }

    pub fn battery_bars(&self) -> u8 {
        self.battery_bars
    }

    pub fn battery_voltage_cv(&self) -> u16 {
        (self.battery_raw12_avg() as u32 * BATTERY_CAL_REFERENCE_CV as u32
            / self.settings.battery_cal_raw.max(1) as u32) as u16
    }
}
