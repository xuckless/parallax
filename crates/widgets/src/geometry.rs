// Ported from longbridge/gpui-kit crates/base/src/geometry.rs @ 57db94a. Copyright 2024 - 2026 Longbridge.
// Apache-2.0, see third_party/gpui-kit/LICENSE.
//
// Dropped: serde, `Display`, the axis helpers, `Side`, the length helpers (no widget here uses them).

//! Which side of a trigger a popup goes on.

/// A side of a trigger: where [`crate::Positioner::side`] places a popup.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Placement {
    Top,
    Bottom,
    Left,
    Right,
}
