// Ported from longbridge/gpui-kit crates/base/src/component_traits.rs @ 57db94a. Copyright 2024 - 2026 Longbridge.
// Apache-2.0, see third_party/gpui-kit/LICENSE.
//
// Dropped: `FocusableExt`, `Collapsible` and `secondary_selected` (no widget here uses them yet).

//! Traits widgets share: selected and open state on a trigger, and disabling.

/// An element or component that exposes controlled selected state.
///
/// `selected` is the application's own meaning of selection: the current
/// view, the active item, the chosen option. `open` is a separate state a
/// popover, menu or dropdown puts on its trigger for as long as it is open.
/// The two coincide on a plain button, which paints both the same way, so
/// `open` falls back to `selected` by default and a trigger that only
/// implements `selected` keeps working unchanged. A trigger whose selection
/// means something else, such as a sidebar row that is selected when it is
/// the current view, overrides `open` and `is_open` to keep the two apart.
pub trait Selectable: Sized {
    /// Sets whether it is selected.
    fn selected(self, selected: bool) -> Self;
    /// Whether it is selected.
    fn is_selected(&self) -> bool;

    /// Sets the open state a popover, menu or dropdown holds on its trigger
    /// while it is open.
    ///
    /// Defaults to `selected`, so a trigger only overrides this when its
    /// selected state means something other than "my popup is open".
    fn open(self, open: bool) -> Self {
        self.selected(open)
    }

    /// Whether the trigger is currently marked open.
    ///
    /// Defaults to `is_selected`, matching the default of [`Self::open`].
    fn is_open(&self) -> bool {
        self.is_selected()
    }
}

/// An element or component that can be disabled.
pub trait Disableable {
    /// Sets whether it is disabled.
    fn disabled(self, disabled: bool) -> Self;
}

#[cfg(test)]
mod tests {
    use super::Selectable;

    /// A trigger that only knows about selection, the way every trigger did
    /// before `open` existed.
    struct SelectedOnlyTrigger {
        selected: bool,
    }

    impl Selectable for SelectedOnlyTrigger {
        fn selected(mut self, selected: bool) -> Self {
            self.selected = selected;
            self
        }

        fn is_selected(&self) -> bool {
            self.selected
        }
    }

    #[test]
    fn open_falls_back_to_selected_unless_overridden() {
        let trigger = SelectedOnlyTrigger { selected: false }.open(true);
        assert!(trigger.is_selected());
        assert!(trigger.is_open());

        let trigger = SelectedOnlyTrigger { selected: true }.open(false);
        assert!(!trigger.is_selected());
        assert!(!trigger.is_open());
    }
}
