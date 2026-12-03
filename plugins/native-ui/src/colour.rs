//! The colour picker.

use parallax::gpui::{App, Hsla, Task, Window};

use crate::fallback;
use crate::pending::{self, Answer};
use crate::route::{Drawn, require};
use crate::{Error, Item};
use crate::{web, win32};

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
    // Native on the web (`<input type=color>` and `showPicker()`) and on Windows (`ChooseColorW`), both opaque:
    // `alpha` is not offered, the initial opacity is kept on Windows; the lanes that land
    // UIColorPickerViewController and NSColorPanel add their target to the native arm.
    let drawn = match require(Item::PickColour, window) {
        Ok(drawn) => drawn,
        Err(error) => return Task::ready(Err(error)),
    };
    pending::present(
        window,
        cx,
        Item::PickColour,
        move |token, window, cx| match drawn {
            Drawn::Native if cfg!(windows) => win32::pick_colour(token, window, cx, pick),
            Drawn::Native => web::pick_colour(token, pick.initial),
            Drawn::Fallback => fallback::colour(window, cx, token, pick),
        },
        |answer| match answer {
            Answer::Colour(colour) => Some(Some(colour)),
            _ => None,
        },
        None,
    )
}
