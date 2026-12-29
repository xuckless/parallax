//! The select on GPUI's test platform: one row per APG key and state, rejected keys, a disabled select, disabled
//! options, an empty list, mouse, touch (tap, and a drag that scrolls without choosing), the open/close motion and
//! the accessibility tree. gpui-base's own select tests are in select_root.rs.

use std::{cell::RefCell, rc::Rc, time::Duration};

use gpui::{
    AppContext as _, Context, FocusHandle, Point, Render, TestAppContext, TouchPhase,
    VisualTestContext, accesskit::Role as A11yRole, point, px,
};

use super::*;
use crate::{
    LayoutDirection, SelectPart, State,
    button::tests::{tap, touch},
    test_support::{init_with_theme, redraw_with_sheet},
};

/// Long enough for the theme's open or close motion to finish.
const SETTLE: Duration = Duration::from_millis(400);

/// Fourteen fruits (more than fit under `list_max_height`); "Blueberry" (3) is disabled.
const FRUITS: [&str; 14] = [
    "Apple",
    "Apricot",
    "Banana",
    "Blueberry",
    "Cherry",
    "Date",
    "Elderberry",
    "Fig",
    "Grape",
    "Kiwi",
    "Lemon",
    "Mango",
    "Nectarine",
    "Orange",
];
const DISABLED: usize = 3;
const BANANA: usize = 2;

pub(crate) fn fruits() -> Vec<SelectItem> {
    FRUITS
        .iter()
        .enumerate()
        .map(|(ix, label)| SelectItem::new(*label).disabled(ix == DISABLED))
        .collect()
}

/// Builder steps a test adds to the select (cleanable, invalid, a menu height, ...).
type Configure = fn(Select) -> Select;

struct Harness {
    state: Entity<SelectState>,
    configure: Configure,
    /// Space above the select, to put it near the window's bottom.
    top: gpui::Pixels,
    after: FocusHandle,
    changes: Rc<RefCell<Vec<Option<usize>>>>,
    _subscription: gpui::Subscription,
}

impl Render for Harness {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div()
            .flex()
            .flex_col()
            .pt(self.top)
            .child((self.configure)(
                Select::new("fruit", &self.state)
                    .label("Fruit")
                    .placeholder("Pick a fruit")
                    .accessibility_id("fruit")
                    .w(px(200.)),
            ))
            .child(
                div()
                    .track_focus(&self.after.clone().tab_stop(true))
                    .size(px(20.)),
            )
    }
}

fn draw(cx: &mut VisualTestContext) {
    cx.update(|window, cx| window.draw(cx).clear(cx));
}

fn settle(cx: &mut VisualTestContext) {
    cx.advance_clock(SETTLE);
    cx.run_until_parked();
    draw(cx);
    draw(cx);
}

/// A window with the fruit select, Banana chosen, focused (unless `disabled`).
fn harness(
    cx: &mut TestAppContext,
    items: Vec<SelectItem>,
    disabled: bool,
) -> (VisualTestContext, Entity<Harness>) {
    let configure: Configure = match disabled {
        true => |select| select.disabled(true),
        false => |select| select,
    };
    harness_with(cx, items, configure, px(0.))
}

/// [`harness`] with builder steps and space above the select.
fn harness_with(
    cx: &mut TestAppContext,
    items: Vec<SelectItem>,
    configure: Configure,
    top: gpui::Pixels,
) -> (VisualTestContext, Entity<Harness>) {
    cx.update(init_with_theme);
    let selected = (!items.is_empty()).then_some(BANANA);
    let (view, mut cx) = cx.add_window_view(move |_, cx| {
        let state = cx.new(|cx| SelectState::new(items, selected, cx));
        let changes = Rc::new(RefCell::new(Vec::new()));
        let subscription = cx.subscribe(&state, {
            let changes = changes.clone();
            move |_, _, event: &SelectEvent, _| match event {
                SelectEvent::Change(ix) => changes.borrow_mut().push(*ix),
            }
        });
        Harness {
            state,
            configure,
            top,
            after: cx.focus_handle(),
            changes,
            _subscription: subscription,
        }
    });
    draw(&mut cx);
    cx.update(|window, cx| {
        let focus = view.read(cx).state.focus_handle(cx);
        focus.focus(window, cx);
    });
    draw(&mut cx);
    (cx, view)
}

/// Where focus is after the keys.
#[derive(Debug, PartialEq, Eq)]
enum Focus {
    /// The trigger.
    Select,
    /// The open listbox.
    List,
    /// The next tab stop.
    Next,
    /// None of those, or more than one: always a failure.
    Elsewhere,
}

/// The select as a test reads it: open, active option, chosen option, change events, focus.
#[derive(Debug, PartialEq, Eq)]
struct Seen {
    open: bool,
    active: Option<usize>,
    selected: Option<usize>,
    changes: Vec<Option<usize>>,
    focus: Focus,
}

