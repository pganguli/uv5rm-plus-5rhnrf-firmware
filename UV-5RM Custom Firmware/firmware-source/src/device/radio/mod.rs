#![allow(dead_code)]

use crate::board;
use crate::drivers::fd6818b::{AfOutState, Fd6818};
pub use crate::drivers::fd6818b::{Modulation, Power, RawTone, SubAudio};
use crate::hal::{adc, debounce, delay};
use at32f421_pac as pac;
use cortex_m::peripheral::SYST;

const SEND_TAIL_HOLD_MS: u32 = 300;

/// 1000Hz/60ms
const BEEP_TONES: [(u16, u32); 1] = [(100, 60)];
/// 1000Hz/80ms, 850Hz/80ms
const ROGER_TONES: [(u16, u32); 2] = [(100, 80), (85, 80)];

const TONE_SETTLE_MS: u32 = 2;

/// OpenGD77-style boot-tune note table: standard 12-tone equal temperament,
/// A2=110Hz, values in `hz_div_10`. Index 0 is `tone_index` 1 (A2), so a
/// boot-tune pair looks up `BOOT_TUNE_HZ_DIV_10[tone_index - 1]`.
pub const BOOT_TUNE_HZ_DIV_10: [u16; 45] = [
    11, 12, 12, 13, 14, 15, 16, 16, 17, 19, 20, 21, 22, 23, 25, 26, 28, 29, 31,
    33, 35, 37, 39, 42, 44, 47, 49, 52, 55, 59, 62, 66, 70, 74, 78, 83, 88, 93,
    99, 105, 111, 117, 124, 132, 140,
];

/// One period unit in an OpenGD77-style boot-tune `(tone_index, duration)`
/// pair.
const BOOT_TUNE_PERIOD_MS: u32 = 30;

/// `txOffTone`: what plays right after PTT release, before the tail
/// elimination tone (if any) and the return to RX.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum RogerTone {
    Off,
    /// roger beep
    Roger,
    /// MDC1200 burst
    Mdc1200,
}

impl RogerTone {
    pub fn from_u8(v: u8) -> RogerTone {
        match v {
            1 => RogerTone::Roger,
            2 => RogerTone::Mdc1200,
            _ => RogerTone::Off,
        }
    }
}

/// ADC channel for VOX mic level (PA0 = ADC_IN0).
pub const VOX_ADC_CHANNEL: u8 = 0;
/// ADC channel for battery voltage (PA1 = ADC_IN1).
pub const BATT_ADC_CHANNEL: u8 = 1;

// TX frequency allow-list
/// A closed frequency window in Hz: `[low_hz, high_hz]`.
#[derive(Clone, Copy, PartialEq, Eq)]
pub struct FreqRange {
    pub low_hz: u32,
    pub high_hz: u32,
}

impl FreqRange {
    pub const fn contains(&self, freq_hz: u32) -> bool {
        freq_hz >= self.low_hz && freq_hz <= self.high_hz
    }
}

const MAX_FREQ_RANGES: usize = 8;

#[derive(Clone, Copy)]
pub struct FreqRanges {
    ranges: [FreqRange; MAX_FREQ_RANGES],
    count: u8,
}

impl FreqRanges {
    pub const fn empty() -> Self {
        FreqRanges {
            ranges: [FreqRange {
                low_hz: 0,
                high_hz: 0,
            }; MAX_FREQ_RANGES],
            count: 0,
        }
    }

    pub fn from_slice(windows: &[FreqRange]) -> Self {
        let mut out = Self::empty();
        for &w in windows.iter().take(MAX_FREQ_RANGES) {
            out.ranges[out.count as usize] = w;
            out.count += 1;
        }
        out
    }

