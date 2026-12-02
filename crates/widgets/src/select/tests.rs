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
    button::tests::{tap, touch},
    test_support::init_with_theme,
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

struct Harness {
    state: Entity<SelectState>,
    disabled: bool,
    after: FocusHandle,
    changes: Rc<RefCell<Vec<Option<usize>>>>,
    _subscription: gpui::Subscription,
}

impl Render for Harness {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div()
            .flex()
            .flex_col()
            .child(
                Select::new("fruit", &self.state)
                    .label("Fruit")
                    .placeholder("Pick a fruit")
                    .accessibility_id("fruit")
                    .disabled(self.disabled)
                    .w(px(200.)),
            )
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
    cx.executor().advance_clock(SETTLE);
    cx.run_until_parked();
    draw(cx);
    draw(cx);
}

/// A window with the fruit select, Banana chosen, focused (unless `disabled`).
fn harness(
    cx: &mut TestAppContext,
    items: Vec<SelectItem>,
    disabled: bool,
) -> (&mut VisualTestContext, Entity<Harness>) {
    cx.update(init_with_theme);
    let selected = (!items.is_empty()).then_some(BANANA);
    let (view, cx) = cx.add_window_view(move |_, cx| {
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
            disabled,
            after: cx.focus_handle(),
            changes,
            _subscription: subscription,
        }
    });
    draw(cx);
    cx.update(|window, cx| {
        let focus = view.read(cx).state.focus_handle(cx);
        focus.focus(window, cx);
    });
    draw(cx);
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
        let (cx, view) = harness(cx, fruits(), false);
        press(cx, keys);
        assert_eq!(seen(cx, &view), expected, "{name}: {keys}");
    }
}

/// Type-ahead letters typed after APG's half-second pause start a new search.
#[gpui::test]
fn type_ahead_starts_over_after_a_pause(cx: &mut TestAppContext) {
    let (cx, view) = harness(cx, fruits(), false);
    press(cx, "g");
    cx.executor().advance_clock(Duration::from_millis(600));
    press(cx, "k");
    assert_eq!(seen(cx, &view), open(9), "\"k\" alone, not \"gk\"");
}

/// A disabled select rejects every key.
#[gpui::test]
fn a_disabled_select_ignores_keys(cx: &mut TestAppContext) {
    for keys in ["down", "up", "enter", "space", "home", "end", "c"] {
        let (cx, view) = harness(cx, fruits(), true);
        press(cx, keys);
        let state = view.read_with(cx, |view, cx| view.state.read(cx).is_open());
        assert!(!state, "{keys}");
        assert!(
            view.read_with(cx, |view, _| view.changes.borrow().is_empty()),
            "{keys}"
        );
    }
}

/// An empty list opens with nothing active; moves stay; Enter closes without choosing.
#[gpui::test]
fn an_empty_list(cx: &mut TestAppContext) {
    let nothing = |open| Seen {
        open,
        active: None,
        selected: None,
        changes: vec![],
        focus: if open { Focus::List } else { Focus::Select },
    };
    let rows = [
        ("down opens", "down", nothing(true)),
        ("end stays", "down end", nothing(true)),
        ("a letter opens", "a", nothing(true)),
        ("enter closes", "down enter", nothing(false)),
    ];
    for (name, keys, expected) in rows {
        let (cx, view) = harness(cx, vec![], false);
        press(cx, keys);
        assert_eq!(seen(cx, &view), expected, "{name}");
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
            let (cx, view) = harness(cx, fruits(), false);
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
    let (cx, view) = harness(cx, fruits(), false);
    cx.simulate_a11y_activation();
    press(cx, "down");
    settle(cx);
    let start = node_center(&tree(cx), "Elderberry");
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
    let (cx, _) = harness(cx, fruits(), false);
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
        let (cx, _) = harness(cx, fruits(), false);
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
    let (cx, _) = harness(cx, fruits(), false);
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