fn seen(cx: &mut VisualTestContext, view: &Entity<Harness>) -> Seen {
    cx.update(|window, cx| {
        let harness = view.read(cx);
        let state = harness.state.read(cx);
        Seen {
            open: state.is_open(),
            active: state.active_index(),
            selected: state.selected_index(),
            changes: harness.changes.borrow().clone(),
            focus: match (
                state.focus_handle.is_focused(window),
                state.list_focus.is_focused(window),
                harness.after.is_focused(window),
            ) {
                (true, false, false) => Focus::Select,
                (false, true, false) => Focus::List,
                (false, false, true) => Focus::Next,
                _ => Focus::Elsewhere,
            },
        }
    })
}

fn open(active: usize) -> Seen {
    Seen {
        open: true,
        active: Some(active),
        selected: Some(BANANA),
        changes: vec![],
        focus: Focus::List,
    }
}

fn closed(selected: usize, changes: &[usize]) -> Seen {
    Seen {
        open: false,
        active: None,
        selected: Some(selected),
        changes: changes.iter().map(|&ix| Some(ix)).collect(),
        focus: Focus::Select,
    }
}

fn press(cx: &mut VisualTestContext, keys: &str) {
    for key in keys.split(' ') {
        cx.simulate_keystrokes(key);
        draw(cx);
    }
}

/// WAI-ARIA APG select-only combobox, one row per key and state. Starts closed and focused, Banana (2) chosen;
/// Blueberry (3) is disabled; 14 options.
#[gpui::test]
fn apg_keyboard(cx: &mut TestAppContext) {
    #[rustfmt::skip]
    let rows: Vec<(&str, &str, Seen)> = vec![
        // Closed.
        ("down opens on the chosen option", "down", open(BANANA)),
        ("alt+down opens on the chosen option", "alt-down", open(BANANA)),
        ("up opens on the first option", "up", open(0)),
        ("enter opens", "enter", open(BANANA)),
        ("space opens", "space", open(BANANA)),
        ("home opens on the first option", "home", open(0)),
        ("end opens on the last option", "end", open(13)),
        ("a letter opens on the next match", "c", open(4)),
        ("page down is rejected while closed", "pagedown", closed(BANANA, &[])),
        ("page up is rejected while closed", "pageup", closed(BANANA, &[])),
        ("escape is rejected while closed", "escape", closed(BANANA, &[])),
        // Open.
        ("down skips the disabled option", "down down", open(4)),
        ("up moves to the previous option", "down up", open(1)),
        ("up skips the disabled option", "down down up", open(BANANA)),
        ("down stops at the last option", "end down", open(13)),
        ("up stops at the first option", "home up", open(0)),
        ("home", "down home", open(0)),
        ("end", "down end", open(13)),
        ("page down moves ten options", "down pagedown", open(13)),
        ("page up moves ten options", "end pageup", open(BANANA)),
        ("type-ahead from the active option wraps", "down a", open(0)),
        ("type-ahead repeats cycle a letter", "down a a", open(1)),
        ("type-ahead skips disabled options", "down b", open(BANANA)),
        ("type-ahead with several letters", "down g r", open(8)),
        ("enter chooses and closes", "down down enter", closed(4, &[4])),
        ("space chooses and closes", "down down space", closed(4, &[4])),
        ("alt+up chooses and closes", "down down alt-up", closed(4, &[4])),
        ("enter on the chosen option sends no change", "down enter", closed(BANANA, &[])),
        ("escape closes without choosing", "down down escape", closed(BANANA, &[])),
        ("tab chooses, closes and moves focus on", "down down tab",
            Seen { focus: Focus::Next, ..closed(4, &[4]) }),
    ];
    for (name, keys, expected) in rows {
        let (ref mut cx, view) = harness(cx, fruits(), false);
        press(cx, keys);
        assert_eq!(seen(cx, &view), expected, "{name}: {keys}");
    }
}

/// Type-ahead letters typed after APG's half-second pause start a new search.
#[gpui::test]
fn type_ahead_starts_over_after_a_pause(cx: &mut TestAppContext) {
    let (ref mut cx, view) = harness(cx, fruits(), false);
    press(cx, "g");
    cx.advance_clock(Duration::from_millis(600));
    press(cx, "k");
    assert_eq!(seen(cx, &view), open(9), "\"k\" alone, not \"gk\"");
}

/// A disabled select rejects every key.
#[gpui::test]
fn a_disabled_select_ignores_keys(cx: &mut TestAppContext) {
    for keys in ["down", "up", "enter", "space", "home", "end", "c"] {
        let (ref mut cx, view) = harness(cx, fruits(), true);
        press(cx, keys);
        let state = view.read_with(cx, |view, cx| view.state.read(cx).is_open());
        assert!(!state, "{keys}");
        assert!(
            view.read_with(cx, |view, _| view.changes.borrow().is_empty()),
            "{keys}"
        );
    }
}

