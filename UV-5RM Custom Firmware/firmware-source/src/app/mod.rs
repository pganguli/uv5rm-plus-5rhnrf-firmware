//! Radio application state (`App`): modes, the two sides (A/B), settings, and wiring of the topic submodules below.

mod convert;
mod input;
mod keyfn;
mod keys;
mod launcher;
mod modes;
pub(crate) mod overlay;
mod scan;
mod settings;
mod side;
mod side_ops;
mod tx;

use convert::*;
use input::*;

use crate::device::flashlight::Flashlight;
use crate::device::fm_radio::FmRadio;
use crate::device::keypad::Keypad;
use crate::device::radio::{
    BandLock, ChannelConfig, Modulation, Power, Radio, RogerTone, SubAudio,
};
use crate::device::storage::Storage;
use crate::flash_map::{self, addr};
use cortex_m::peripheral::SYST;


const STEP_LIST_DECI_HZ: [u32; 9] =
    [250, 500, 625, 1000, 1250, 2000, 2500, 5000, 10000];
const DEFAULT_STEP_INDEX: u8 = 3;

const MAX_CHANNEL_NUM: u16 = 999;

const VFO_INPUT_DIGITS: usize = 6;
const CHANNEL_INPUT_DIGITS: usize = 3;

const DUAL_STANDBY_HOLD_TICKS: u16 = 10;
const TICKS_PER_SECOND: u16 = 100;

const NO_CHANNELS_HOLD_TICKS: u16 = 200;

const RX_BLINK_HALF_PERIOD: u16 = 5;

const DTMF_DIAL_MAX_DIGITS: usize = 16;

const POWER_SAVE_IDLE_TICKS: u16 = 1000;
const POWER_SAVE_AWAKE_TICKS: u16 = 10;
const POWER_SAVE_SLEEP_TICKS_PER_LEVEL: u16 = 10;

const BACKLIGHT_STEP_TICKS: u16 = 500;

/// TODO: calibrate per band
const RSSI_DBM_BASE: i16 = 160 + 10;

pub fn rssi_raw_to_dbm(raw: u16) -> i32 {
    raw as i32 - RSSI_DBM_BASE as i32
}

pub fn s_meter_level_of(dbm: i32) -> u8 {
    let pos = (-dbm).clamp(53, 141);
    if pos >= 93 {
        map(pos, 141, 93, 1, 9).clamp(1, 9) as u8
    } else {
        (9 + map(pos, 93, 53, 0, 4).clamp(0, 4)) as u8
    }
}

pub fn s_meter_s_number_of(dbm: i32) -> u8 {
    map((-dbm).clamp(53, 141), 141, 93, 1, 9).clamp(1, 9) as u8
}

pub fn s_meter_over_s9_of(dbm: i32) -> i32 {
    (93 - (-dbm).clamp(53, 141)).max(0)
}

pub const BATTERY_CAL_REFERENCE_CV: u16 = 760;

const VOX_THRESHOLD_TABLE: [u8; 11] =
    [127, 52, 62, 72, 84, 95, 106, 117, 125, 132, 140];
const VOX_TX_HYSTERESIS: u8 = 8;
const VOX_HOLD_AFTER_RX_TICKS: u8 = 150;
const VOX_HOLD_AFTER_KEY_TICKS: u8 = 40;
const VOX_HOLD_AFTER_TX_FAIL_TICKS: u8 = 120;
const VOX_HOLD_AFTER_PTT_TICKS: u8 = 100;

const RTONE_HZ_DIV_10: [u16; 4] = [100, 145, 175, 210];