    /// The FD6818B's own synthesizer capability, from datasheet -- same
    /// underlying BK48xx PLL as K6's FD6818, chip-generic.
    pub fn hardware() -> Self {
        Self::from_slice(&[
            FreqRange {
                low_hz: 16_000_000,
                high_hz: 560_000_000,
            },
            FreqRange {
                low_hz: 740_000_000,
                high_hz: 1_120_000_000,
            },
        ])
    }

    pub fn allows(&self, freq_hz: u32) -> bool {
        self.ranges[..self.count as usize]
            .iter()
            .any(|r| r.contains(freq_hz))
    }

    /// Overall `(lowest low_hz, highest high_hz)` across all defined
    /// windows, for wrapping a stepped scan at the outer edges, not a
    /// membership test (the gap between disjoint windows, if any, isn't
    /// considered).
    pub fn bounds(&self) -> (u32, u32) {
        let active = &self.ranges[..self.count as usize];
        let lo = active.iter().map(|r| r.low_hz).min().unwrap_or(0);
        let hi = active.iter().map(|r| r.high_hz).max().unwrap_or(u32::MAX);
        (lo, hi)
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum BandLock {
    /// EU & CN amateur: 144-146MHz + 430-440MHz
    Ce,
    /// US amateur: 144-148MHz + 420-450MHz.
    Fcc,
    /// UK amateur: 144-148MHz + 430-440MHz.
    Gb,
    /// 137-174MHz + 400-430MHz.
    Mhz430,
    /// 137-174MHz + 400-438MHz.
    Mhz438,
    /// PMR446: 446.00625-446.19375MHz.
    Pmr,
    /// FRS/GMRS (462.550-462.725MHz + 467.550-467.725MHz) plus the 5 fixed
    /// MURS channels.
    GmrsFrsMurs,
    /// Canadian amateur: 144-148MHz + 430-450MHz.
    Ca,
    /// TX disabled on every frequency.
    All,
    /// No restriction beyond the hardware's own synthesizer range
    None,
}

impl BandLock {
    pub fn from_u8(v: u8) -> BandLock {
        match v {
            1 => BandLock::Fcc,
            2 => BandLock::Gb,
            3 => BandLock::Mhz430,
            4 => BandLock::Mhz438,
            5 => BandLock::Pmr,
            6 => BandLock::GmrsFrsMurs,
            7 => BandLock::Ca,
            8 => BandLock::All,
            9 => BandLock::None,
            _ => BandLock::Ce,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            BandLock::Ce => "CE HAM",
            BandLock::Fcc => "FCC HAM",
            BandLock::Gb => "GB HAM",
            BandLock::Mhz430 => "400-430",
            BandLock::Mhz438 => "400-438",
            BandLock::Pmr => "PMR446",
            BandLock::GmrsFrsMurs => "GMRS/FRS",
            BandLock::Ca => "CA HAM",
            BandLock::All => "ALL LOCK",
            BandLock::None => "UNLOCK",
        }
    }

    pub fn tx_ranges(self) -> FreqRanges {
        const fn r(low_hz: u32, high_hz: u32) -> FreqRange {
            FreqRange { low_hz, high_hz }
        }
        match self {
            BandLock::Fcc => FreqRanges::from_slice(&[
                r(144_000_000, 148_000_000),
                r(222_000_000, 225_000_000),
                r(420_000_000, 450_000_000),
                // FRS/GMRS
                r(462_550_000, 462_725_000),
                r(467_550_000, 467_725_000),
                // MURS
                r(151_820_000, 151_940_000),
                r(154_570_000, 154_600_000),
            ]),
            BandLock::Ce => FreqRanges::from_slice(&[
                r(144_000_000, 146_000_000),
                r(430_000_000, 440_000_000),
            ]),
            BandLock::Gb => FreqRanges::from_slice(&[
                r(144_000_000, 148_000_000),
                r(430_000_000, 440_000_000),
            ]),
            BandLock::Mhz430 => FreqRanges::from_slice(&[
                r(137_000_000, 174_000_000),
                r(400_000_000, 430_000_000),
            ]),
            BandLock::Mhz438 => FreqRanges::from_slice(&[
                r(137_000_000, 174_000_000),
                r(400_000_000, 438_000_000),
            ]),
            BandLock::Pmr => {
                FreqRanges::from_slice(&[r(446_006_250, 446_193_750)])
            }
            BandLock::GmrsFrsMurs => FreqRanges::from_slice(&[
                r(462_550_000, 462_725_000),
                r(467_550_000, 467_725_000),
                r(151_820_000, 151_820_000),
                r(151_880_000, 151_880_000),
                r(151_940_000, 151_940_000),
                r(154_570_000, 154_570_000),
                r(154_600_000, 154_600_000),
            ]),
            BandLock::Ca => FreqRanges::from_slice(&[
                r(144_000_000, 148_000_000),
                r(430_000_000, 450_000_000),
            ]),
            BandLock::All => FreqRanges::empty(),
            BandLock::None => FreqRanges::hardware(),
        }
    }
}

// types
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Band {
    Vhf,
    Uhf,
}

impl Band {
    pub fn from_freq_hz(freq_hz: u32) -> Self {
        if freq_hz >= 300_000_000 {
            Band::Uhf
        } else {
            Band::Vhf
        }
    }
}

#[derive(Clone, Copy)]
pub struct ChannelConfig {
    pub freq_hz: u32,
    pub tx_freq_hz: u32,
    pub wide_band: bool,
    pub power: Power,
    pub subaudio_tx: SubAudio,
    pub subaudio_rx: SubAudio,
    pub modulation: Modulation,
}

#[derive(Clone, Copy)]
pub struct AniConfig {
    pub machine_id: [u8; 3],
    separator: u8,
}

/// Separator symbol table, indexed by the flash `separator` field (0-5):
/// A, B, C, D, `*`, `#`.
const SEPARATOR_SYMBOLS: [u8; 6] = [10, 11, 12, 13, 14, 15];

impl AniConfig {
    pub fn from_raw(machine_id: [u8; 3], separator_idx: u8) -> Self {
        let separator_idx = if separator_idx > 5 { 4 } else { separator_idx };
        AniConfig {
            machine_id,
            separator: SEPARATOR_SYMBOLS[separator_idx as usize],
        }
    }
}

pub struct Radio<'a> {
    pub(crate) fd6818: Fd6818<'a>,
    gpioa: &'a pac::Gpioa,
    gpiob: &'a pac::Gpiob,
    adc: adc::Adc<'a>,
    ptt_debouncer: debounce::Debouncer,
    cfg: ChannelConfig,

    sql_level: u8,
    tail_elimination: bool,
    rptrl: u8,
    beeps_enabled: bool,
    roger_tone: RogerTone,
    scramble_level: u8,

    rit_offset_hz: i32,

    audio_open: bool,
    sq_debounce: u8,

    rf_parked: bool,

    rssi_open: bool,
    rssi_debounce: u8,

    tx_state: bool,

    ani: AniConfig,

    tx_allowed: FreqRanges,
    monitor: bool,

    speaker_on: bool,
}

mod scan;
mod squelch;
mod tones;
mod txrx;

impl<'a> Radio<'a> {
    pub fn new(
        fd6818: Fd6818<'a>,
        gpioa: &'a pac::Gpioa,
        gpiob: &'a pac::Gpiob,
        adc_regs: &'a pac::Adc,
        cfg: ChannelConfig,
        ani: AniConfig,
    ) -> Self {
        Radio {
            fd6818,
            gpioa,
            gpiob,
            adc: adc::Adc::new(adc_regs),
            ptt_debouncer: debounce::Debouncer::new(board::read_ptt(gpioa)),
            cfg,
            sql_level: 3,
            tail_elimination: true,
            rptrl: 0,
            beeps_enabled: true,
            roger_tone: RogerTone::Off,
            scramble_level: 0,
            rit_offset_hz: 0,
            audio_open: false,
            sq_debounce: 0,
            rf_parked: false,
            rssi_open: false,
            rssi_debounce: 0,
            tx_state: false,
            ani,
            tx_allowed: FreqRanges::hardware(),
            monitor: false,
            speaker_on: false,
        }
    }

