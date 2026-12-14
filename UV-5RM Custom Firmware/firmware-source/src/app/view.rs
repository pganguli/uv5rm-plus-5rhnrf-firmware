//! Read-only accessors used by the UI and the overlay API.

use super::*;

impl<'a> App<'a> {
    pub fn launcher_index(&self) -> usize {
        self.launcher_index
    }

    pub fn launcher_item_count(&self) -> usize {
        launcher::total_item_count()
    }

    pub fn launcher_label_at(
        &mut self,
        index: usize,
        w: &mut dyn core::fmt::Write,
    ) {
        launcher::label_at(self, index, w);
    }

    pub fn launcher_available_at(&mut self, index: usize) -> bool {
        launcher::is_available_at(self, index)
    }

    pub fn chip_id(&self) -> u16 {
        self.chip_id
    }

    // getters
    pub fn mode(&self) -> Mode {
        self.mode
    }

    pub fn is_transmitting(&self) -> bool {
        self.transmitting
    }

    pub fn tx_prohibited(&self) -> bool {
        self.tx_prohibited
    }

    pub fn is_key_locked(&self) -> bool {
        self.key_lock
    }

    pub fn vox_enabled(&self) -> bool {
        self.settings.vox_switch
    }

    pub fn master_index(&self) -> usize {
        self.master
    }

    pub fn master_freq_hz(&self) -> u32 {
        self.sides[self.master].cfg.freq_hz
    }

    pub fn watching_freq_hz(&self) -> u32 {
        self.sides[self.watching].cfg.freq_hz
    }

    pub fn watching_channel_num(&self) -> u16 {
        self.sides[self.watching].channel_num
    }

    pub fn watching_is_channel_mode(&self) -> bool {
        self.sides[self.watching].vfo_chan == ChVfoMode::Channel
    }

    pub fn side_freq_hz(&self, index: usize) -> u32 {
        self.sides[index].cfg.freq_hz
    }

    pub fn side_tx_freq_hz(&self, index: usize) -> u32 {
        self.sides[index].cfg.tx_freq_hz
    }

    pub fn side_is_channel_mode(&self, index: usize) -> bool {
        self.sides[index].vfo_chan == ChVfoMode::Channel
    }

    pub fn side_channel_num(&self, index: usize) -> u16 {
        self.sides[index].channel_num
    }

    pub fn side_subaudio_rx(&self, index: usize) -> SubAudio {
        self.sides[index].cfg.subaudio_rx
    }

    pub fn side_subaudio_tx(&self, index: usize) -> SubAudio {
        self.sides[index].cfg.subaudio_tx
    }

    pub fn side_power(&self, index: usize) -> Power {
        self.sides[index].cfg.power
    }

    pub fn side_modulation(&self, index: usize) -> Modulation {
        self.sides[index].cfg.modulation
    }

    pub fn side_wide_band(&self, index: usize) -> bool {
        self.sides[index].cfg.wide_band
    }

    pub fn side_reversed(&self, index: usize) -> bool {
        self.sides[index].reversed
    }

    /// Repeater shift direction: 0 = off/simplex, 1 = `+`, 2 = `-`.
    pub fn side_freq_dir(&self, index: usize) -> u8 {
        self.sides[index].shift_dir_offset().0
    }

    pub fn side_offset_hz(&self, index: usize) -> u32 {
        self.sides[index].shift_dir_offset().1
    }

    /// Trimmed channel name, `""` in VFO mode or for an unnamed channel.
    pub fn side_name_str(&self, index: usize) -> &str {
        channel_name_str(&self.sides[index].name)
    }

    pub fn watching_index(&self) -> usize {
        self.watching
    }

    pub fn last_signal_side(&self) -> Option<usize> {
        self.last_signal_side
    }

    pub fn radio_mut(&mut self) -> &mut Radio<'a> {
        &mut self.radio
    }

    pub fn storage_mut(&mut self) -> &mut Storage<'a> {
        &mut self.storage
    }

    pub fn settings(&self) -> &flash_map::Settings {
        &self.settings
    }

    pub fn fm_radio_mut(&mut self) -> &mut FmRadio<'a> {
        &mut self.fm_radio
    }

    pub fn scan_direction_up(&self) -> bool {
        scan::direction_up(self)
    }

    pub fn rssi_open(&self) -> bool {
        self.radio.rssi_open()
    }

    pub fn audio_open(&self) -> bool {
        self.radio.audio_is_open()
    }

    pub fn is_monitor(&self) -> bool {
        self.radio.is_monitor()
    }

    pub fn dual_standby_enabled(&self) -> bool {
        self.dual_standby
    }

    pub fn power_save_active(&self) -> bool {
        self.power_save
    }

    pub fn tx_elapsed_seconds(&self) -> u32 {
        self.tot_ticks as u32 / TICKS_PER_SECOND as u32
    }

    pub fn channel_display_mode(&self) -> ChannelDisplayMode {
        self.channel_display_mode
    }

    pub fn set_channel_display_mode(&mut self, mode: ChannelDisplayMode) {
        self.channel_display_mode = mode;
    }

    pub fn freq_input_len(&self) -> usize {
        if matches!(self.sides[self.master].vfo_chan, ChVfoMode::Vfo) {
            self.input.len
        } else {
            0
        }
    }

    pub fn freq_input_digit(&self, idx: usize) -> u8 {
        self.input.digits[idx]
    }

    pub fn channel_input_len(&self) -> usize {
        if matches!(self.sides[self.master].vfo_chan, ChVfoMode::Channel) {
            self.input.len
        } else {
            0
        }
    }

    pub fn dtmf_dial_active(&self) -> bool {
        self.dtmf_dial.is_some()
    }

    pub fn dtmf_dial_len(&self) -> usize {
        self.dtmf_dial.as_ref().map_or(0, |d| d.len)
    }

    pub fn dtmf_dial_digit(&self, idx: usize) -> u8 {
        self.dtmf_dial.as_ref().map_or(0, |d| d.digits[idx])
    }

    pub fn dtmf_dial_capacity(&self) -> usize {
        DTMF_DIAL_MAX_DIGITS
    }
}
