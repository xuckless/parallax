//! The field's style and motion contract (docs/widgets-styling.md): its named parts and the transitions it runs. Its
//! states are the shared `State`s `Focused`, `FocusVisible`, `Invalid`, `ReadOnly` and `Disabled`.

use gpui::{Hsla, Pixels, StyleRefinement};
use parallax_motion::Transition;

use super::CursorBlink;
use crate::MotionTokens;

/// Every visible piece of a field. To add one: a variant, and where render applies it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum TextFieldPart {
    /// The bordered box (its fill, border, radius, padding, height).
    Field,
    /// The text area inside it, between the slots.
    Input,
    /// The placeholder: its text colour.
    Placeholder,
    /// The caret: its background is the caret's colour, its width the caret's width.
    Caret,
    /// The selection highlight: its background.
    Selection,
    /// The leading and trailing slots' boxes.
    Leading,
    /// The trailing slot's box.
    Trailing,
    /// The helper text under the field, and the error message shown in its place while invalid.
    HelperText,
    /// The error message, shown in the helper text's place while invalid.
    ErrorText,
    /// G8: the label that floats up when the field is focused or filled.
    FloatingLabel,
    /// G8: the break in the outline behind a floated label.
    Notch,
}

/// The transitions a field runs; defaults come from the theme's `motion` tokens.
#[derive(Clone)]
#[non_exhaustive]
pub struct TextFieldMotion {
    /// The outline's colour moving to and from the focus ring (`motion.hover`).
    pub focus_ring: Transition,
    /// The error message and the error outline appearing (`motion.open`).
    pub error: Transition,
    /// The caret's blink (`motion.caret_blink`).
    pub caret_blink: CursorBlink,
}

impl TextFieldMotion {
    /// The theme's transitions.
    pub fn from_theme(motion: &MotionTokens) -> Self {
        Self {
            focus_ring: motion.hover.clone(),
            error: motion.open.clone(),
            caret_blink: motion.caret_blink,
        }
    }

    /// Sets the outline's move to and from the focus ring.
    pub fn focus_ring(mut self, transition: impl Into<Transition>) -> Self {
        self.focus_ring = transition.into();
        self
    }

    /// Sets how the error message and outline appear.
    pub fn error(mut self, transition: impl Into<Transition>) -> Self {
        self.error = transition.into();
        self
    }

    /// Sets the caret's blink.
    pub fn caret_blink(mut self, blink: CursorBlink) -> Self {
        self.caret_blink = blink;
        self
    }
}

/// The painted parts' values this frame: theme tokens, overridden by the app's part styles.
#[derive(Debug, Clone, Copy)]
pub(super) struct PartLooks {
    pub placeholder: Hsla,
    pub caret: Hsla,
    pub caret_width: Pixels,
    pub selection: Hsla,
}

/// A style's solid background, if it sets one.
pub(super) fn background(style: &StyleRefinement) -> Option<Hsla> {
    style
        .background
        .as_ref()
        .and_then(|fill| fill.color())
        .and_then(|background| background.as_solid())
}