    // ADC

    const MIC_MUTE_SETTLE_US: u32 = 500;

    // band
    fn band(&self) -> Band {
        Band::from_freq_hz(self.cfg.freq_hz)
    }

    fn band_of(freq_hz: u32) -> Band {
        Band::from_freq_hz(freq_hz)
    }

    fn assert_band(&mut self, syst: &mut SYST, band: Band) {
        match band {
            Band::Uhf => self.fd6818.set_band_uhf(syst),
            Band::Vhf => self.fd6818.set_band_vhf(syst),
        }
    }

    // config setters
    pub fn set_frequency(&mut self, freq_hz: u32) {
        self.cfg.freq_hz = freq_hz;
    }

    pub fn set_tx_frequency(&mut self, freq_hz: u32) {
        self.cfg.tx_freq_hz = freq_hz;
    }

    pub fn tx_freq_hz(&self) -> u32 {
        self.cfg.tx_freq_hz
    }

    pub fn power(&self) -> Power {
        self.cfg.power
    }

    pub fn set_power(&mut self, power: Power) {
        self.cfg.power = power;
    }

    pub fn set_subaudio_tx(&mut self, sub: SubAudio) {
        self.cfg.subaudio_tx = sub;
    }

    pub fn set_subaudio_rx(&mut self, sub: SubAudio) {
        self.cfg.subaudio_rx = sub;
    }