/// An empty list does not open (React Aria's `allowsEmptyCollection` false, Radix): no blank box, focus stays on
/// the trigger. (It used to open an empty 2 px box.)
#[gpui::test]
fn an_empty_list(cx: &mut TestAppContext) {
    let nothing = Seen {
        open: false,
        active: None,
        selected: None,
        changes: vec![],
        focus: Focus::Select,
    };
    for keys in ["down", "enter", "space", "end", "a"] {
        let (ref mut cx, view) = harness(cx, vec![], false);
        press(cx, keys);
        assert_eq!(seen(cx, &view), nothing, "{keys}");
    }
}

/// The accessibility tree after the last frame.
fn tree(cx: &mut VisualTestContext) -> gpui::accesskit::TreeUpdate {
    cx.a11y_tree_updates().pop().expect("a tree update")
}

fn node_center(update: &gpui::accesskit::TreeUpdate, label: &str) -> Point<gpui::Pixels> {
    let bounds = update
        .nodes
        .iter()
        .find(|(_, node)| node.label() == Some(label))
        .and_then(|(_, node)| node.bounds())
        .expect("a node with that label, with bounds");
    // Node bounds are in device pixels; the test window's scale factor is 2.
    point(
        px(((bounds.x0 + bounds.x1) / 4.) as f32),
        px(((bounds.y0 + bounds.y1) / 4.) as f32),
    )
}

/// Mouse and touch: a press on the trigger opens, on an option chooses and closes, on a disabled option does
/// nothing, outside closes; a second press on the trigger closes. Rows run for a mouse click and a finger tap.
#[gpui::test]
fn presses_open_choose_and_close(cx: &mut TestAppContext) {
    type Press = fn(&mut VisualTestContext, Point<gpui::Pixels>);
    let click: Press = |cx, at| {
        cx.simulate_click(at, Default::default());
        draw(cx);
    };
    let presses: [(&str, Press); 2] = [("mouse", click), ("touch", tap)];
    // (name, labels pressed in order, expected)
    #[rustfmt::skip]
    let rows: Vec<(&str, Vec<&str>, Seen)> = vec![
        ("the trigger opens", vec!["Fruit"], open(BANANA)),
        ("the trigger again closes", vec!["Fruit", "Fruit"], closed(BANANA, &[])),
        ("an option chooses and closes", vec!["Fruit", "Cherry"], closed(4, &[4])),
        ("a disabled option is rejected", vec!["Fruit", "Blueberry"], open(BANANA)),
        ("outside closes", vec!["Fruit", "outside"], closed(BANANA, &[])),
    ];
    for (device, press) in presses {
        for (name, labels, expected) in &rows {
            let (ref mut cx, view) = harness(cx, fruits(), false);
            cx.simulate_a11y_activation();
            draw(cx);
            for label in labels {
                let at = match *label {
                    "outside" => point(px(400.), px(400.)),
                    label => node_center(&tree(cx), label),
                };
                press(cx, at);
                settle(cx);
            }
            assert_eq!(&seen(cx, &view), expected, "{device}: {name}");
        }
    }
}

/// Touch: a finger dragged up the list scrolls it and chooses nothing.
#[gpui::test]
fn a_drag_scrolls_the_list_without_choosing(cx: &mut TestAppContext) {
    let (ref mut cx, view) = harness(cx, fruits(), false);
    cx.simulate_a11y_activation();
    press(cx, "down");
    settle(cx);
    let start = node_center(&tree(cx), "Cherry");
    touch(cx, TouchPhase::Started, start);
    for step in 1..=10 {
        touch(
            cx,
            TouchPhase::Moved,
            start - point(px(0.), px(15. * step as f32)),
        );
    }
    touch(cx, TouchPhase::Ended, start - point(px(0.), px(150.)));
    settle(cx);
    let offset = view.read_with(cx, |view, cx| scroll_offset(view.state.read(cx)));
    assert!(offset.y < px(0.), "the list scrolled: {offset:?}");
    // The finger's path may move the active option (hover), but nothing is chosen and the list stays open.
    let seen = seen(cx, &view);
    assert_eq!(
        seen,
        Seen {
            active: seen.active,
            ..open(BANANA)
        }
    );
}

/// Option rows are at least the touch-target minimum tall (48 px on Linux).
#[gpui::test]
fn options_meet_the_touch_target(cx: &mut TestAppContext) {
    let (ref mut cx, _) = harness(cx, fruits(), false);
    cx.simulate_a11y_activation();
    press(cx, "down");
    settle(cx);
    let update = tree(cx);
    let heights: Vec<f64> = update
        .nodes
        .iter()
        .filter(|(_, node)| node.role() == A11yRole::ListBoxOption)
        .filter_map(|(_, node)| node.bounds())
        .map(|bounds| (bounds.y1 - bounds.y0) / 2.)
        .collect();
    assert!(!heights.is_empty());
    assert!(heights.iter().all(|&height| height >= 48.), "{heights:?}");
}

