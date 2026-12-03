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
        /// Escape: closes the open menu, list, popover or dialog.
        Cancel,
        /// Up: the previous row or option (scroll views scroll up).
        SelectUp,
        /// Down (Alt-Down opens a select's or combobox's list): the next row or option (scroll views scroll down).
        SelectDown,
        /// Left: a menu closes its submenu (opens one in right-to-left layouts).
        SelectLeft,
        /// Right: a menu opens the highlighted row's submenu (closes one in right-to-left layouts).
        SelectRight,
        /// Home: the first row or option (scroll views go to the top).
        SelectFirst,
        /// End: the last row or option (scroll views go to the bottom).
        SelectLast,
        /// The previous column of a grid; no widget binds it yet.
        SelectPrevColumn,
        /// The next column of a grid; no widget binds it yet.
        SelectNextColumn,
        /// Page Up: a page of rows or options up.
        SelectPageUp,
        /// Page Down: a page of rows or options down.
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
