//! Status line, flags, battery, DTMF entry, RX status text and the signal meter.

use super::*;

pub(super) fn draw_overlay<D>(lcd: &mut D, label: &str, color: Rgb565)
where
    D: DrawTarget<Color = Rgb565>,
{
    let w = label.len() as i32 * SMALL_W + 16;
    let x = (SCREEN_W - w) / 2;
    let y = SCREEN_H / 2 - 12;
    fill(lcd, x, y, w, 24, theme::t().card);
    icons::draw_outline(lcd, Point::new(x, y), Size::new(w as u32, 24), color);
    bold(lcd, label, &FONT_6X10, x + 8, y + 7, color);
}

// ---- status bar ----

pub(super) fn draw_flags<D>(lcd: &mut D, app: &mut app::App)
where
    D: DrawTarget<Color = Rgb565>,
{
    let t = theme::t();
    paint(lcd, app, 0, 0, FLAGS_W, STATUS_H, true);
    let mut x = pill(lcd, app.chan_mode_short(), &FONT_6X10, 2, 1, 12, t.accent, t.on_accent);

    if app.is_transmitting() {
        let secs = app.tx_elapsed_seconds();
        let mut buf: TextBuf<8> = TextBuf::new();
        num(&mut buf, secs / 60, 1);
        buf.write_str(":").ok();
        num(&mut buf, secs % 60, 2);
        x = bold(lcd, buf.as_str(), &FONT_6X10, x, 2, t.alert) + 4;
    } else {
        for (on, label, color) in [(app.power_save_active(), "PS", t.dim), (app.dual_standby_enabled(), "DW", t.accent)] {
            if on {
                x = pill(lcd, label, &FONT_5X8, x, 2, 10, color, t.card);
            }
        }
    }
    if app.vox_enabled() {
        x = pill(lcd, "VOX", &FONT_5X8, x, 2, 10, t.ok, t.card);
    }
    if app.is_key_locked() {
        icons::draw_padlock(lcd, x, 2, t.warn);
    }
}

pub(super) fn draw_battery<D>(lcd: &mut D, app: &mut app::App, last: &mut Option<(u8, u16)>, force: bool)
where
    D: DrawTarget<Color = Rgb565>,
{
    let state = (app.battery_bars(), app.battery_voltage_cv());
    if !force && *last == Some(state) {
        return;
    }
    *last = Some(state);
    let (bars, cv) = state;
    let t = theme::t();
    paint(lcd, app, FLAGS_W, 0, SCREEN_W - FLAGS_W, STATUS_H, true);
    let icon_x = SCREEN_W - 3 - icons::BATTERY_W;
    let mut volts: TextBuf<8> = TextBuf::new();
    num(&mut volts, cv as u32 / 100, 1);
    volts.write_str(".").ok();
    num(&mut volts, cv as u32 / 10 % 10, 1);
    volts.write_str("V").ok();
    bold_right(lcd, volts.as_str(), &FONT_6X10, icon_x - 3, 2, t.text);
    let charge = match bars {
        0 | 1 => t.alert,
        2 => t.warn,
        _ => t.ok,
    };
    icons::draw_battery(lcd, icon_x, 2, bars, t.dim, charge);
}

pub(super) fn draw_dtmf<D>(lcd: &mut D, app: &app::App, x: i32, y: i32)
where
    D: DrawTarget<Color = Rgb565>,
{
    let mut buf: TextBuf<17> = TextBuf::new();
    buf.write_str(">").ok();
    for pos in 0..app.dtmf_dial_capacity() {
        if pos < app.dtmf_dial_len() {
            buf.write_char(dtmf_char(app.dtmf_dial_digit(pos))).ok();
        } else {
            buf.write_str("-").ok();
        }
    }
    bold(lcd, buf.as_str(), &FONT_6X10, x, y, theme::t().warn);
}

pub(super) fn draw_rx_status<D>(
    lcd: &mut D,
    app: &mut app::App,
    snap: &Snapshot,
    i: usize,
    last: &mut Option<RxStatusText>,
    force: bool,
) where
    D: DrawTarget<Color = Rgb565>,
{
    let is_master = i == app.master_index();
    let kind = if app.is_transmitting() && is_master {
        RxStatusText::Tx
    } else if i == app.watching_index() && (app.is_monitor() || app.rssi_open()) {
        if app.rx_blink_on() {
            RxStatusText::Rx
        } else {
            RxStatusText::None
        }
    } else if app.last_signal_side() == Some(i) {
        RxStatusText::LastSignal
    } else {
        RxStatusText::None
    };
    if !force && *last == Some(kind) {
        return;
    }
    *last = Some(kind);

    let t = theme::t();
    let (top, _) = card_area(snap, i);
    let (y, h) = if snap.dual_standby { (top + 2, 13) } else { (top + 6, 14) };
    paint(lcd, app, BADGE_X, y, BADGE_W, h, true);
    let (label, bg, fg) = match kind {
        RxStatusText::Tx => ("TX", t.alert, t.text),
        RxStatusText::Rx => ("RX", t.ok, t.card),
        RxStatusText::LastSignal => (">>", t.card_hi, t.warn),
        RxStatusText::None => return,
    };
    pill(lcd, label, &FONT_6X10, BADGE_X + 2, y, h, bg, fg);
}

