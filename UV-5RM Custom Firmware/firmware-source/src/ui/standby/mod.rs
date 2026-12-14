//! Home screen. One big card for the side you transmit on (seven-segment
//! frequency, channel box, name, tags) with the other side on one line, or two
//! equal cards with dual watch on. Colours come from `theme`; cards are the
//! uploaded background at a quarter brightness, or plain when there is none.
//! Only what changed is redrawn each tick.

use crate::ui::rounded_font::FONT_9X18;
use super::backdrop;
use super::theme::{self, Theme};
use super::{freq_text, icons, num, TextBuf, SCREEN_H, SCREEN_W};
use crate::app::{self, ChannelDisplayMode};
use crate::device::radio::{Modulation, Power, SubAudio};
use core::fmt::Write as _;
use embedded_graphics::mono_font::{
    ascii::{FONT_5X8, FONT_6X10},
    MonoFont, MonoTextStyle,
};
use embedded_graphics::pixelcolor::Rgb565;
use embedded_graphics::prelude::*;
use embedded_graphics::primitives::{PrimitiveStyle, Rectangle};
use embedded_graphics::text::{Baseline, Text};

mod rows;
mod status;
mod widgets;
use rows::*;
use status::*;
use widgets::*;

const STATUS_H: i32 = 14;
const CARD_X: i32 = 2;
const CARD_W: i32 = SCREEN_W - 4;
const EDGE_W: i32 = 3;

// Single layout: the master's card, the meter, the other side's line.
const MAIN_TOP: i32 = 16;
const MAIN_H: i32 = 80;
const METER_Y: i32 = 98;
const METER_H: i32 = 14;
const OTHER_Y: i32 = 114;
const OTHER_H: i32 = SCREEN_H - OTHER_Y;

// Dual layout: two equal cards.
const DUAL_H: i32 = 55;
const DUAL_TOP1: i32 = SCREEN_H - DUAL_H;

const BADGE_X: i32 = SCREEN_W - 28;
const BADGE_W: i32 = 24;
const FLAGS_W: i32 = 96;

const SMALL_W: i32 = FONT_6X10.character_size.width as i32;

static mut BG_PRESENT: bool = false;

#[derive(Clone, Copy, PartialEq)]
pub(super) struct Snapshot {
    is_transmitting: bool,
    power_save: bool,
    dual_standby: bool,
    vox: bool,
    key_locked: bool,
    master_index: usize,
    dtmf_dial_active: bool,
    dtmf_dial_len: usize,
    channel_input_len: usize,
    freq_input_len: usize,
    tx_prohibited: bool,
    no_channels_notice: bool,
    sides: [SideSnapshot; 2],
}

pub(super) struct Cache {
    structural: Option<Snapshot>,
    battery: Option<(u8, u16)>,
    rx_status: [Option<RxStatusText>; 2],
    tx_elapsed: Option<u32>,
    meter: Option<MeterState>,
}

impl Cache {
    pub fn new() -> Self {
        Cache {
            structural: None,
            battery: None,
            rx_status: [None, None],
            tx_elapsed: None,
            meter: None,
        }
    }
}

#[derive(Clone, Copy, PartialEq)]
enum RxStatusText {
    None,
    Rx,
    Tx,
    LastSignal,
}

#[derive(Clone, Copy, PartialEq)]
struct MeterState {
    tx: bool,
    level: u8,
    live: bool,
    dbm: Option<i32>,
    s_number: u8,
    over_s9: i32,
    side: u8,
}

#[derive(Clone, Copy, PartialEq)]
struct SideSnapshot {
    freq_hz: u32,
    is_channel_mode: bool,
    channel_num: u16,
    modulation: Modulation,
    power: Power,
    subaudio_tx: SubAudio,
    subaudio_rx: SubAudio,
    offset_hz: u32,
    freq_dir: u8,
    wide_band: bool,
    reversed: bool,
}

impl Snapshot {
    fn overlay_active(&self) -> bool {
        self.tx_prohibited || self.no_channels_notice
    }

    fn flags(&self) -> (bool, bool, bool, bool) {
        (self.is_transmitting, self.power_save, self.vox, self.key_locked)
    }

    fn capture(app: &app::App) -> Self {
        let is_transmitting = app.is_transmitting();
        let master_index = app.master_index();
        let side = |i: usize| -> SideSnapshot {
            SideSnapshot {
                freq_hz: shown_freq(app, i),
                is_channel_mode: app.side_is_channel_mode(i),
                channel_num: app.side_channel_num(i),
                modulation: app.side_modulation(i),
                power: app.side_power(i),
                subaudio_tx: app.side_subaudio_tx(i),
                subaudio_rx: app.side_subaudio_rx(i),
                offset_hz: app.side_offset_hz(i),
                freq_dir: app.side_freq_dir(i),
                wide_band: app.side_wide_band(i),
                reversed: app.side_reversed(i),
            }
        };
        Snapshot {
            is_transmitting,
            power_save: app.power_save_active(),
            dual_standby: app.dual_standby_enabled(),
            vox: app.vox_enabled(),
            key_locked: app.is_key_locked(),
            master_index,
            dtmf_dial_active: app.dtmf_dial_active(),
            dtmf_dial_len: app.dtmf_dial_len(),
            channel_input_len: app.channel_input_len(),
            freq_input_len: app.freq_input_len(),
            tx_prohibited: app.tx_prohibited(),
            no_channels_notice: app.no_channels_notice(),
            sides: [side(0), side(1)],
        }
    }
}

/// Draws the radio's existing font at twice its width and one-and-a-half
/// times its height. This retains the letter shapes while using the space
/// available in the frequency row.
struct ScaledFrequency<'a, D> {
    lcd: &'a mut D,
    x: i32,
    y: i32,
}

