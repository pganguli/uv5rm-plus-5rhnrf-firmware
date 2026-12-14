//! Standby-screen drawing helpers: fills, bold/pill text, scaled frequency digits, card areas.

use super::*;

// ---- drawing primitives ----

pub(super) fn fill<D>(lcd: &mut D, x: i32, y: i32, w: i32, h: i32, color: Rgb565)
where
    D: DrawTarget<Color = Rgb565>,
{
    if w <= 0 || h <= 0 {
        return;
    }
    Rectangle::new(Point::new(x, y), Size::new(w as u32, h as u32))
        .into_styled(PrimitiveStyle::with_fill(color))
        .draw(lcd)
        .ok();
}

/// Card (`card` true) or open-screen backing for a rectangle.
#[inline(never)]
pub(super) fn paint<D>(lcd: &mut D, app: &mut app::App, x: i32, y: i32, w: i32, h: i32, card: bool)
where
    D: DrawTarget<Color = Rgb565>,
{
    let t = theme::t();
    backdrop::paint_background(
        lcd,
        &mut |a, b| app.storage_mut().read_raw(a, b),
        unsafe { BG_PRESENT },
        x,
        y,
        w,
        h,
        card,
        if card { t.card } else { t.bg },
    );
}

/// Keep small text sharp and give large text extra weight.
#[inline(never)]
pub(super) fn bold<D>(lcd: &mut D, s: &str, font: &MonoFont, x: i32, y: i32, color: Rgb565) -> i32
where
    D: DrawTarget<Color = Rgb565>,
{
    let style = MonoTextStyle::new(font, color);
    if font.character_size.width >= 9 {
        Text::with_baseline(s, Point::new(x + 1, y), style, Baseline::Top)
            .draw(lcd)
            .ok();
    }
    Text::with_baseline(s, Point::new(x, y), style, Baseline::Top)
        .draw(lcd)
        .ok();
    x + s.len() as i32 * font.character_size.width as i32
}

pub(super) fn bold_right<D>(lcd: &mut D, s: &str, font: &MonoFont, right: i32, y: i32, color: Rgb565)
where
    D: DrawTarget<Color = Rgb565>,
{
    bold(lcd, s, font, right - s.len() as i32 * font.character_size.width as i32, y, color);
}

/// A filled box with clipped corners and `s` inside; returns the x after it.
#[inline(never)]
pub(super) fn pill<D>(lcd: &mut D, s: &str, font: &MonoFont, x: i32, y: i32, h: i32, bg: Rgb565, fg: Rgb565) -> i32
where
    D: DrawTarget<Color = Rgb565>,
{
    let w = s.len() as i32 * font.character_size.width as i32 + 7;
    fill(lcd, x + 1, y, w - 2, h, bg);
    fill(lcd, x, y + 1, w, h - 2, bg);
    bold(lcd, s, font, x + 3, y + (h - font.character_size.height as i32) / 2 + 1, fg);
    x + w + 3
}

#[inline(never)]
pub(super) fn draw_scaled_text<D: DrawTarget<Color = Rgb565>>(lcd: &mut D, text: &str, x: i32, y: i32, color: Rgb565) {
    let mut scaled = ScaledFrequency { lcd, x, y };
    Text::with_baseline(text, Point::zero(), MonoTextStyle::new(&FONT_9X18, color), Baseline::Top)
        .draw(&mut scaled).ok();
}

/// Draw the six main frequency digits and the two smaller precision digits.
pub(super) fn seg_freq<D>(
    lcd: &mut D,
    t: &Theme,
    hz: u32,
    y: i32,
    _big: bool,
    color: Rgb565,
    typed: Option<&app::App>,
) where
    D: DrawTarget<Color = Rgb565>,
{
    let mhz = hz / 1_000_000;
    let khz = hz / 1000 % 1000;
    let digits = [mhz / 100, mhz / 10 % 10, mhz % 10, khz / 100, khz / 10 % 10, khz % 10];
    let mut shown = [b' '; 7];
    shown[3] = b'.';
    for (pos, &digit) in digits.iter().enumerate() {
        let at = pos + usize::from(pos >= 3);
        shown[at] = match typed {
            Some(app) if pos < app.freq_input_len() => b'0' + app.freq_input_digit(pos),
            Some(_) => b'-',
            None if pos == 0 && digit == 0 => b' ',
            None => b'0' + digit as u8,
        };
    }
    let text = core::str::from_utf8(&shown).unwrap_or("");
    let x = CARD_X + CARD_W - 3 - 7 * 18 - 2 * SMALL_W;
    draw_scaled_text(lcd, text, x, y, if typed.is_some() { t.warn } else { color });
    if typed.is_none() {
        let mut tail: TextBuf<4> = TextBuf::new();
        num(&mut tail, hz / 10 % 100, 2);
        bold(lcd, tail.as_str(), &FONT_6X10, x + 7 * 18, y + 17, t.text);
    }
}

// ---- layout ----

/// Top and height of side `i`'s card.
pub(super) fn card_area(snap: &Snapshot, i: usize) -> (i32, i32) {
    if snap.dual_standby {
        (if i == 0 { MAIN_TOP } else { DUAL_TOP1 }, DUAL_H - 2)
    } else {
        (MAIN_TOP, MAIN_H)
    }
}

/// Whether side `i` gets a card (always with dual watch; else only the master).
pub(super) fn has_card(snap: &Snapshot, i: usize) -> bool {
    snap.dual_standby || i == snap.master_index
}

// ---- cards ----

pub(super) fn draw_edge<D>(lcd: &mut D, app: &mut app::App, snap: &Snapshot, i: usize)
where
    D: DrawTarget<Color = Rgb565>,
{
    let (top, h) = card_area(snap, i);
    let t = theme::t();
    if i != snap.master_index {
        paint(lcd, app, CARD_X, top, EDGE_W, h, true);
    } else {
        fill(lcd, CARD_X, top, EDGE_W, h, if snap.is_transmitting { t.alert } else { t.accent });
    }
}