// Mode
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Mode {
    Standby,
    AppMenu,
    Scan,
    ModeMenu,
    RangeInput,
    /// running external app from spi flash
    External(u8),
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum ChVfoMode {
    Vfo,
    Channel,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum ChannelDisplayMode {
    Frequency,
    Name,
    NameFreq,
}

pub struct App<'a> {
    pub radio: Radio<'a>,
    chip_id: u16,
    keypad: Keypad<'a>,
    storage: Storage<'a>,
    flashlight: Flashlight<'a>,
    mode: Mode,
    sides: [side::Side; 2],
    settings: flash_map::Settings,
    launcher_index: usize,
    chan_mode: u8,
    mode_menu_index: usize,
    range_lo_hz: u32,
    range_hi_hz: u32,
    range_stage: u8,
    range_err: bool,

    master: usize,
    watching: usize,
    last_signal_side: Option<usize>,

    last_signal_peak: Option<(u8, u8)>,
    signal_held: bool,

    input: DigitInput<VFO_INPUT_DIGITS>,
    key_lock: bool,
    transmitting: bool,
    tx_prohibited: bool,
    dual_standby: bool,
    dual_hold_ticks: u16,
    tot_ticks: u16,

    key_idle_ticks: u16,
    vox_det_dly: u8,
    vox_work_dly: u8,
    vox_active: bool,
    rtone_sounding: bool,
    rtone_self_keyed: bool,

    /// Ticks remaining to show the "NO CHANNELS" overlay after a VFO/Channel
    /// toggle finds nothing programmed. 0 = not showing.
    no_channels_ticks: u16,
    blink_phase: u16,
    /// Runtime "current call target" override:
    /// sticky across PTTs, set by a 3-digit manual DTMF dial, cleared
    /// whenever the active channel changes. Falls back to the side's own
    /// `ani_target` (a contact-table index) when `None`.
    ani_target_override: Option<[u8; 3]>,
    /// `Some` while the standby DTMF dial input box (`*` key) is open;
    /// `None` the rest of the time (normal standby display).
    dtmf_dial: Option<DigitInput<DTMF_DIAL_MAX_DIGITS>>,

    battery_cal: [u8; addr::DEV_BATT_LEN],
    battery_bars: u8,
    battery_samples: [u16; 4],
    battery_sample_idx: usize,

    rssi_raw: u8,
    mic_level: u8,

    channel_display_mode: ChannelDisplayMode,

    power_save: bool,
    ps_asleep: bool,
    ps_idle_ticks: u16,
    ps_cycle_ticks: u16,

    bl_idle_ticks: u16,

    scan: scan::ScanState,

    /// fm radio chip drvier
    /// keep for overlay::api_fm_*
    fm_radio: FmRadio<'a>,

    /// UTC seconds since 2000-01-01T00:00:00Z, `abi::UTC_NOT_SET` until
    /// somebody sets it
    utc_secs: u32,
    /// 10ms ticks not yet carried into `utc_secs`.
    utc_frac: u16,
}

mod poll;
mod power;
mod state;
mod view;

impl<'a> App<'a> {
    #[allow(clippy::too_many_arguments)]
    #[inline(never)]
    pub fn new(
        mut radio: Radio<'a>,
        chip_id: u16,
        keypad: Keypad<'a>,
        mut storage: Storage<'a>,
        flashlight: Flashlight<'a>,
        fm_radio: FmRadio<'a>,
        default_cfg: ChannelConfig,
        syst: &mut SYST,
    ) -> Self {
        let vfo_payload = storage.load_vfo_raw();
        let settings = storage
            .load_settings()
            .unwrap_or(flash_map::Settings::DEFAULT);
        let settings = flash_map::Settings {
            tx_forbid: true,
            ..settings
        };
        let battery_cal = storage.read_battery_calibration();

        let mut sides = [
            side::Side {
                vfo_chan: ChVfoMode::Vfo,
                channel_num: 0,
                freq_step: DEFAULT_STEP_INDEX,
                rx_freq_hz: default_cfg.freq_hz,
                tx_freq_hz: default_cfg.tx_freq_hz,
                freq_dir: 0,
                offset_hz: 0,
                reversed: false,
                rx_only: false,
                ani_target: None,
                cfg: default_cfg,
                name: [0; 12],
                vfo_backup: side::VfoBackup {
                    rx_freq_hz: default_cfg.freq_hz,
                    freq_dir: 0,
                    offset_hz: 0,
                    wide_band: default_cfg.wide_band,
                    power: default_cfg.power,
                    subaudio_tx: default_cfg.subaudio_tx,
                    subaudio_rx: default_cfg.subaudio_rx,
                    ani_target: None,
                },
            },
            side::Side {
                vfo_chan: ChVfoMode::Vfo,
                channel_num: 0,
                freq_step: DEFAULT_STEP_INDEX,
                rx_freq_hz: default_cfg.freq_hz,
                tx_freq_hz: default_cfg.tx_freq_hz,
                freq_dir: 0,
                offset_hz: 0,
                reversed: false,
                rx_only: false,
                ani_target: None,
                cfg: default_cfg,
                name: [0; 12],
                vfo_backup: side::VfoBackup {
                    rx_freq_hz: default_cfg.freq_hz,
                    freq_dir: 0,
                    offset_hz: 0,
                    wide_band: default_cfg.wide_band,
                    power: default_cfg.power,
                    subaudio_tx: default_cfg.subaudio_tx,
                    subaudio_rx: default_cfg.subaudio_rx,
                    ani_target: None,
                },
            },
        ];

        if let Some(buf) = vfo_payload {
            for (half, s) in sides.iter_mut().enumerate() {
                let bytes: [u8; addr::VFO_SIZE as usize] = buf[half
                    * addr::VFO_SIZE as usize
                    ..(half + 1) * addr::VFO_SIZE as usize]
                    .try_into()
                    .unwrap();
                let vfo = flash_map::VfoMode::from_bytes(&bytes);
                if vfo.freq_deci_hz() != 0 {
                    s.load_vfo(&vfo);
                }
            }
        }

        // Restore each side's last active mode (VFO vs Channel) + modulation
        if let Some(state) = storage.load_channel_state() {
            for (half, s) in sides.iter_mut().enumerate() {
                let is_channel = state[half * 3] != 0;
                let num = u16::from_le_bytes([
                    state[half * 3 + 1],
                    state[half * 3 + 2],
                ])
                .min(MAX_CHANNEL_NUM);
                if is_channel && !storage.is_channel_empty(num) {
                    let ch = storage.read_channel(num);
                    s.load_channel(num, &ch);
                }
                // Channels take their modulation from their band.
                if s.vfo_chan == ChVfoMode::Vfo {
                    s.cfg.modulation = modulation_from_raw(state[6 + half]);
                }
            }
        }

        // First power-on: open on channel 1 rather than a bare VFO.
        if storage.load_channel_state().is_none()
            && !storage.is_channel_empty(0)
        {
            let ch = storage.read_channel(0);
            for s in sides.iter_mut() {
                s.load_channel(0, &ch);
            }
        }

        let (chan_mode, range_lo_hz, range_hi_hz) = modes::restore(&settings);

        radio.set_frequency(sides[0].cfg.freq_hz);
        radio.set_tx_frequency(sides[0].cfg.tx_freq_hz);
        radio.set_power(sides[0].cfg.power);
        radio.set_subaudio_tx(sides[0].cfg.subaudio_tx);
        radio.set_subaudio_rx(sides[0].cfg.subaudio_rx);
        radio.set_modulation(sides[0].cfg.modulation);

        let mut app = App {
            radio,
            chip_id,
            keypad,
            storage,
            mode: Mode::Standby,
            sides,
            settings,
            launcher_index: 0,
            chan_mode,
            mode_menu_index: chan_mode as usize,
            range_lo_hz,
            range_hi_hz,
            range_stage: 0,
            range_err: false,
            master: 0,
            watching: 0,
            last_signal_side: None,
            last_signal_peak: None,
            signal_held: false,
            input: DigitInput::new(),
            key_lock: false,
            transmitting: false,
            tx_prohibited: false,
            flashlight,
            dual_standby: settings.dual_standby,
            dual_hold_ticks: DUAL_STANDBY_HOLD_TICKS,
            tot_ticks: 0,
            key_idle_ticks: 0,
            vox_det_dly: 0,
            vox_work_dly: 0,
            vox_active: false,
            rtone_sounding: false,
            rtone_self_keyed: false,
            no_channels_ticks: 0,
            blink_phase: 0,
            ani_target_override: None,
            dtmf_dial: None,
            battery_cal,
            battery_bars: 4,
            battery_samples: [0; 4],
            battery_sample_idx: 0,
            rssi_raw: 0,
            mic_level: 0,
            channel_display_mode: channel_display_mode_from_u8(
                settings.channel_display_mode,
            ),
            power_save: false,
            ps_asleep: false,
            ps_idle_ticks: POWER_SAVE_IDLE_TICKS,
            ps_cycle_ticks: 0,
            bl_idle_ticks: settings.backlight_time as u16
                * BACKLIGHT_STEP_TICKS,
            scan: scan::ScanState::new(),
            fm_radio,
            utc_secs: bf5rh_abi::UTC_NOT_SET,
            utc_frac: 0,
        };
        app.apply_settings_to_hw(syst);
        app
    }

    pub(crate) fn apply_settings_to_hw(&mut self, syst: &mut SYST) {
        let s = self.settings;
        self.radio.set_sql_level(syst, s.sql_level);
        self.radio.set_volume_level(syst, s.volume);
        self.radio.set_tail_elimination(s.tail_elimination);
        self.radio.set_rptrl(s.rptrl);
        self.radio.set_beeps_enabled(s.beeps_switch);
        self.radio.set_roger_tone(RogerTone::from_u8(s.roger_tone));
        self.radio.set_rit_offset(s.rit_offset as i32 * 10);
        self.radio
            .set_tx_allowed(BandLock::from_u8(s.band_lock).tx_ranges());
        self.set_dual_standby(syst, s.dual_standby);
        self.set_channel_display_mode(channel_display_mode_from_u8(
            s.channel_display_mode,
        ));
    }

    pub(super) fn refresh_channel_display(&mut self, num: u16) {
        side_ops::refresh_channel_display(self, num);
    }
}


pub(crate) fn modes_table() -> &'static [modes::ChanMode] {
    &modes::MODES
}
