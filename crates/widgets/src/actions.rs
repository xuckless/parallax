// Ported from longbridge/gpui-kit crates/base/src/actions.rs @ 57db94a. Copyright 2024 - 2026 Longbridge. Apache-2.0,
// see third_party/gpui-kit/LICENSE.
//
// Dropped: `Deserialize` on `Confirm` (no keymap file loads it).

//! Common actions shared by keyboard-driven widgets. Batch 2's list widgets (select, menu) bind the `Select*` ones.

use gpui::{Action, actions};

/// Activates the focused control (Enter, Space).
#[derive(Clone, Action, PartialEq, Eq)]
#[action(namespace = ui, no_json)]
pub struct Confirm {
    /// Whether the confirmation uses the secondary action.
    pub secondary: bool,
}

actions!(
    ui,
    [
        Cancel,
        SelectUp,
        SelectDown,
        SelectLeft,
        SelectRight,
        SelectFirst,
        SelectLast,
        SelectPrevColumn,
        SelectNextColumn,
        SelectPageUp,
        SelectPageDown
    ]
);

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn confirm_keeps_its_secondary_payload() {
        assert!(Confirm { secondary: true }.secondary);
        assert!(!Confirm { secondary: false }.secondary);
    }
}
