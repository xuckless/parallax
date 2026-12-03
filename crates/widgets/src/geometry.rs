// Ported from longbridge/gpui-kit crates/base/src/geometry.rs @ 57db94a. Copyright 2024 - 2026 Longbridge.
// Apache-2.0, see third_party/gpui-kit/LICENSE.
//
// Dropped: serde, `Display`, the axis helpers, `Side`, the length helpers (no widget here uses them). Added:
// `Placement::opposite`, for the popup size cap.

//! Which side of a trigger a popup goes on.

/// A side of a trigger: where [`crate::Positioner::side`] places a popup.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Placement {
    /// Above the trigger.
    Top,
    /// Below the trigger.
    Bottom,
    /// Left of the trigger.
    Left,
    /// Right of the trigger.
    Right,
}

impl Placement {
    /// The side across the trigger: where a popup that does not fit flips to.
    pub fn opposite(self) -> Self {
        match self {
            Placement::Top => Placement::Bottom,
            Placement::Bottom => Placement::Top,
            Placement::Left => Placement::Right,
            Placement::Right => Placement::Left,
        }
    }
}

/// Right to left swaps the left and right sides (a sheet from the start edge comes from the right).
impl crate::layout_direction::Mirror for Placement {
    fn mirrored(self) -> Self {
        match self {
            Placement::Left => Placement::Right,
            Placement::Right => Placement::Left,
            Placement::Top => Placement::Top,
            Placement::Bottom => Placement::Bottom,
        }
    }
}
