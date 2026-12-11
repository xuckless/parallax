//! WCAG 2.x contrast for the looks' tests: one formula for every look (the sRGB linearisation knee is the standard's
//! 0.04045).

use crate::colour::over;
use parallax::gpui::{Hsla, Rgba};

fn luminance(c: Hsla) -> f32 {
    let c = Rgba::from(c);
    let linear = |v: f32| match v <= 0.04045 {
        true => v / 12.92,
        false => ((v + 0.055) / 1.055).powf(2.4),
    };
    0.2126 * linear(c.r) + 0.7152 * linear(c.g) + 0.0722 * linear(c.b)
}

/// Contrast ratio of `fg` on `bg`, where `bg` is painted over the opaque `under` and `fg` over `bg` (any alphas).
pub(crate) fn contrast(fg: Hsla, bg: Hsla, under: Hsla) -> f32 {
    let bg = over(bg, under);
    let (a, b) = (luminance(over(fg, bg)), luminance(bg));
    (a.max(b) + 0.05) / (a.min(b) + 0.05)
}

/// [`contrast`] on an opaque `bg`.
pub(crate) fn ratio(fg: Hsla, bg: Hsla) -> f32 {
    contrast(fg, bg, bg)
}
