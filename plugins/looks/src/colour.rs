//! Hex colours as GPUI's [`Hsla`]: the one place the looks turn a palette's hex into a colour.

use parallax::gpui::{Hsla, Rgba};

/// `0xRRGGBB` and an alpha as a colour.
pub(crate) fn rgb(hex: u32, alpha: f32) -> Hsla {
    Rgba {
        a: alpha,
        ..parallax::gpui::rgb(hex)
    }
    .into()
}

/// `0xRRGGBBAA` (CSS's `#rrggbbaa`) as a colour.
pub(crate) fn rgba(hex: u32) -> Hsla {
    parallax::gpui::rgba(hex).into()
}

/// `0xAARRGGBB` (XAML's `#AARRGGBB`) as a colour.
pub(crate) fn argb(hex: u32) -> Hsla {
    rgba(hex.rotate_left(8))
}

/// `top` over `under`, as an opaque colour.
pub(crate) fn over(top: Hsla, under: Hsla) -> Hsla {
    let (a, b) = (Rgba::from(top), Rgba::from(under));
    let mix = |x: f32, y: f32| x * a.a + y * (1. - a.a);
    Rgba {
        r: mix(a.r, b.r),
        g: mix(a.g, b.g),
        b: mix(a.b, b.b),
        a: 1.,
    }
    .into()
}