impl<D: DrawTarget<Color = Rgb565>> OriginDimensions for ScaledFrequency<'_, D> {
    fn size(&self) -> Size {
        Size::new(80, 21)
    }
}

impl<D: DrawTarget<Color = Rgb565>> DrawTarget for ScaledFrequency<'_, D> {
    type Color = Rgb565;
    type Error = D::Error;

    fn draw_iter<I>(&mut self, pixels: I) -> Result<(), Self::Error>
    where
        I: IntoIterator<Item = Pixel<Rgb565>>,
    {
        for Pixel(point, color) in pixels {
            let y = point.y * 3 / 2;
            let next_y = (point.y + 1) * 3 / 2;
            self.lcd.fill_solid(
                &Rectangle::new(
                    Point::new(self.x + point.x * 2, self.y + y),
                    Size::new(3, (next_y - y) as u32),
                ),
                color,
            )?;
        }
        Ok(())
    }
}

fn full_redraw<D>(lcd: &mut D, app: &mut app::App, snap: &Snapshot)
where
    D: DrawTarget<Color = Rgb565>,
{
    unsafe {
        BG_PRESENT = backdrop::background_present(&mut |a, b| app.storage_mut().read_raw(a, b));
    }
    paint(lcd, app, 0, 0, SCREEN_W, SCREEN_H, false);
    paint(lcd, app, 0, 0, SCREEN_W, STATUS_H, true);
    draw_flags(lcd, app);

    for i in 0..2 {
        if has_card(snap, i) {
            let (top, h) = card_area(snap, i);
            paint(lcd, app, CARD_X, top, CARD_W, h, true);
            draw_edge(lcd, app, snap, i);
            draw_row1(lcd, app, snap, i);
            draw_row2(lcd, app, snap, i);
            if !snap.dual_standby {
                draw_row3(lcd, app, i);
            }
        } else {
            draw_other(lcd, app, i);
        }
    }

    if app.tx_prohibited() {
        draw_overlay(lcd, "TX PROHIBITED", theme::t().alert);
    } else if app.no_channels_notice() {
        draw_overlay(lcd, "NO CHANNELS", theme::t().warn);
    }
}

pub fn draw_standby<D>(lcd: &mut D, app: &mut app::App, cache: &mut Cache)
where
    D: DrawTarget<Color = Rgb565>,
{
    let snap = Snapshot::capture(app);

    let overlay_active = snap.overlay_active();
    let full = match cache.structural.as_ref() {
        None => true,
        Some(p) => {
            p.overlay_active() != overlay_active
                || (overlay_active
                    && (p.tx_prohibited, p.no_channels_notice)
                        != (snap.tx_prohibited, snap.no_channels_notice))
                || p.dual_standby != snap.dual_standby
                || p.master_index != snap.master_index
        }
    };

    if full {
        full_redraw(lcd, app, &snap);
        cache.tx_elapsed = None;
    } else if !overlay_active {
        let prev = cache.structural.unwrap();
        let tx_changed = prev.is_transmitting != snap.is_transmitting;

        if prev.flags() != snap.flags() {
            draw_flags(lcd, app);
        }
        if snap.is_transmitting {
            let secs = app.tx_elapsed_seconds();
            if cache.tx_elapsed != Some(secs) {
                cache.tx_elapsed = Some(secs);
                draw_flags(lcd, app);
            }
        } else {
            cache.tx_elapsed = None;
        }

        for i in 0..2usize {
            let p = &prev.sides[i];
            let s = &snap.sides[i];
            let is_master = i == snap.master_index;
            let channel_changed = (p.is_channel_mode, p.channel_num) != (s.is_channel_mode, s.channel_num);
            let dtmf_changed = prev.dtmf_dial_active != snap.dtmf_dial_active
                || (snap.dtmf_dial_active && prev.dtmf_dial_len != snap.dtmf_dial_len);

            if !has_card(&snap, i) {
                if channel_changed || p.freq_hz != s.freq_hz || dtmf_changed {
                    draw_other(lcd, app, i);
                }
                continue;
            }
            if is_master && tx_changed {
                draw_edge(lcd, app, &snap, i);
            }
            let input_changed = if is_master {
                (prev.channel_input_len, prev.freq_input_len) != (snap.channel_input_len, snap.freq_input_len)
            } else {
                dtmf_changed
            };
            if input_changed || channel_changed || p.freq_hz != s.freq_hz {
                draw_row1(lcd, app, &snap, i);
                draw_row2(lcd, app, &snap, i);
            }
            if !snap.dual_standby
                && (p.modulation, p.power, p.subaudio_tx, p.subaudio_rx, p.offset_hz, p.freq_dir, p.wide_band, p.reversed)
                    != (s.modulation, s.power, s.subaudio_tx, s.subaudio_rx, s.offset_hz, s.freq_dir, s.wide_band, s.reversed)
            {
                draw_row3(lcd, app, i);
            }
        }
    }
    // else: an unchanged overlay, already painted.

    cache.structural = Some(snap);

    draw_battery(lcd, app, &mut cache.battery, full);
    for i in 0..2usize {
        if has_card(&snap, i) {
            draw_rx_status(lcd, app, &snap, i, &mut cache.rx_status[i], full);
        }
    }
    if !overlay_active {
        draw_meter(lcd, app, &snap, &mut cache.meter, full);
    }
}

/// The frequency in big segments across the screen, for the scan screen.
pub(super) fn draw_big_freq<D>(lcd: &mut D, hz: u32, y: i32)
where
    D: DrawTarget<Color = Rgb565>,
{
    let t = theme::t();
    seg_freq(lcd, t, hz, y, true, t.text, None);
}

// ---- meter ----

const S_SEGS: u8 = 14;