    pub fn set_modulation(&mut self, modulation: Modulation) {
        self.cfg.modulation = modulation;
    }

    pub fn set_wide_bandwidth(&mut self, wide: bool) {
        self.cfg.wide_band = wide;
    }

    pub fn set_sql_level(&mut self, syst: &mut SYST, level: u8) {
        self.sql_level = level;
        self.fd6818.set_squelch_level(syst, self.cfg.freq_hz, level);
    }

    /// User volume: 0 = loudest (stock DAC gain 15) .. 3 = quietest.
    pub fn set_volume_level(&mut self, syst: &mut SYST, level: u8) {
        const GAINS: [u8; 4] = [15, 10, 6, 2];
        self.fd6818.set_dac_gain(GAINS[(level & 3) as usize]);
        if self.audio_open {
            self.fd6818.set_af_out(syst, AfOutState::RxAudio, self.cfg.wide_band, self.cfg.modulation);
        }
    }

    pub fn set_tail_elimination(&mut self, enabled: bool) {
        self.tail_elimination = enabled;
    }

    pub fn set_rptrl(&mut self, steps: u8) {
        self.rptrl = steps;
    }

    pub fn set_beeps_enabled(&mut self, enabled: bool) {
        self.beeps_enabled = enabled;
    }

    pub fn set_roger_tone(&mut self, tone: RogerTone) {
        self.roger_tone = tone;
    }

    pub fn set_scramble_level(&mut self, syst: &mut SYST, level: u8) {
        self.scramble_level = level;
        self.fd6818.set_scramble(syst, level);
    }

    pub fn set_rit_offset(&mut self, hz: i32) {
        self.rit_offset_hz = hz;
    }
}


pub fn ctcss_raw_to_tenths_hz(raw: u16) -> u16 {
    Fd6818::ctcss_raw_to_tenths_hz(raw)
}

pub fn find_standard_ctcss(tenths_hz: u16, table: &[u16]) -> Option<u16> {
    Fd6818::find_standard_ctcss(tenths_hz, table)
}

pub fn find_standard_dcs(raw23: u32, table: &[u16]) -> Option<u16> {
    Fd6818::find_standard_dcs(raw23, table)
}
