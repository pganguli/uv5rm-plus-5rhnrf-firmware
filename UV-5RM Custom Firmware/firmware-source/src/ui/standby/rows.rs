//! The frequency/channel rows of the main card and the other side's summary.

use super::*;

/// The frequency a side shows: its TX frequency while transmitting on it.
pub(super) fn shown_freq(app: &app::App, i: usize) -> u32 {
    if app.is_transmitting() && i == app.master_index() {
        app.side_tx_freq_hz(i)
    } else {
        app.side_freq_hz(i)
    }
}

/// Channel box, then the name (or the frequency in Name display mode).
pub(super) fn draw_row1<D>(lcd: &mut D, app: &mut app::App, snap: &Snapshot, i: usize)
where
    D: DrawTarget<Color = Rgb565>,
{
    let t = theme::t();
    let (top, _) = card_area(snap, i);
    let big = !snap.dual_standby;
    let is_master = i == snap.master_index;
    let (y, h, font) = if big { (top + 3, 20, &FONT_9X18) } else { (top + 2, 13, &FONT_6X10) };
    let mut x = CARD_X + EDGE_W + 3;
    paint(lcd, app, x, y, BADGE_X - x, h, true);

    if !big {
        x = bold(lcd, if i == 0 { "A" } else { "B" }, &FONT_6X10, x, y + 2, if is_master { t.accent } else { t.dim }) + 2;
    }

    // The channel box: memory number, input in progress, or VFO.
    let mut label: TextBuf<4> = TextBuf::new();
    let mut label_color = if is_master { t.accent } else { t.dim };
    if is_master && app.channel_input_len() > 0 {
        let len = app.channel_input_len();
        for pos in 0..3usize {
            if pos + len < 3 {
                label.write_str("-").ok();
            } else {
                num(&mut label, app.freq_input_digit(pos + len - 3) as u32, 1);
            }
        }
        label_color = t.warn;
    } else if app.side_is_channel_mode(i) {
        num(&mut label, app.side_channel_num(i) as u32 + 1, 3);
    } else {
        label.write_str("VFO").ok();
    }
    x = bold(lcd, label.as_str(), &FONT_6X10, x, y + if big { 5 } else { 2 }, label_color) + 8;

    if !is_master && app.dtmf_dial_active() {
        return;
    }
    let name = app.side_name_str(i);
    if app.channel_display_mode() == ChannelDisplayMode::Name && app.side_is_channel_mode(i) && !name.is_empty() {
        let mut freq: TextBuf<12> = TextBuf::new();
        freq_text(&mut freq, shown_freq(app, i), 5);
        bold(lcd, freq.as_str(), &FONT_6X10, x, y + if big { 5 } else { 2 }, t.text);
    } else if app.channel_display_mode() != ChannelDisplayMode::Name && app.side_is_channel_mode(i) && !name.is_empty() {
        let room = ((BADGE_X - x - 2) / font.character_size.width as i32).max(0) as usize;
        let shown = &name[..name.len().min(room)];
        bold(lcd, shown, font, x, y + if big { 1 } else { 2 }, t.text);
    }
}

/// The frequency in segments, DTMF dialling, or a channel name in Name mode.
pub(super) fn draw_row2<D>(lcd: &mut D, app: &mut app::App, snap: &Snapshot, i: usize)
where
    D: DrawTarget<Color = Rgb565>,
{
    let t = theme::t();
    let (top, _) = card_area(snap, i);
    let big = !snap.dual_standby;
    let (y, h) = if big { (top + 26, 32) } else { (top + 18, 28) };
    paint(lcd, app, CARD_X + EDGE_W, y, CARD_W - EDGE_W, h, true);
    let is_master = i == snap.master_index;
    let color = if is_master || snap.dual_standby { t.text } else { t.dim };

    if is_master && app.freq_input_len() > 0 {
        seg_freq(lcd, t, 0, y + 1, big, color, Some(app));
        return;
    }
    if !is_master && app.dtmf_dial_active() {
        draw_dtmf(lcd, app, CARD_X + EDGE_W + 4, y + 8);
        return;
    }
    let name = app.side_name_str(i);
    if app.channel_display_mode() == ChannelDisplayMode::Name && app.side_is_channel_mode(i) && !name.is_empty() {
        if name.len() <= 8 {
            draw_scaled_text(lcd, name, CARD_X + EDGE_W + 4, y + 1, color);
        } else {
            let shown = &name[..name.len().min(16)];
            bold(lcd, shown, &FONT_9X18, CARD_X + EDGE_W + 4, y + 6, color);
        }
        return;
    }
    seg_freq(lcd, t, shown_freq(app, i), y + 1, big, color, None);
}