/// Closing runs the theme's motion: the list fades out before it goes, unless motion is reduced.
#[gpui::test]
fn closing_animates_unless_motion_is_reduced(cx: &mut TestAppContext) {
    // (OS reduce motion, list still drawn the frame after closing)
    for (reduce_motion, lingers) in [(false, true), (true, false)] {
        let (ref mut cx, _) = harness(cx, fruits(), false);
        cx.update(|_, cx| cx.set_reduce_motion(reduce_motion));
        cx.simulate_a11y_activation();
        press(cx, "down");
        settle(cx);
        press(cx, "escape");
        let listbox = |cx: &mut VisualTestContext| {
            tree(cx)
                .nodes
                .iter()
                .any(|(_, node)| node.role() == A11yRole::ListBox)
        };
        assert_eq!(listbox(cx), lingers, "reduce motion {reduce_motion}");
        settle(cx);
        assert!(!listbox(cx), "reduce motion {reduce_motion}: gone");
    }
}

/// Screen readers: a combobox named "Fruit" whose value is the chosen option, expanded while open; the list is a
/// labelled listbox of options with position and set size; the active option is the focus (active descendant)
/// and reads as selected; the disabled option reads as disabled.
#[gpui::test]
fn the_accessibility_tree(cx: &mut TestAppContext) {
    let (ref mut cx, _) = harness(cx, fruits(), false);
    cx.simulate_a11y_activation();
    draw(cx);

    let update = tree(cx);
    let combobox = update
        .nodes
        .iter()
        .find(|(_, node)| node.role() == A11yRole::ComboBox)
        .map(|(id, node)| (*id, node.clone()))
        .expect("a combobox node");
    assert_eq!(combobox.1.label(), Some("Fruit"));
    assert_eq!(combobox.1.value(), Some("Banana"));
    assert_eq!(combobox.1.is_expanded(), Some(false));
    assert_eq!(combobox.1.author_id(), Some("fruit"));
    assert!(combobox.1.supports_action(gpui::accesskit::Action::Click));
    assert_eq!(update.focus, combobox.0, "the select has focus");

    for (keys, active) in [("down", "Banana"), ("down", "Cherry")] {
        press(cx, keys);
        settle(cx);
        let update = tree(cx);
        let find = |label: &str| {
            update
                .nodes
                .iter()
                .find(|(_, node)| node.label() == Some(label))
                .map(|(id, node)| (*id, node.clone()))
                .expect("a node with that label")
        };
        assert_eq!(find("Fruit").1.is_expanded(), Some(true));
        let listbox = update
            .nodes
            .iter()
            .find(|(_, node)| node.role() == A11yRole::ListBox)
            .expect("a listbox");
        assert_eq!(listbox.1.label(), Some("Fruit"));
        assert_eq!(listbox.1.author_id(), Some("fruit-listbox"));
        let (active_id, active_node) = find(active);
        assert_eq!(update.focus, active_id, "{active} is the active descendant");
        assert_eq!(active_node.role(), A11yRole::ListBoxOption);
        assert_eq!(active_node.is_selected(), Some(true));
        // GPUI lifts the options' set size onto their container.
        assert_eq!(listbox.1.size_of_set(), Some(14));
        let (_, apple) = find("Apple");
        assert_eq!(
            apple.position_in_set(),
            Some(0),
            "AccessKit counts from 0 (ARIA position 1)"
        );
        assert_eq!(apple.is_selected(), Some(false));
        assert_eq!(apple.author_id(), Some("fruit-option-0"));
        assert!(find("Blueberry").1.is_disabled());
    }
}

/// How far the list is scrolled (negative: down).
fn scroll_offset(state: &SelectState) -> Point<gpui::Pixels> {
    state.surface.scroll.0.borrow().base_handle.offset()
}

/// APG and React Aria's `useTypeSelect`: Space while a type-ahead search runs is part of the search ("New York");
/// after the pause, or with no search, Space chooses. (Space used to always choose.)
#[gpui::test]
fn space_extends_a_running_search(cx: &mut TestAppContext) {
    let cities = || {
        ["Newark", "New Delhi", "Nairobi", "New York"]
            .map(SelectItem::new)
            .to_vec()
    };
    #[rustfmt::skip]
    let rows: Vec<(&str, &str, Seen)> = vec![
        ("space within the search types", "n e w space y", open(3)),
        ("then enter chooses the match", "n e w space y enter", closed(3, &[3])),
        ("space with no search chooses", "down space", closed(BANANA, &[])),
    ];
    for (name, keys, expected) in rows {
        let (ref mut cx, view) = harness(cx, cities(), false);
        press(cx, keys);
        assert_eq!(seen(cx, &view), expected, "{name}: {keys}");
    }
    let (ref mut cx, view) = harness(cx, cities(), false);
    press(cx, "n");
    cx.advance_clock(Duration::from_millis(600));
    press(cx, "space");
    assert_eq!(
        seen(cx, &view),
        closed(0, &[0]),
        "space after the pause chooses"
    );
}

