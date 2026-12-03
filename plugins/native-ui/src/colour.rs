//! The colour picker.

use parallax::gpui::{App, Hsla, Task, Window};
use parallax::widgets::color8;

use crate::pending::{self, Answer};
use crate::route::Drawn;
use crate::{Error, Item, fallback, native};

/// A colour to pick ([`pick_colour`]).
#[derive(Clone, Copy, Debug, PartialEq)]
#[non_exhaustive]
pub struct ColourPick {
    /// Shown first.
    pub initial: Hsla,
    /// Whether the person may change the opacity (the web's colour input has none).
    pub alpha: bool,
}

impl ColourPick {
    /// Picks a colour starting at `initial`, opaque.
    pub fn new(initial: Hsla) -> Self {
        Self {
            initial,
            alpha: false,
        }
    }

    /// Lets the person change the opacity too.
    pub fn alpha(mut self, alpha: bool) -> Self {
        self.alpha = alpha;
        self
    }
}

/// An OS picker's 0–1 components as the answer: rounded to 8-bit channels (`color8`'s rule), so every target
/// answers what its picker's own fields show.
#[cfg_attr(
    not(any(target_os = "macos", target_os = "ios", test)),
    allow(dead_code)
)]
pub(crate) fn from_components(r: f64, g: f64, b: f64, a: f64) -> Hsla {
    let rgba = parallax::gpui::Rgba {
        r: r as f32,
        g: g as f32,
        b: b as f32,
        a: a as f32,
    };
    color8::from_rgba8(color8::to_rgba8(rgba.into()))
}

/// Shows a colour picker. Answers the picked colour, or `None` when the person dismissed it. Every picker answers in
/// 8-bit channels (`parallax::widgets::color8`'s rounding), what the OS pickers' own fields show.
pub fn pick_colour(
    window: &mut Window,
    cx: &mut App,
    pick: ColourPick,
) -> Task<Result<Option<Hsla>, Error>> {
    // Native on the web (`<input type=color>` and `showPicker()`: opaque, `alpha` is not offered), iOS
    // (UIColorPickerViewController), macOS (NSColorPanel) and Windows (`ChooseColorW`: opaque, the initial opacity
    // is kept).
    pending::present(
        window,
        cx,
        Item::PickColour,
        move |drawn, token, window, cx| match drawn {
            Drawn::Native => native::pick_colour(token, window, cx, pick),
            Drawn::Fallback => fallback::colour(window, cx, token, pick),
        },
        |answer| match answer {
            Answer::Colour(colour) => Some(Some(colour)),
            _ => None,
        },
        None,
    )
}

#[cfg(test)]
mod tests {
    use parallax::gpui::Rgba;
    use parallax::widgets::color8::to_rgba8;

    use super::*;

    /// An OS picker's components, rounded to 8 bits (Chromium's `didChooseColor:` rule) on every target: iOS answered
    /// them unrounded before.
    #[test]
    fn from_components_rows() {
        // (name, components, channels)
        let rows = [
            (
                "opaque blue",
                (0.231, 0.51, 0.965, 1.0),
                [59, 130, 246, 255],
            ),
            ("half alpha", (1.0, 0.0, 0.0, 0.5), [255, 0, 0, 128]),
            (
                "out of range clamps",
                (1.2, -0.1, 0.0, 1.0),
                [255, 0, 0, 255],
            ),
        ];
        for (name, (r, g, b, a), want) in rows {
            let colour = from_components(r, g, b, a);
            assert_eq!(to_rgba8(colour), want, "{name}");
            let alpha = Rgba::from(colour).a * 255.;
            assert!(
                (alpha - f32::from(want[3])).abs() < 1e-3,
                "{name}: alpha is 8-bit"
            );
        }
    }
}
