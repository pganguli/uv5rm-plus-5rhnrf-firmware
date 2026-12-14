//! FD6818 (BK4819-family) RF transceiver driver: types, the `Fd6818` struct, calibration setters and the three-wire bus.

use crate::board;
use crate::hal::delay;
use at32f421_pac as pac;
use cortex_m::peripheral::SYST;

#[derive(Clone, Copy)]
pub struct SquelchCal {
    /// RSSI threshold to open, indexed by squelch level 0..9 (0 = always
    /// open). REG 0x78 units, 0.5dB/step.
    pub th_in: [u8; 10],
    pub th_out: [u8; 10],
    pub off_u400: [u8; 16],
    pub off_u350: [u8; 16],
    pub off_v136: [u8; 16],
    pub off_v200: [u8; 16],
}

#[derive(Clone, Copy)]
enum SqlBand {
    U400,
    U350,
    V136,
    V200,
}

impl SquelchCal {
    pub const DEFAULT: SquelchCal = SquelchCal {
        th_in: [0, 89, 91, 93, 95, 97, 99, 102, 105, 107],
        th_out: [0, 87, 89, 91, 93, 95, 97, 99, 102, 105],
        off_u400: [4, 4, 4, 4, 4, 4, 4, 4, 4, 4, 4, 4, 4, 0, 0, 0],
        off_u350: [0; 16],
        off_v136: [4, 4, 4, 4, 4, 4, 4, 4, 2, 2, 0, 0, 0, 0, 0, 0],
        off_v200: [0; 16],
    };
}

#[derive(Clone, Copy, PartialEq, Eq)]
#[allow(dead_code)] // power-level selection not yet exercised by the plain-FM smoke test
pub enum Power {
    Low,
    Mid,
    High,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum AfOutState {
    Mute,
    RxAudio,
    #[allow(dead_code)]
    RxAlarmTone,
    Beep,
    #[allow(dead_code)]
    CtcDcsTest,
    #[allow(dead_code)]
    FskTest,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Modulation {
    Fm,
    Am,
    Usb,
}

/// A tone auto-detected off air by the hardware decoder
/// before matching against a standard table.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum RawTone {
    None,
    /// Raw CTCSS frequency word, same units `subaudio_reg_word` produces.
    Ctcss(u16),
    /// Raw 23-bit DCS/CDCSS codeword.
    Dcs(u32),
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum SubAudio {
    None,
    /// Analog CTCSS tone, in tenths of Hz (e.g. `1000` = 100.0Hz).
    Ctcss(u16),
    /// Digital-coded squelch. `code` is the plain-binary DCS tone value
    /// (see `DCS_TABLE`, e.g. `0o023`); `inverted` selects the "I" (inverted
    /// polarity) vs "N" (normal) variant.
    Dcs {
        code: u16,
        inverted: bool,
    },
}

/// Which status-register bit means "sub-audio matched" for the currently
/// configured RX sub-audio kind, CTCSS and the two DCS polarities each use
/// a different bit of `REG_STATUS`.
#[derive(Clone, Copy, PartialEq, Eq)]
enum SubaudioMatchBit {
    Ctcss,
    DcsNormal,
    DcsInverted,
}

pub struct Fd6818<'a> {
    gpioa: &'a pac::Gpioa,
    gpioc: &'a pac::Gpioc,
    xtal_adjust: u8,
    vol_wideband: u8,
    vol_narrowband: u8,
    mic_mod_depth: u8,
    cts_mod_depth: u8,
    dcs_mod_depth: u8,
    pa_target: u8,
    rx_match_bit: SubaudioMatchBit,
    tone_active: bool,
    current_wide: bool,
    band_uhf: bool,
    squelch_cal: SquelchCal,
    /// Analog AF DAC gain (low nibble of REG_VOLUME); user volume control.
    dac_gain: u8,
}

mod audio;
mod band;
mod consts;
mod data;
mod power;
mod rx;
mod subaudio;
mod tx;

use consts::*;

#[allow(dead_code)]
impl<'a> Fd6818<'a> {
    pub fn new(gpioa: &'a pac::Gpioa, gpioc: &'a pac::Gpioc) -> Self {
        Fd6818 {
            gpioa,
            gpioc,
            xtal_adjust: XTAL_ADJUST_ZERO_POINT,
            vol_wideband: 25,
            vol_narrowband: 25,
            mic_mod_depth: 0,
            cts_mod_depth: 0,
            dcs_mod_depth: 0,
            pa_target: 100,
            rx_match_bit: SubaudioMatchBit::Ctcss,
            squelch_cal: SquelchCal::DEFAULT,
            dac_gain: DAC_GAIN as u8,
            tone_active: false,
            current_wide: true,
            band_uhf: true,
        }
    }