/// Keys and opening scroll the active option into view; hovering a half-visible row does not scroll the list
/// under a still pointer (React Aria scrolls on keyboard moves only). The hover row failed before.
#[gpui::test]
fn only_keys_scroll_the_active_option_into_view(cx: &mut TestAppContext) {
    let offset = |cx: &mut VisualTestContext, view: &Entity<Harness>| {
        view.read_with(cx, |view, cx| scroll_offset(view.state.read(cx)).y)
    };
    // Down from Banana past the bottom of the 320 px list (rows are 48 px).
    let (ref mut cx, view) = harness(cx, fruits(), false);
    press(cx, "down");
    settle(cx);
    assert_eq!(offset(cx, &view), px(0.), "Banana is in view");
    press(cx, "down down down down down down");
    settle(cx);
    assert!(offset(cx, &view) < px(0.), "Down past the bottom scrolls");

    // End opens on the last option, scrolled to the bottom; the top row is cut off.
    let (ref mut cx, view) = harness(cx, fruits(), false);
    cx.simulate_a11y_activation();
    press(cx, "end");
    settle(cx);
    let at_end = offset(cx, &view);
    assert!(at_end < px(0.), "End scrolls the last option into view");
    let update = tree(cx);
    let listbox_top = update
        .nodes
        .iter()
        .find(|(_, node)| node.role() == A11yRole::ListBox)
        .and_then(|(_, node)| node.bounds())
        .expect("the listbox's bounds")
        .y0;
    let (top_label, top) = update
        .nodes
        .iter()
        .filter(|(_, node)| node.role() == A11yRole::ListBoxOption)
        .filter_map(|(_, node)| Some((node.label()?.to_owned(), node.bounds()?)))
        .filter(|(_, bounds)| bounds.y1 > listbox_top)
        .min_by(|a, b| a.1.y0.total_cmp(&b.1.y0))
        .expect("a visible option");
    // Inside the visible part of the cut-off top row (bounds are device pixels, scale 2).
    let y = (top.y1 + top.y0.max(listbox_top)) / 4.;
    let x = (top.x0 + top.x1) / 4.;
    cx.simulate_mouse_move(point(px(x as f32), px(y as f32)), None, Default::default());
    settle(cx);
    let active = view.read_with(cx, |view, cx| view.state.read(cx).active_index());
    assert_eq!(
        active.map(|ix| FRUITS[ix]),
        Some(top_label.as_str()),
        "hover moves the active option"
    );
    assert_eq!(offset(cx, &view), at_end, "hover does not scroll");
}

/// gpui-kit's `set_selected_value`: the choice is kept by value when the options change, and cleared when no option
/// has it; no change events. (Kept by index, it used to land on another option.)
#[gpui::test]
fn the_choice_is_kept_by_value(cx: &mut TestAppContext) {
    let mut reversed = fruits();
    reversed.reverse();
    let without_banana: Vec<SelectItem> = fruits()
        .into_iter()
        .filter(|item| item.label != "Banana")
        .collect();
    let rows: [(&str, Vec<SelectItem>, Option<usize>); 2] = [
        ("reordered: follows Banana", reversed, Some(13 - BANANA)),
        ("Banana gone: nothing chosen", without_banana, None),
    ];
    for (name, items, selected) in rows {
        let (ref mut cx, view) = harness(cx, fruits(), false);
        cx.update(|window, cx| {
            let state = view.read(cx).state.clone();
            state.update(cx, |state, cx| state.set_items(items, window, cx));
        });
        let now = view.read_with(cx, |view, cx| {
            (
                view.state.read(cx).selected_index(),
                view.changes.borrow().clone(),
            )
        });
        assert_eq!(now, (selected, vec![]), "{name}");
    }
    let (ref mut cx, view) = harness(cx, fruits(), false);
    cx.update(|_, cx| {
        let state = view.read(cx).state.clone();
        state.update(cx, |state, cx| state.set_selected_value("Kiwi", cx));
    });
    let value = view.read_with(cx, |view, cx| view.state.read(cx).selected_value().cloned());
    assert_eq!(value.as_deref(), Some("Kiwi"), "set_selected_value");
}

/// gpui-kit's `cleanable`: a ✕ (a touch-sized button named "Clear") clears the choice and sends `Change(None)`, by
/// mouse or touch, without opening the list.
#[gpui::test]
fn the_clear_button_clears(cx: &mut TestAppContext) {
    type Press = fn(&mut VisualTestContext, Point<gpui::Pixels>);
    let click: Press = |cx, at| {
        cx.simulate_click(at, Default::default());
        draw(cx);
    };
    let presses: [(&str, Press); 2] = [("mouse", click), ("touch", tap)];
    for (device, press) in presses {
        let (ref mut cx, view) =
            harness_with(cx, fruits(), |select| select.cleanable(true), px(0.));
        cx.simulate_a11y_activation();
        draw(cx);
        let update = tree(cx);
        let (_, button) = update
            .nodes
            .iter()
            .find(|(_, node)| node.label() == Some("Clear"))
            .expect("a Clear button");
        assert_eq!(button.role(), A11yRole::Button, "{device}");
        let bounds = button.bounds().expect("bounds");
        assert!((bounds.x1 - bounds.x0) / 2. >= 48., "{device}: touch-sized");
        press(cx, node_center(&update, "Clear"));
        settle(cx);
        let seen = seen(cx, &view);
        assert_eq!(
            (seen.open, seen.selected, seen.changes),
            (false, None, vec![None]),
            "{device}"
        );
        let update = tree(cx);
        assert!(
            !update
                .nodes
                .iter()
                .any(|(_, node)| node.label() == Some("Clear")),
            "{device}: nothing left to clear"
        );
    }
}

