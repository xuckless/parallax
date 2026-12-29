// Ported from longbridge/gpui-kit crates/base/src/styled.rs @ 57db94a. Copyright 2024 - 2026 Longbridge. Apache-2.0,
// see third_party/gpui-kit/LICENSE.
//
// Dropped: `h_flex`/`v_flex`, `box_shadow` (theme_tokens has its own), the font weight, padding, margin, debug and
// corner helpers and the inspector reflection (no widget here uses them).

//! Small styling helpers widgets share.

use gpui::{AbsoluteLength, CornerShape, Pixels, Refineable as _, Role, StyleRefinement, Styled};

use crate::theme_tokens::is_pill;

/// A widget's accessibility role: its own default, none, or one the app picks.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub enum RoleOverride {
    /// The widget's own role (a button's `Role::Button`).
    #[default]
    Implicit,
    /// No role: the element is left out of the accessibility tree.
    Presentational,
    /// This role instead.
    Role(Role),
}

impl RoleOverride {
    /// The role to write, given the widget's default.
    pub fn resolve(self, default: impl FnOnce() -> Role) -> Option<Role> {
        match self {
            Self::Implicit => Some(default()),
            Self::Presentational => None,
            Self::Role(role) => Some(role),
        }
    }
}

impl From<Role> for RoleOverride {
    fn from(role: Role) -> Self {
        Self::Role(role)
    }
}

impl From<Option<Role>> for RoleOverride {
    fn from(role: Option<Role>) -> Self {
        role.map_or(Self::Presentational, Self::Role)
    }
}

/// Styling helpers on every [`Styled`] element.
pub trait StyledExt: Styled + Sized {
    /// Refines this element's style with `style` (later fields win).
    fn refine_style(mut self, style: &StyleRefinement) -> Self {
        self.style().refine(style);
        self
    }

    /// Corners of `radius` in `shape`, the theme's for every rounded surface:
    /// `div().corners(radius.md, radius.shape)` with `radius = cx.theme().radius`. A radius of `radius.full` is round
    /// ends, circular in every shape.
    fn corners(self, radius: Pixels, shape: CornerShape) -> Self {
        self.rounded(radius).corner_shape(match is_pill(radius) {
            true => CornerShape::Circular,
            false => shape,
        })
    }
}

/// A part's own `rounded_full` over a surface with continuous corners means round ends, not a squircle's: the style says
/// so itself unless it names a shape.
pub(crate) fn round_ends(style: &mut StyleRefinement) {
    let radii = &style.corner_radii;
    let pill = [
        radii.top_left,
        radii.top_right,
        radii.bottom_right,
        radii.bottom_left,
    ]
    .into_iter()
    .flatten()
    .any(|radius| matches!(radius, AbsoluteLength::Pixels(radius) if is_pill(radius)));
    if pill && style.corner_shape.is_none() {
        style.corner_shape = Some(CornerShape::Circular);
    }
}

impl<E: Styled> StyledExt for E {}
