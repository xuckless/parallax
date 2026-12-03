//! The pure halves of the target shells: what each OS answers, as a colour or a contrast. Compiled on every target
//! so the host tests cover them.

use gpui::{Hsla, Rgba};

use super::Contrast;

/// A computed CSS colour, as `getComputedStyle` serialises it (`rgb(r, g, b)` or `rgba(r, g, b, a)`, channels
/// 0–255, alpha 0–1), or `None` for anything else.
#[cfg_attr(not(any(target_family = "wasm", test)), allow(dead_code))]
pub(crate) fn css_color(computed: &str) -> Option<Hsla> {
    let computed = computed.trim();
    let inner = computed
        .strip_prefix("rgba(")
        .or_else(|| computed.strip_prefix("rgb("))?
        .strip_suffix(')')?;
    let parts: Vec<f32> = inner
        .split(',')
        .map(|part| part.trim().parse::<f32>())
        .collect::<Result<_, _>>()
        .ok()?;
    let (r, g, b, a) = match parts[..] {
        [r, g, b] => (r, g, b, 1.),
        [r, g, b, a] => (r, g, b, a),
        _ => return None,
    };
    Some(Hsla::from(Rgba {
        r: r / 255.,
        g: g / 255.,
        b: b / 255.,
        a,
    }))
}

/// The desktop portal's `org.freedesktop.appearance` `accent-color`: sRGB channels 0–1. The portal spec says a
/// channel out of range means no accent is set.
#[cfg_attr(not(any(target_os = "linux", test)), allow(dead_code))]
pub(crate) fn portal_accent((r, g, b): (f64, f64, f64)) -> Option<Hsla> {
    let unit = |c: f64| (0.0..=1.0).contains(&c);
    (unit(r) && unit(g) && unit(b)).then(|| {
        Hsla::from(Rgba {
            r: r as f32,
            g: g as f32,
            b: b as f32,
            a: 1.,
        })
    })
}

/// The desktop portal's `org.freedesktop.appearance` `contrast`: 1 is high contrast, 0 and unknown values are none.
#[cfg_attr(not(any(target_os = "linux", test)), allow(dead_code))]
pub(crate) fn portal_contrast(value: u32) -> Contrast {
    match value {
        1 => Contrast::More,
        _ => Contrast::Standard,
    }
}

/// Android 14's `UiModeManager.getContrast()`: -1 to 1, 0 the default; medium (0.5) and high (1) are more.
#[cfg_attr(not(any(target_os = "android", test)), allow(dead_code))]
pub(crate) fn android_contrast(level: f32) -> Contrast {
    if level > 0. {
        Contrast::More
    } else {
        Contrast::Standard
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::system_colors::roles::argb;

    #[test]
    fn css_color_rows() {
        // (row name, computed style, expected)
        let rows = [
            ("rgb", "rgb(0, 117, 255)", Some(argb(0xff0075ff))),
            ("rgba", "rgba(0, 0, 0, 0)", Some(argb(0x00000000))),
            (
                "spaces around",
                "  rgb(255, 255, 255) ",
                Some(argb(0xffffffff)),
            ),
            (
                "fractional channels",
                "rgb(127.5, 0, 0)",
                Some(Hsla::from(Rgba {
                    r: 0.5,
                    g: 0.,
                    b: 0.,
                    a: 1.,
                })),
            ),
            ("empty: the name was rejected", "", None),
            ("a keyword", "AccentColor", None),
            ("modern colour() form", "color(srgb 1 0 0)", None),
            ("two channels", "rgb(1, 2)", None),
            ("junk channel", "rgb(1, x, 2)", None),
        ];
        for (name, computed, expected) in rows {
            assert_eq!(css_color(computed), expected, "{name}");
        }
    }

    #[test]
    fn portal_accent_rows() {
        let rows = [
            ("Adwaita blue", (0.208, 0.518, 0.894), true),
            ("black", (0., 0., 0.), true),
            ("white", (1., 1., 1.), true),
            ("unset: out of range", (-1., -1., -1.), false),
            ("one channel over", (0.5, 1.5, 0.5), false),
        ];
        for (name, accent, set) in rows {
            assert_eq!(portal_accent(accent).is_some(), set, "{name}");
        }
    }

    #[test]
    fn contrast_rows() {
        let rows = [
            ("portal none", portal_contrast(0), Contrast::Standard),
            ("portal high", portal_contrast(1), Contrast::More),
            (
                "portal unknown value",
                portal_contrast(7),
                Contrast::Standard,
            ),
            ("android default", android_contrast(0.), Contrast::Standard),
            ("android reduced", android_contrast(-1.), Contrast::Standard),
            ("android medium", android_contrast(0.5), Contrast::More),
            ("android high", android_contrast(1.), Contrast::More),
        ];
        for (name, got, expected) in rows {
            assert_eq!(got, expected, "{name}");
        }
    }
}