/// gpui-kit's loading rows: a loading select opens even while empty and shows a "Loading…" progress row; when the
/// options arrive it goes and the list stays open.
#[gpui::test]
fn a_loading_list_shows_a_loading_row(cx: &mut TestAppContext) {
    let (ref mut cx, view) = harness(cx, vec![], false);
    let state = view.read_with(cx, |view, _| view.state.clone());
    cx.update(|window, cx| state.update(cx, |state, cx| state.set_loading(true, window, cx)));
    cx.simulate_a11y_activation();
    press(cx, "down");
    settle(cx);
    let has_loading_row = |cx: &mut VisualTestContext| {
        tree(cx).nodes.iter().any(|(_, node)| {
            node.role() == A11yRole::ProgressIndicator && node.label() == Some("Loading…")
        })
    };
    assert!(has_loading_row(cx), "a loading row");
    let busy = tree(cx)
        .nodes
        .iter()
        .any(|(_, node)| node.role() == A11yRole::ListBox && node.is_busy());
    assert!(busy, "the listbox reads as busy");
    assert!(state.read_with(cx, |state, _| state.is_open()));
    cx.update(|window, cx| {
        state.update(cx, |state, cx| {
            state.set_items(fruits(), window, cx);
            state.set_loading(false, window, cx);
        })
    });
    settle(cx);
    assert!(!has_loading_row(cx), "the loading row goes");
    assert_eq!(seen(cx, &view).active, Some(0));
}

/// gpui-kit's `SelectGroup`: a group header (a labelled group, not an option) where a group starts; keys move over
/// options only, positions count options only; a description is the option's description.
#[gpui::test]
fn groups_headers_and_descriptions(cx: &mut TestAppContext) {
    let items = vec![
        SelectItem::new("Apple").group("Fruit").description("Crisp"),
        SelectItem::new("Banana").group("Fruit"),
        SelectItem::new("Carrot").group("Vegetables").icon("🥕"),
    ];
    let (ref mut cx, view) = harness(cx, items, false);
    cx.simulate_a11y_activation();
    press(cx, "down down");
    settle(cx);
    assert_eq!(
        seen(cx, &view).active,
        Some(2),
        "Down from Banana lands on Carrot"
    );
    let update = tree(cx);
    let groups: Vec<&str> = update
        .nodes
        .iter()
        .filter(|(_, node)| node.role() == A11yRole::Group)
        .filter_map(|(_, node)| node.label())
        .collect();
    assert!(
        groups.contains(&"Fruit") && groups.contains(&"Vegetables"),
        "{groups:?}"
    );
    let find = |label: &str| {
        update
            .nodes
            .iter()
            .find(|(_, node)| node.role() == A11yRole::ListBoxOption && node.label() == Some(label))
            .map(|(_, node)| node.clone())
            .expect("an option")
    };
    assert_eq!(find("Carrot").position_in_set(), Some(2));
    assert_eq!(find("Apple").description(), Some("Crisp"));
}

/// Only the rows in view are built (GPUI's `uniform_list`): a thousand options make a few option nodes, numbered
/// against the thousand; End reaches the last.
#[gpui::test]
fn a_long_list_builds_only_the_rows_in_view(cx: &mut TestAppContext) {
    let items: Vec<SelectItem> = (0..1000)
        .map(|n| SelectItem::new(format!("Item {n}")))
        .collect();
    let (ref mut cx, _) = harness(cx, items, false);
    cx.simulate_a11y_activation();
    press(cx, "end");
    settle(cx);
    let update = tree(cx);
    let options: Vec<_> = update
        .nodes
        .iter()
        .filter(|(_, node)| node.role() == A11yRole::ListBoxOption)
        .map(|(_, node)| node.clone())
        .collect();
    assert!(options.len() < 20, "{} option nodes", options.len());
    let last = options
        .iter()
        .find(|node| node.label() == Some("Item 999"))
        .expect("the last option is drawn");
    assert_eq!(last.position_in_set(), Some(999));
}

