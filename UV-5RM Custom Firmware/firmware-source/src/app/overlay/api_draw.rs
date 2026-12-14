//! App API: drawing, text, lists, number/frequency formatting, backlight hold.

use super::*;

#[inline(never)]
pub(super) extern "C" fn api_fill_rect(x: i16, y: i16, w: u16, h: u16, rgb565: u16) {
    let lcd_ptr = ctx().lcd;
    if lcd_ptr.is_null() {
        return;
    }
    let lcd = unsafe { &mut *lcd_ptr };
    let color = Rgb565::from(RawU16::new(rgb565));
    Rectangle::new(
        Point::new(x as i32, y as i32),
        Size::new(w as u32, h as u32),
    )
    .into_styled(PrimitiveStyle::with_fill(color))
    .draw(lcd)
    .ok();
}

#[inline(never)]
pub(super) extern "C" fn api_blit(x: i16, y: i16, w: u16, h: u16, px: *const u16) {
    let lcd_ptr = ctx().lcd;
    if lcd_ptr.is_null() || px.is_null() {
        return;
    }
    let lcd = unsafe { &mut *lcd_ptr };
    let n = w as usize * h as usize;
    let pixels = unsafe { core::slice::from_raw_parts(px, n) };
    let area = Rectangle::new(
        Point::new(x as i32, y as i32),
        Size::new(w as u32, h as u32),
    );
    lcd.fill_contiguous(
        &area,
        pixels.iter().map(|&raw| Rgb565::from(RawU16::new(raw))),
    )
    .ok();
}

#[inline(never)]
pub(super) extern "C" fn api_draw_line(x0: i16, y0: i16, x1: i16, y1: i16, rgb565: u16) {
    let lcd_ptr = ctx().lcd;
    if lcd_ptr.is_null() {
        return;
    }
    let lcd = unsafe { &mut *lcd_ptr };
    let color = Rgb565::from(RawU16::new(rgb565));
    Line::new(
        Point::new(x0 as i32, y0 as i32),
        Point::new(x1 as i32, y1 as i32),
    )
    .into_styled(PrimitiveStyle::with_stroke(color, 1))
    .draw(lcd)
    .ok();
}

#[inline(never)]
pub(super) extern "C" fn api_draw_circle(
    x: i16,
    y: i16,
    r: u16,
    rgb565: u16,
    filled: bool,
) {
    let lcd_ptr = ctx().lcd;
    if lcd_ptr.is_null() {
        return;
    }
    let lcd = unsafe { &mut *lcd_ptr };
    let color = Rgb565::from(RawU16::new(rgb565));
    let style = if filled {
        PrimitiveStyle::with_fill(color)
    } else {
        PrimitiveStyle::with_stroke(color, 1)
    };

    let d = 2 * r as u32;
    Circle::new(Point::new(x as i32 - r as i32, y as i32 - r as i32), d)
        .into_styled(style)
        .draw(lcd)
        .ok();
}

pub(super) fn draw_text_with_font(
    lcd: &mut St7735<'_>,
    s: &str,
    x: i16,
    y: i16,
    font: &MonoFont<'_>,
    fg: Rgb565,
    bg: Rgb565,
) -> u16 {
    let style = MonoTextStyleBuilder::new()
        .font(font)
        .text_color(fg)
        .background_color(bg)
        .build();
    let baseline_y = y as i32 + font.baseline as i32;
    Text::new(s, Point::new(x as i32, baseline_y), style)
        .draw(lcd)
        .ok();
    (x as i32 + font.character_size.width as i32 * s.chars().count() as i32)
        as u16
}

#[inline(never)]
pub(super) extern "C" fn api_draw_text(
    x: i16,
    y: i16,
    text: *const u8,
    len: u16,
    fg: u16,
    bg: u16,
    font: u8,
) -> u16 {
    let lcd_ptr = ctx().lcd;
    if lcd_ptr.is_null() || text.is_null() {
        return x as u16;
    }
    let lcd = unsafe { &mut *lcd_ptr };
    let bytes = unsafe { core::slice::from_raw_parts(text, len as usize) };
    let s = core::str::from_utf8(bytes).unwrap_or("");
    let fg = Rgb565::from(RawU16::new(fg));
    let bg = Rgb565::from(RawU16::new(bg));
    match font {
        2 => draw_text_with_font(lcd, s, x, y, &FONT_9X18, fg, bg),
        1 => draw_text_with_font(lcd, s, x, y, &FONT_6X10, fg, bg),
        _ => draw_text_with_font(lcd, s, x, y, &FONT_5X8, fg, bg),
    }
}

#[inline(never)]
pub(super) extern "C" fn api_fmt_u32(v: u32, out: *mut u8) -> u16 {
    if out.is_null() {
        return 0;
    }
    let mut buf: crate::ui::TextBuf<10> = crate::ui::TextBuf::new();
    crate::ui::num(&mut buf, v, 1);
    let s = buf.as_str().as_bytes();
    unsafe { core::ptr::copy_nonoverlapping(s.as_ptr(), out, s.len()) };
    s.len() as u16
}

#[inline(never)]
pub(super) extern "C" fn api_fmt_freq(hz: u32, out: *mut u8) -> u16 {
    if out.is_null() {
        return 0;
    }
    let mut buf: crate::ui::TextBuf<16> = crate::ui::TextBuf::new();
    crate::ui::freq_text(&mut buf, hz, 5);
    let s = buf.as_str().as_bytes();
    unsafe { core::ptr::copy_nonoverlapping(s.as_ptr(), out, s.len()) };
    s.len() as u16
}

#[inline(never)]
pub(super) extern "C" fn api_draw_list(
    title: *const u8,
    title_len: u16,
    rows: *const ListRow,
    row_count: u16,
    window_start: u16,
    selected: u16,
    total: u16,
    show_arrows: bool,
) {
    let lcd_ptr = ctx().lcd;
    if lcd_ptr.is_null() {
        return;
    }
    let lcd = unsafe { &mut *lcd_ptr };

    // trunk to first 0
    let title_str = if title.is_null() {
        ""
    } else {
        let bytes =
            unsafe { core::slice::from_raw_parts(title, title_len as usize) };
        let end = bytes.iter().position(|&b| b == 0).unwrap_or(bytes.len());
        core::str::from_utf8(&bytes[..end]).unwrap_or("")
    };
    let rows_slice = if rows.is_null() {
        &[][..]
    } else {
        unsafe { core::slice::from_raw_parts(rows, row_count as usize) }
    };
    let mut source = BufferListSource {
        rows: rows_slice,
        window_start: window_start as usize,
        total: total as usize,
    };
    let cache = unsafe {
        let ptr = core::ptr::addr_of_mut!(LIST_CACHE);
        if (*ptr).is_none() {
            *ptr = Some(Cache::new());
        }
        (*ptr).as_mut().expect("list cache")
    };
    draw_list_widget(
        lcd,
        title_str,
        &mut source,
        selected as usize,
        show_arrows,
        cache,
    );
}

#[inline(never)]
pub(super) extern "C" fn api_set_backlight_hold(on: bool) {
    unsafe { APP_BACKLIGHT_HOLD = on };
}