pub(super) fn tone_mode_label(tx: SubAudio, rx: SubAudio) -> &'static str {
    match (tx, rx) {
        (SubAudio::None, SubAudio::None) => "",
        (SubAudio::Ctcss(_), SubAudio::None) => "TONE",
        (SubAudio::Ctcss(t), SubAudio::Ctcss(r)) if t == r => "TSQL",
        (SubAudio::Dcs { code: tc, inverted: ti }, SubAudio::Dcs { code: rc, inverted: ri })
            if tc == rc && ti == ri =>
        {
            "DCS"
        }
        (SubAudio::None, SubAudio::Dcs { .. }) => "DCS-R",
        (SubAudio::None, SubAudio::Ctcss(_)) => "TSQL-R",
        _ => "CROSS",
    }
}

pub(super) fn dtmf_char(v: u8) -> char {
    match v {
        0..=9 => (b'0' + v) as char,
        10..=13 => (b'A' + (v - 10)) as char,
        14 => '*',
        15 => '#',
        _ => '?',
    }
}

pub(super) fn meter_state(app: &app::App) -> MeterState {
    if app.is_transmitting() {
        return MeterState {
            tx: true,
            level: ((app.mic_level() as u16 * S_SEGS as u16 + 127) / 255).min(S_SEGS as u16) as u8,
            live: true,
            dbm: None,
            s_number: 0,
            over_s9: 0,
            side: app.master_index() as u8,
        };
    }
    if app.audio_open() {
        MeterState {
            tx: false,
            level: app.s_meter_level(),
            live: true,
            dbm: Some(app.rssi_dbm()),
            s_number: app.s_meter_s_number(),
            over_s9: app.s_meter_over_s9_dbm(),
            side: app.watching_index() as u8,
        }
    } else {
        match app.last_signal_peak() {
            Some((side, dbm)) => MeterState {
                tx: false,
                level: app::s_meter_level_of(dbm),
                live: false,
                dbm: Some(dbm),
                s_number: 0,
                over_s9: 0,
                side: side as u8,
            },
            None => MeterState {
                tx: false,
                level: 0,
                live: false,
                dbm: None,
                s_number: 0,
                over_s9: 0,
                side: app.master_index() as u8,
            },
        }
    }
}

pub(super) fn draw_meter<D>(lcd: &mut D, app: &mut app::App, snap: &Snapshot, last: &mut Option<MeterState>, force: bool)
where
    D: DrawTarget<Color = Rgb565>,
{
    let state = meter_state(app);
    if !force && *last == Some(state) {
        return;
    }
    *last = Some(state);
    let t = theme::t();
    let seg_color = |i: u8| {
        if state.tx || i >= 11 {
            t.alert
        } else if i >= 8 {
            t.warn
        } else {
            t.ok
        }
    };

    if snap.dual_standby {
        // A thin bar along the bottom of each card, lit on the active side.
        for side in 0..2usize {
            let (top, h) = card_area(snap, side);
            let lit = if side == state.side as usize && (state.live || state.tx) { state.level } else { 0 };
            for i in 0..S_SEGS {
                fill(lcd, CARD_X + 6 + i as i32 * 10, top + h - 5, 8, 3, if i < lit { seg_color(i) } else { t.card_hi });
            }
        }
        return;
    }

    paint(lcd, app, CARD_X, METER_Y, CARD_W, METER_H, true);
    let mut x = CARD_X + 4;
    if state.tx {
        x = bold(lcd, "MIC", &FONT_6X10, x, METER_Y + 2, t.alert) + 4;
    }
    let lit = if state.live { state.level } else { 0 };
    for i in 0..S_SEGS {
        let h = 4 + i as i32 * 6 / 13;
        let color = if i < lit || (!state.live && i + 1 == state.level) { seg_color(i) } else { t.card_hi };
        fill(lcd, x + i as i32 * 7, METER_Y + 12 - h, 5, h, color);
    }
    let mut line: TextBuf<12> = TextBuf::new();
    match state.dbm {
        Some(_) if state.live && state.over_s9 > 0 => {
            line.write_str("S9+").ok();
            num(&mut line, state.over_s9 as u32, 1);
        }
        Some(_) if state.live => {
            line.write_str("S").ok();
            num(&mut line, state.s_number as u32, 1);
        }
        Some(dbm) => {
            line.write_str("-").ok();
            num(&mut line, dbm.unsigned_abs(), 1);
            line.write_str("dBm").ok();
        }
        None => {}
    }
    bold_right(lcd, line.as_str(), &FONT_6X10, CARD_X + CARD_W - 3, METER_Y + 2, if state.live { t.text } else { t.dim });
}