/// Tags: mode, power, tone, shift, bandwidth, reverse.
pub(super) fn draw_row3<D>(lcd: &mut D, app: &mut app::App, i: usize)
where
    D: DrawTarget<Color = Rgb565>,
{
    let t = theme::t();
    let y = MAIN_TOP + 62;
    let mut x = CARD_X + EDGE_W + 4;
    paint(lcd, app, x, y, CARD_W - EDGE_W - 4, 14, true);

    let modulation = match app.side_modulation(i) {
        Modulation::Fm => "FM",
        Modulation::Am => "AM",
        Modulation::Usb => "USB",
    };
    let power = match app.side_power(i) {
        Power::Low => "LOW",
        Power::Mid => "MID",
        Power::High => "HIGH",
    };
    let mut shift: TextBuf<8> = TextBuf::new();
    let offset = app.side_offset_hz(i);
    if offset != 0 {
        let sign = match app.side_freq_dir(i) {
            1 => "+",
            2 => "-",
            _ => "",
        };
        if !sign.is_empty() {
            shift.write_str(sign).ok();
            num(&mut shift, offset / 1000, 1);
            shift.write_str("K").ok();
        }
    }
    let tags = [
        (modulation, t.text),
        (power, t.text),
        (tone_mode_label(app.side_subaudio_tx(i), app.side_subaudio_rx(i)), t.accent),
        (shift.as_str(), t.accent),
        (if app.side_wide_band(i) { "" } else { "NAR" }, t.text),
        (if app.side_reversed(i) { "R" } else { "" }, t.alert),
    ];
    for (label, color) in tags {
        if label.is_empty() || x + label.len() as i32 * SMALL_W + 7 > CARD_X + CARD_W {
            continue;
        }
        x = bold(lcd, label, &FONT_6X10, x, y + 2, color) + 6;
    }
}

/// Single layout: the side you're not on, as one line under the meter.
pub(super) fn draw_other<D>(lcd: &mut D, app: &mut app::App, i: usize)
where
    D: DrawTarget<Color = Rgb565>,
{
    let t = theme::t();
    paint(lcd, app, CARD_X, OTHER_Y, CARD_W, OTHER_H, true);
    let y = OTHER_Y + 2;
    let mut x = bold(lcd, if i == 0 { "A" } else { "B" }, &FONT_6X10, CARD_X + 4, y, t.dim) + 5;
    if app.dtmf_dial_active() {
        draw_dtmf(lcd, app, x, y);
        return;
    }
    let mut label: TextBuf<6> = TextBuf::new();
    if app.side_is_channel_mode(i) {
        label.write_str("M").ok();
        num(&mut label, app.side_channel_num(i) as u32 + 1, 3);
    } else {
        label.write_str("VFO").ok();
    }
    x = bold(lcd, label.as_str(), &FONT_6X10, x, y, t.dim) + 5;
    let name = app.side_name_str(i);
    if app.side_is_channel_mode(i) && !name.is_empty() {
        bold(lcd, &name[..name.len().min(7)], &FONT_6X10, x, y, t.dim);
    }
    let hz = app.side_freq_hz(i);
    let mut f: TextBuf<12> = TextBuf::new();
    freq_text(&mut f, hz, 5);
    bold_right(lcd, f.as_str(), &FONT_6X10, CARD_X + CARD_W - 3, y, t.dim);
}