/// The list's height: the theme's 320 px, a per-select `menu_max_height`, or the room left in the window, whichever
/// is least; near the window's bottom it opens above the trigger.
#[gpui::test]
fn the_list_fits_the_room(cx: &mut TestAppContext) {
    let short: Configure = |select| select.menu_max_height(px(150.));
    let plain: Configure = |select| select;
    // (name, configure, space above, at most this tall, opens above)
    #[rustfmt::skip]
    let rows: [(&str, Configure, f32, f64, bool); 3] = [
        ("the theme's max height", plain, 0., 322., false),
        ("a per-select max height", short, 0., 152., false),
        ("near the bottom: above", plain, 900., 322., true),
    ];
    for (name, configure, top, at_most, above) in rows {
        let (ref mut cx, _) = harness_with(cx, fruits(), configure, px(top));
        cx.simulate_a11y_activation();
        press(cx, "down");
        settle(cx);
        let update = tree(cx);
        let bounds = |role| {
            update
                .nodes
                .iter()
                .find(|(_, node)| node.role() == role)
                .and_then(|(_, node)| node.bounds())
                .expect("bounds")
        };
        let (list, combobox) = (bounds(A11yRole::ListBox), bounds(A11yRole::ComboBox));
        let height = (list.y1 - list.y0) / 2.;
        assert!(height <= at_most && height > 100., "{name}: {height}");
        // The list keeps off the drawn trigger, over the invisible room round it.
        assert_eq!(list.y0 < combobox.y0, above, "{name}");
    }
}

/// React Aria's `useSelect` field: the description, or while invalid the error, is the combobox's description;
/// invalid and required reach screen readers; the combobox says it opens a listbox and, while open, controls it.
#[gpui::test]
fn form_state_and_popup_relations(cx: &mut TestAppContext) {
    let described: Configure = |select| select.description("Pick one").required(true);
    let invalid: Configure = |select| {
        select
            .description("Pick one")
            .invalid(true)
            .error("Required")
    };
    #[rustfmt::skip]
    let rows: [(&str, Configure, &str, bool, bool); 2] = [
        ("description", described, "Pick one", false, true),
        ("invalid: the error", invalid, "Required", true, false),
    ];
    for (name, configure, description, is_invalid, required) in rows {
        let (ref mut cx, _) = harness_with(cx, fruits(), configure, px(0.));
        cx.simulate_a11y_activation();
        press(cx, "down");
        settle(cx);
        let update = tree(cx);
        let (_, combobox) = update
            .nodes
            .iter()
            .find(|(_, node)| node.role() == A11yRole::ComboBox)
            .expect("a combobox");
        assert_eq!(combobox.description(), Some(description), "{name}");
        assert_eq!(combobox.invalid().is_some(), is_invalid, "{name}");
        assert_eq!(combobox.is_required(), required, "{name}");
        assert_eq!(
            combobox.has_popup(),
            Some(gpui::accesskit::HasPopup::Listbox),
            "{name}"
        );
        let listbox = update
            .nodes
            .iter()
            .find(|(_, node)| node.role() == A11yRole::ListBox)
            .map(|(id, _)| *id)
            .expect("a listbox");
        assert_eq!(combobox.controls(), &[listbox], "{name}");
    }
}

/// Right-to-left: the trigger is mirrored, so its ✕ sits at the start, on the left.
#[gpui::test]
fn right_to_left_mirrors_the_trigger(cx: &mut TestAppContext) {
    for (direction, clear_left) in [(LayoutDirection::Ltr, false), (LayoutDirection::Rtl, true)] {
        let (ref mut cx, _) = harness_with(cx, fruits(), |select| select.cleanable(true), px(0.));
        cx.update(|_, cx| direction.set_global(cx));
        cx.simulate_a11y_activation();
        draw(cx);
        let update = tree(cx);
        let clear = node_center(&update, "Clear").x;
        let trigger = node_center(&update, "Fruit").x;
        assert_eq!(clear < trigger, clear_left, "{direction:?}");
    }
}

/// The on-screen keyboard (window insets) leaves 232 px under the trigger: the list caps there and scrolls.
#[gpui::test]
fn the_list_keeps_clear_of_the_keyboard(cx: &mut TestAppContext) {
    let (ref mut cx, _) = harness(cx, fruits(), false);
    cx.simulate_insets_change(gpui::WindowInsets {
        ime: gpui::Edges {
            bottom: px(800.),
            ..Default::default()
        },
        ..Default::default()
    });
    cx.simulate_a11y_activation();
    press(cx, "down");
    settle(cx);
    let update = tree(cx);
    let list = update
        .nodes
        .iter()
        .find(|(_, node)| node.role() == A11yRole::ListBox)
        .and_then(|(_, node)| node.bounds())
        .expect("a listbox");
    assert!(list.y1 / 2. <= 280., "above the keyboard: {}", list.y1 / 2.);
    assert!((list.y1 - list.y0) / 2. > 100., "still a list");
}

