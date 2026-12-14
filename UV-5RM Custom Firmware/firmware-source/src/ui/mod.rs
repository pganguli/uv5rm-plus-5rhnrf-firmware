//! Screen drawing entry point: picks the screen for the current mode and redraws what changed.

pub(crate) mod boot;
pub(crate) mod cps;
mod backdrop;
mod icons;
mod launcher;
mod list;
mod modes;
pub(crate) mod rounded_font;
mod scan;
mod standby;
pub(crate) mod theme;

pub(crate) use list::{draw_list, Cache, ListSource};

use crate::app;
use crate::device::display::Display;
use cortex_m::peripheral::SYST;

pub(crate) const SCREEN_W: i32 = crate::drivers::st7735::WIDTH as i32;
pub(crate) const SCREEN_H: i32 = crate::drivers::st7735::HEIGHT as i32;



#[derive(Clone, Copy, PartialEq)]
pub struct TextBuf<const N: usize> {
    buf: [u8; N],
    len: usize,
}

impl<const N: usize> TextBuf<N> {
    pub fn new() -> Self {
        TextBuf {
            buf: [0; N],
            len: 0,
        }
    }

    pub fn as_str(&self) -> &str {
        core::str::from_utf8(&self.buf[..self.len]).unwrap_or("")
    }
}

impl<const N: usize> core::fmt::Write for TextBuf<N> {
    fn write_str(&mut self, s: &str) -> core::fmt::Result {
        let bytes = s.as_bytes();
        let space = N - self.len;
        let n = bytes.len().min(space);
        self.buf[self.len..self.len + n].copy_from_slice(&bytes[..n]);
        self.len += n;
        Ok(())
    }
}

/// `v` in decimal, zero-padded to `width`. Much smaller than `write!`.
#[inline(never)]
pub(crate) fn num(w: &mut dyn core::fmt::Write, mut v: u32, width: usize) {
    let mut d = [b'0'; 10];
    let mut n = 0;
    while v > 0 || n < width.max(1) {
        d[9 - n] = b'0' + (v % 10) as u8;
        v /= 10;
        n += 1;
    }
    w.write_str(unsafe { core::str::from_utf8_unchecked(&d[10 - n..]) }).ok();
}

/// `MHz.` then `digits` (1..=5) of the fraction, e.g. 146.52000.
pub(crate) fn freq_text(w: &mut dyn core::fmt::Write, hz: u32, digits: usize) {
    num(w, hz / 1_000_000, 1);
    w.write_str(".").ok();
    num(w, hz % 1_000_000 / [100_000, 10_000, 1000, 100, 10][digits - 1], digits);
}

pub struct UiState {
    last_mode: Option<app::Mode>,
    standby: standby::Cache,
    list: list::Cache,
    scan: scan::Cache,
    range: modes::RangeCache,
}

impl UiState {
    pub fn new() -> Self {
        UiState {
            last_mode: None,
            standby: standby::Cache::new(),
            list: list::Cache::new(),
            scan: scan::Cache::new(),
            range: modes::RangeCache::new(),
        }
    }
}


#[inline(never)]
pub fn draw(
    display: &mut Display<'_>,
    app: &mut app::App<'_>,
    state: &mut UiState,
    syst: &mut SYST,
) {
    let lcd = display.as_draw_target();
    let mode = app.mode();
    // A new theme repaints everything, like a mode change does.
    if theme::set(app.settings().theme) || state.last_mode != Some(mode) {
        state.standby = standby::Cache::new();
        state.list = list::Cache::new();
        state.scan = scan::Cache::new();
        state.range = modes::RangeCache::new();
    }
    state.last_mode = Some(mode);
    match mode {
        app::Mode::AppMenu => {
            launcher::draw_app_menu(lcd, app, &mut state.list)
        }
        app::Mode::Scan => scan::draw_scan(lcd, app, &mut state.scan),
        app::Mode::ModeMenu => {
            modes::draw_menu(lcd, app, &mut state.list)
        }
        app::Mode::RangeInput => {
            modes::draw_range(lcd, app, &mut state.range)
        }
        app::Mode::External(_) => app::overlay::draw(lcd, app, syst),
        _ => standby::draw_standby(lcd, app, &mut state.standby),
    };
}
