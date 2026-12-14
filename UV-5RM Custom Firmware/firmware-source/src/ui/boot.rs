//! Screen clear at boot.

use super::{SCREEN_H, SCREEN_W};
use embedded_graphics::draw_target::DrawTarget;
use embedded_graphics::pixelcolor::Rgb565;
use embedded_graphics::prelude::*;
use embedded_graphics::primitives::{PrimitiveStyle, Rectangle};

const BG: Rgb565 = Rgb565::BLACK;


fn fill<D>(lcd: &mut D, x: i32, y: i32, w: i32, h: i32, color: Rgb565)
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

pub fn clear<D>(lcd: &mut D)
where
    D: DrawTarget<Color = Rgb565>,
{
    fill(lcd, 0, 0, SCREEN_W, SCREEN_H, BG);
}