/// The styling contract (docs/widgets-styling.md): a root style, a part style, a part × state style and a motion
/// override each take effect. Sizes are read from the accessibility tree's bounds.
#[gpui::test]
fn styles_and_motion_take_effect(cx: &mut TestAppContext) {
    let wide: Configure = |select| select.w(px(300.));
    let surface: Configure = |select| select.part(SelectPart::Surface, |style| style.w(px(260.)));
    let open_trigger: Configure =
        |select| select.part_state(SelectPart::Trigger, State::Open, |style| style.h(px(64.)));
    // (name, configure, keys, node, its width (else height), expected)
    #[rustfmt::skip]
    let rows: [(&str, Configure, &str, A11yRole, bool, f64); 4] = [
        ("root: the outer box's width", wide, "escape", A11yRole::ComboBox, true, 300.),
        ("part: the surface's width", surface, "down", A11yRole::ListBox, true, 260.),
        ("part × state: the open trigger's height", open_trigger, "down", A11yRole::ComboBox, false, 64.),
        ("part × state: not while closed", open_trigger, "escape", A11yRole::ComboBox, false, 48.),
    ];
    for (name, configure, keys, role, wide, expected) in rows {
        let (ref mut cx, _) = harness_with(cx, fruits(), configure, px(0.));
        cx.simulate_a11y_activation();
        press(cx, keys);
        settle(cx);
        let bounds = tree(cx)
            .nodes
            .iter()
            .find(|(_, node)| node.role() == role)
            .and_then(|(_, node)| node.bounds())
            .expect("a node with bounds");
        // Device pixels; the test window's scale factor is 2.
        let measured = match wide {
            true => (bounds.x1 - bounds.x0) / 2.,
            false => (bounds.y1 - bounds.y0) / 2.,
        };
        assert_eq!(measured, expected, "{name}");
    }

    // Motion: a slow close keeps the list on screen past the theme's close.
    let slow: Configure = |select| {
        select.motion(|motion| {
            motion.close(parallax_motion::Timing::new(
                Duration::from_secs(2),
                parallax_motion::Curves::LINEAR,
            ))
        })
    };
    let plain: Configure = |select| select;
    for (name, configure, lingers) in [("theme close", plain, false), ("a 2 s close", slow, true)] {
        let (ref mut cx, _) = harness_with(cx, fruits(), configure, px(0.));
        cx.simulate_a11y_activation();
        press(cx, "down");
        settle(cx);
        press(cx, "escape");
        settle(cx);
        let listbox = tree(cx)
            .nodes
            .iter()
            .any(|(_, node)| node.role() == A11yRole::ListBox);
        assert_eq!(listbox, lingers, "{name}");
    }
}

/// The theme sheet (docs/widgets-styling.md): a row in `theme.styles.select` takes effect, and the app's own row beats
/// it. (name, configure, the listbox's width)
#[gpui::test]
fn a_theme_sheet_row_takes_effect_and_an_app_row_beats_it(cx: &mut TestAppContext) {
    let rows: [(&str, Configure, f64); 2] = [
        ("the sheet's row", |select| select, 260.),
        (
            "the app's row beats it",
            |select| select.part(SelectPart::Surface, |style| style.w(px(280.))),
            280.,
        ),
    ];
    for (name, configure, width) in rows {
        let (ref mut cx, _) = harness_with(cx, fruits(), configure, px(0.));
        redraw_with_sheet(cx, |s| crate::ThemeStyles {
            select: s
                .select
                .part(SelectPart::Surface, |style| style.w(px(260.))),
            ..s
        });
        cx.simulate_a11y_activation();
        press(cx, "down");
        settle(cx);
        let bounds = tree(cx)
            .nodes
            .iter()
            .find(|(_, node)| node.role() == A11yRole::ListBox)
            .and_then(|(_, node)| node.bounds())
            .expect("a listbox");
        // Device pixels; the test window's scale factor is 2.
        assert_eq!((bounds.x1 - bounds.x0) / 2., width, "{name}");
    }
}

/// G27 and G9: with `parts.pill` the chosen option shows the pill; with `parts.menu_open` the list grows from its anchor
/// and still lays out at full size. (name, pill on, grows)
#[gpui::test]
fn the_chosen_option_shows_the_pill_and_the_list_grows_from_its_anchor(cx: &mut TestAppContext) {
    use crate::part_tokens::MenuOpen;
    let rows = [
        ("default look", false, false),
        ("pill", true, false),
        ("grows", false, true),
        ("both", true, true),
    ];
    for (name, pill, grows) in rows {
        let (ref mut cx, _) = harness(cx, fruits(), false);
        cx.update(|window, cx| {
            let mut theme = cx.theme().clone();
            theme.parts.pill.enabled = pill;
            theme.parts.menu_open = if grows {
                MenuOpen::FromAnchor { start_scale: 0.8 }
            } else {
                MenuOpen::InPlace
            };
            theme.set(cx);
            window.draw(cx).clear(cx);
        });
        cx.simulate_a11y_activation();
        press(cx, "down");
        settle(cx);
        let option = node_center(&tree(cx), "Banana");
        assert!(option.y > px(0.), "{name}: the list is laid out");
        assert_eq!(cx.debug_bounds("selection-pill").is_some(), pill, "{name}");
    }
}
