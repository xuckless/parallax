// Ported from longbridge/gpui-kit crates/base/src/tabs.rs @ 57db94a (`sync_tab_stops`, `handle_key_down`, `Step`).
// Copyright 2024 - 2026 Longbridge. Apache-2.0, see third_party/gpui-kit/LICENSE.
//
// Dropped: the thread-local registry and its layout-time scope element (as radio.rs: the widget takes its items as
// values, so it knows them in order while rendering). Changed: the arrow keys are a table, with a set of arrows per
// orientation (the APG radio group's four arrows are `Arrows::Both`).

//! A set of items that is one Tab stop, the arrow keys moving focus between them (WAI-ARIA APG's roving tabindex):
//! the tab lists of tabs.rs and tab_bar.rs and the segmented control's radio group.

use gpui::{App, ElementId, FocusHandle, KeyDownEvent, Window};

use crate::LayoutDirection;

/// Which arrow keys move between the items.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Arrows {
    /// Left and Right (a row of tabs).
    Horizontal,
    /// Up and Down (a column of tabs, a navigation rail).
    Vertical,
    /// All four (a radio group, whichever way it is laid out).
    Both,
}

/// A move between the items.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Step {
    Next,
    Previous,
    First,
    Last,
}

/// The axis a key moves along: the arrow sets that take it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum KeyAxis {
    Horizontal,
    Vertical,
    /// Home and End, on every set.
    Any,
}

/// Key → move. Horizontal rows are mirrored in right to left (the next item sits to the left). Add a key with a row.
const KEYS: [(&str, Step, KeyAxis); 6] = [
    ("right", Step::Next, KeyAxis::Horizontal),
    ("left", Step::Previous, KeyAxis::Horizontal),
    ("down", Step::Next, KeyAxis::Vertical),
    ("up", Step::Previous, KeyAxis::Vertical),
    ("home", Step::First, KeyAxis::Any),
    ("end", Step::Last, KeyAxis::Any),
];

/// The move `key` makes on a set moved by `arrows`, if any.
pub(crate) fn key_step(key: &str, arrows: Arrows, rtl: bool) -> Option<Step> {
    let (_, step, axis) = KEYS.iter().find(|(name, _, _)| *name == key)?;
    let takes = match (axis, arrows) {
        (KeyAxis::Any, _) | (_, Arrows::Both) => true,
        (KeyAxis::Horizontal, Arrows::Horizontal) | (KeyAxis::Vertical, Arrows::Vertical) => true,
        (KeyAxis::Horizontal, Arrows::Vertical) | (KeyAxis::Vertical, Arrows::Horizontal) => false,
    };
    if !takes {
        return None;
    }
    Some(match (rtl && *axis == KeyAxis::Horizontal, step) {
        (true, Step::Next) => Step::Previous,
        (true, Step::Previous) => Step::Next,
        (_, step) => *step,
    })
}

/// One item as the keyboard sees it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Slot {
    pub disabled: bool,
    pub selected: bool,
    pub focused: bool,
}

/// The set's single Tab stop: the focused enabled item, else the selected one, else the first enabled one.
pub(crate) fn tab_stop(slots: &[Slot]) -> Option<usize> {
    let enabled =
        |pick: fn(&Slot) -> bool| slots.iter().position(|slot| !slot.disabled && pick(slot));
    enabled(|slot| slot.focused)
        .or_else(|| enabled(|slot| slot.selected))
        .or_else(|| enabled(|_| true))
}

/// The enabled item `step` moves to from `current`, wrapping at both ends.
pub(crate) fn step_target(slots: &[Slot], current: usize, step: Step) -> Option<usize> {
    let enabled: Vec<usize> = (0..slots.len()).filter(|&ix| !slots[ix].disabled).collect();
    let (first, last) = (enabled.first().copied(), enabled.last().copied());
    match step {
        Step::First => first,
        Step::Last => last,
        Step::Next => enabled.iter().copied().find(|&ix| ix > current).or(first),
        Step::Previous => enabled
            .iter()
            .rev()
            .copied()
            .find(|&ix| ix < current)
            .or(last),
    }
}

/// One focus handle per item, kept across frames under `id`.
pub(crate) fn focus_handles(
    id: impl Into<ElementId>,
    count: usize,
    window: &mut Window,
    cx: &mut App,
) -> Vec<FocusHandle> {
    let handles = window.use_keyed_state(id, cx, |_, _| Vec::<FocusHandle>::new());
    handles.update(cx, |handles, cx| {
        while handles.len() < count {
            handles.push(cx.focus_handle());
        }
        handles[..count].to_vec()
    })
}

