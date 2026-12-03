//! The colour picker.

use parallax::gpui::{App, Hsla, Task, Window};

use crate::fallback;
use crate::pending::{self, Answer};
use crate::route::require;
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
    // Every row is `Unsupported` until parallax-widgets has its ColorPicker (Wave 21 lane W), which turns the
    // Android and Linux rows to `Fallback`; the OS pickers' lanes give `Drawn::Native` its own arm.
    if let Err(error) = require(Item::PickColour) {
        return Task::ready(Err(error));
    }
    pending::present(
        window,
        cx,
        Item::PickColour,
        move |token, window, cx| fallback::colour(window, cx, token, pick),
        |answer| match answer {
            Answer::Colour(colour) => Some(Some(colour)),
            _ => None,
        },
        None,
    )
}
