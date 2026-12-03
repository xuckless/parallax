//! The colour picker.

use parallax::gpui::{App, Hsla, Task, Window};

use crate::fallback;
use crate::pending::{self, Answer};
use crate::route::{Drawn, require};
use crate::{Error, Item};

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

/// Shows a colour picker. Answers the picked colour, or `None` when the person dismissed it.
pub fn pick_colour(
    window: &mut Window,
    cx: &mut App,
    pick: ColourPick,
) -> Task<Result<Option<Hsla>, Error>> {
    // Native on the web (`<input type=color>` and `showPicker()`: opaque, `alpha` is not offered), iOS
    // (UIColorPickerViewController), macOS (NSColorPanel) and Windows (`ChooseColorW`: opaque, the initial opacity
    // is kept).
    let drawn = match require(Item::PickColour, window) {
        Ok(drawn) => drawn,
        Err(error) => return Task::ready(Err(error)),
    };
    pending::present(
        window,
        cx,
        Item::PickColour,
        move |token, window, cx| match drawn {
            #[cfg(target_os = "ios")]
            Drawn::Native => crate::ios::pick_colour(token, window, pick),
            #[cfg(target_os = "macos")]
            Drawn::Native => crate::macos::pick_colour(token, pick),
            #[cfg(windows)]
            Drawn::Native => crate::win32::pick_colour(token, window, cx, pick),
            #[cfg(not(any(target_os = "ios", target_os = "macos", windows)))]
            Drawn::Native => crate::web::pick_colour(token, pick.initial),
            Drawn::Fallback => fallback::colour(window, cx, token, pick),
        },
        |answer| match answer {
            Answer::Colour(colour) => Some(Some(colour)),
            _ => None,
        },
        None,
    )
}