/// Moves focus for an arrow, Home or End pressed on a focused item: focuses the target and returns its index, so
/// the widget decides whether selection follows. `None` for other keys, modified keys or no focused item.
pub(crate) fn move_focus(
    event: &KeyDownEvent,
    arrows: Arrows,
    handles: &[FocusHandle],
    disabled: &[bool],
    window: &mut Window,
    cx: &mut App,
) -> Option<usize> {
    if event.keystroke.modifiers.modified() || window.default_prevented() {
        return None;
    }
    let rtl = LayoutDirection::global(cx).is_rtl();
    let step = key_step(&event.keystroke.key, arrows, rtl)?;
    let current = handles
        .iter()
        .position(|handle| handle.is_focused(window))?;
    let slots: Vec<Slot> = disabled
        .iter()
        .map(|&disabled| Slot {
            disabled,
            selected: false,
            focused: false,
        })
        .collect();
    let target = step_target(&slots, current, step)?;
    cx.stop_propagation();
    window.prevent_default();
    window.focus(&handles[target], cx);
    Some(target)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn slots(disabled: &[bool], selected: Option<usize>, focused: Option<usize>) -> Vec<Slot> {
        disabled
            .iter()
            .enumerate()
            .map(|(ix, &disabled)| Slot {
                disabled,
                selected: selected == Some(ix),
                focused: focused == Some(ix),
            })
            .collect()
    }

    /// gpui-base's tab tests `arrows_move_focus_skip_disabled_tabs_and_wrap`, `home_and_end_reach_the_outer_enabled_tabs`,
    /// `a_vertical_list_roves_with_up_and_down` and `horizontal_arrows_follow_the_global_rtl_direction` as rows of the
    /// pure moves: four items, the third disabled. (name, key, arrows, rtl, from, expected)
    #[test]
    fn keys_move_skip_disabled_items_and_wrap() {
        let four = slots(&[false, false, true, false], None, None);
        type Row = (
            &'static str,
            &'static str,
            Arrows,
            bool,
            usize,
            Option<usize>,
        );
        let rows: [Row; 12] = [
            (
                "right moves on",
                "right",
                Arrows::Horizontal,
                false,
                0,
                Some(1),
            ),
            (
                "the disabled item is skipped",
                "right",
                Arrows::Horizontal,
                false,
                1,
                Some(3),
            ),
            (
                "wraps past the last",
                "right",
                Arrows::Horizontal,
                false,
                3,
                Some(0),
            ),
            (
                "wraps before the first",
                "left",
                Arrows::Horizontal,
                false,
                0,
                Some(3),
            ),
            (
                "skips the disabled item back",
                "left",
                Arrows::Horizontal,
                false,
                3,
                Some(1),
            ),
            (
                "a row ignores down",
                "down",
                Arrows::Horizontal,
                false,
                0,
                None,
            ),
            (
                "a column ignores right",
                "right",
                Arrows::Vertical,
                false,
                0,
                None,
            ),
            (
                "a column moves down",
                "down",
                Arrows::Vertical,
                false,
                0,
                Some(1),
            ),
            (
                "end reaches the last enabled",
                "end",
                Arrows::Horizontal,
                false,
                0,
                Some(3),
            ),
            (
                "home reaches the first",
                "home",
                Arrows::Vertical,
                false,
                3,
                Some(0),
            ),
            (
                "right to left: left is next",
                "left",
                Arrows::Horizontal,
                true,
                0,
                Some(1),
            ),
            (
                "a radio group takes every arrow",
                "up",
                Arrows::Both,
                true,
                1,
                Some(0),
            ),
        ];
        for (name, key, arrows, rtl, from, expected) in rows {
            let target = key_step(key, arrows, rtl).and_then(|step| step_target(&four, from, step));
            assert_eq!(target, expected, "{name}");
        }
        assert_eq!(key_step("a", Arrows::Both, false), None);
    }

    /// gpui-base's `tab_enters_on_the_selected_tab_and_leaves_with_one_press` and
    /// `without_a_selection_the_first_enabled_tab_is_the_stop`: (name, disabled, selected, focused, stop).
    #[test]
    fn one_tab_stop_focused_then_selected_then_first_enabled() {
        type Row = (
            &'static str,
            &'static [bool],
            Option<usize>,
            Option<usize>,
            Option<usize>,
        );
        let rows: [Row; 5] = [
            (
                "the selected item",
                &[false, false, false],
                Some(1),
                None,
                Some(1),
            ),
            (
                "no selection: the first enabled",
                &[true, false, false],
                None,
                None,
                Some(1),
            ),
            (
                "focus wins over selection",
                &[false, false, false],
                Some(1),
                Some(2),
                Some(2),
            ),
            (
                "a disabled selection is skipped",
                &[false, true],
                Some(1),
                None,
                Some(0),
            ),
            ("nothing enabled", &[true, true], None, None, None),
        ];
        for (name, disabled, selected, focused, stop) in rows {
            assert_eq!(
                tab_stop(&slots(disabled, selected, focused)),
                stop,
                "{name}"
            );
        }
    }
}