    /// xtal calibration byte in flash (0xF210+6)
    pub fn set_xtal_adjust(&mut self, value: u8) {
        self.xtal_adjust = value;
    }

    /// Calibrated APC target byte, read from flash at the address
    /// `pa_target_addr()` gives for the current frequency and power level.
    pub fn set_pa_calibration(&mut self, target: u8) {
        self.pa_target = target;
    }

    pub fn pa_target(&self) -> u8 {
        self.pa_target
    }

    /// Calibration bytes from the flash block at 0xF210 : offset 0 is mic
    /// modulation depth, offset 1 is CTCSS modulation depth, offset 2 is DCS
    /// modulation depth, offsets 3/4 are wideband/narrowband AF volume (max
    /// 31 each).
    pub fn set_audio_calibration(
        &mut self,
        mic_mod_depth: u8,
        cts_mod_depth: u8,
        dcs_mod_depth: u8,
        vol_wideband: u8,
        vol_narrowband: u8,
    ) {
        self.mic_mod_depth = mic_mod_depth;
        self.cts_mod_depth = cts_mod_depth;
        self.dcs_mod_depth = dcs_mod_depth;
        self.vol_wideband = vol_wideband;
        self.vol_narrowband = vol_narrowband;
    }

    pub fn set_squelch_cal(&mut self, cal: SquelchCal) {
        self.squelch_cal = cal;
    }

    // --- bus primitives ---

    fn write_bits(&mut self, syst: &mut SYST, byte: u8) {
        let mut mask: u8 = 0x80;
        while mask != 0 {
            board::set_fd6818_sck(self.gpioa, false);
            board::set_shared_sda(self.gpioa, byte & mask != 0);
            delay::us(syst, BIT_DELAY_US);
            board::set_fd6818_sck(self.gpioa, true);
            delay::us(syst, BIT_DELAY_US);
            mask >>= 1;
        }
    }

    fn read_bits(&mut self, syst: &mut SYST) -> u16 {
        let mut data: u16 = 0;
        for _ in 0..16 {
            data <<= 1;
            board::set_fd6818_sck(self.gpioa, true);
            if board::read_shared_sda(self.gpioa) {
                data |= 1;
            }
            delay::us(syst, BIT_DELAY_US);
            board::set_fd6818_sck(self.gpioa, false);
            delay::us(syst, BIT_DELAY_US);
        }
        data
    }

    /// write 16bit reg
    fn write_reg(&mut self, syst: &mut SYST, addr: u8, value: u16) {
        board::set_fd6818_scn(self.gpioc, false);
        delay::us(syst, BIT_DELAY_US);
        self.write_bits(syst, addr & 0x7F);
        self.write_bits(syst, (value >> 8) as u8);
        self.write_bits(syst, value as u8);
        board::set_fd6818_scn(self.gpioc, true);
        delay::us(syst, BIT_DELAY_US);
        board::set_fd6818_sck(self.gpioa, false);
    }

    /// read 16bit reg
    fn read_reg(&mut self, syst: &mut SYST, addr: u8) -> u16 {
        board::set_fd6818_scn(self.gpioc, false);
        delay::us(syst, BIT_DELAY_US);
        self.write_bits(syst, addr | 0x80);
        board::set_fd6818_sck(self.gpioa, false);
        delay::us(syst, BIT_DELAY_US);

        board::set_shared_sda_input(self.gpioa);
        delay::us(syst, BIT_DELAY_US);
        let data = self.read_bits(syst);
        board::set_shared_sda_output(self.gpioa);

        board::set_fd6818_scn(self.gpioc, true);
        delay::us(syst, BIT_DELAY_US);
        board::set_shared_sda(self.gpioa, false);
        board::set_fd6818_sck(self.gpioa, false);

        data
    }

    pub fn chip_id(&mut self, syst: &mut SYST) -> u16 {
        self.read_reg(syst, REG_SOFT_RESET)
    }
}

