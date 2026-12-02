//! The field's style and motion contract (docs/widgets-styling.md): named parts an app restyles, the states a part
//! style can key on, and the transitions it runs. Layering, as every widget: theme → instance → part → active part
//! states (focused, focus-visible, invalid, read-only) → disabled last (`resolve_style`).

use gpui::{Hsla, Pixels, StyleRefinement};
use parallax_motion::Transition;

use super::CursorBlink;
use crate::state_style::resolve_style;

/// Every visible piece of a field. To add one: a variant, and where render applies it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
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
    Trailing,
    /// The helper text under the field, and the error message shown in its place while invalid.
    HelperText,
    ErrorText,
}

/// A state a part style applies in.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TextFieldState {
    Focused,
    /// Focused from the keyboard (`Window::last_input_was_keyboard`), as CSS's `:focus-visible`.
    FocusVisible,
    Invalid,
    ReadOnly,
    Disabled,
}

impl TextFieldState {
    /// The fixed layering order: a later state's style wins; disabled is last.
    pub(super) const ORDER: [TextFieldState; 5] = [
        TextFieldState::Focused,
        TextFieldState::FocusVisible,
        TextFieldState::Invalid,
        TextFieldState::ReadOnly,
        TextFieldState::Disabled,
    ];
}

/// The transitions a field runs; defaults come from the theme's `motion` tokens.
#[derive(Clone)]
pub struct TextFieldMotion {
    /// The outline's colour moving to and from the focus ring (`motion.hover`).
    pub focus_ring: Transition,
    /// The error message and the error outline appearing (`motion.open`).
    pub error: Transition,
    /// The caret's blink (`motion.caret_blink`).
    pub caret_blink: CursorBlink,
}

impl TextFieldMotion {
    pub fn focus_ring(mut self, transition: impl Into<Transition>) -> Self {
        self.focus_ring = transition.into();
        self
    }

    pub fn error(mut self, transition: impl Into<Transition>) -> Self {
        self.error = transition.into();
        self
    }

    pub fn caret_blink(mut self, blink: CursorBlink) -> Self {
        self.caret_blink = blink;
        self
    }
}

/// An app's part styles: (part, the state it applies in or always, style), in the order given.
#[derive(Default)]
pub(super) struct PartStyles(Vec<(TextFieldPart, Option<TextFieldState>, StyleRefinement)>);

impl PartStyles {
    pub(super) fn push(
        &mut self,
        part: TextFieldPart,
        state: Option<TextFieldState>,
        style: StyleRefinement,
    ) {
        self.0.push((part, state, style));
    }

    /// `part`'s style with `active` states: its plain styles, then each active state's in [`TextFieldState::ORDER`].
    pub(super) fn resolve(
        &self,
        part: TextFieldPart,
        active: &[TextFieldState],
    ) -> StyleRefinement {
        let of = |state: Option<TextFieldState>| {
            self.0
                .iter()
                .filter(move |(p, s, _)| *p == part && *s == state)
                .map(|(.., style)| style)
        };
        let states = TextFieldState::ORDER
            .iter()
            .filter(|state| active.contains(state))
            .flat_map(|state| of(Some(*state)));
        resolve_style(&StyleRefinement::default(), of(None).chain(states))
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
