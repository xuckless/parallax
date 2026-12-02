//! Menu tests: the navigation, Right/Left and type-ahead tables (component popup_menu.rs's `select_down`/`select_up`
//! rules and the WAI-ARIA menu pattern), then the dropdown and context menu driven by keyboard, mouse, touch and a
//! screen reader on GPUI's test platform.

use std::{cell::RefCell, rc::Rc, time::Duration};

use gpui::{
    Context, FocusHandle, Modifiers, MouseButton, PointerDevice, Render, TestAppContext,
    TouchEvent, TouchId, VisualTestContext, accesskit::Role as A11yRole, point, px,
};

use super::*;
use crate::{
    button::tests::{press, tap},
    test_support::init_with_theme,
};

fn items(labels: &[(&str, bool)]) -> Vec<MenuItem> {
    labels
        .iter()
        .map(|(label, choosable)| match (*label, choosable) {
            ("-", _) => MenuItem::separator(),
            (label, true) => MenuItem::new(label.to_string()),
            (label, false) => MenuItem::new(label.to_string()).disabled(true),
        })
        .collect()
}

#[test]
fn navigation_skips_what_cannot_be_chosen_and_wraps() {
    // Rows: 0 Cut, 1 separator, 2 Copy (disabled), 3 Paste, 4 Delete.
    let menu = items(&[
        ("Cut", true),
        ("-", true),
        ("Copy", false),
        ("Paste", true),
        ("Delete", true),
    ]);
    let rows: [(&str, Option<usize>, Nav, Option<usize>); 10] = [
        (
            "down from nothing is the first row",
            None,
            Nav::Next,
            Some(0),
        ),
        ("up from nothing is the last row", None, Nav::Prev, Some(4)),
        (
            "down skips the separator and the disabled row",
            Some(0),
            Nav::Next,
            Some(3),
        ),
        ("up skips them too", Some(3), Nav::Prev, Some(0)),
        (
            "down from the last wraps to the first",
            Some(4),
            Nav::Next,
            Some(0),
        ),
        (
            "up from the first wraps to the last",
            Some(0),
            Nav::Prev,
            Some(4),
        ),
        ("home", Some(3), Nav::First, Some(0)),
        ("end", Some(0), Nav::Last, Some(4)),
        ("home from nothing", None, Nav::First, Some(0)),
        ("end from nothing", None, Nav::Last, Some(4)),
    ];
    for (name, from, nav, expected) in rows {
        assert_eq!(navigate(&menu, from, nav), expected, "{name}");
    }
    let empty = items(&[("-", true), ("Gone", false)]);
    assert_eq!(navigate(&empty, None, Nav::Next), None, "nothing to choose");
}

#[test]
fn right_and_left_open_toward_the_end_edge() {
    let rows = [
        ("LTR right opens", true, false, Horizontal::Open),
        ("LTR left closes", false, false, Horizontal::Close),
        ("RTL left opens", false, true, Horizontal::Open),
        ("RTL right closes", true, true, Horizontal::Close),
    ];
    for (name, right, rtl, expected) in rows {
        assert_eq!(horizontal(right, rtl), expected, "{name}");
    }
}

/// (name, highlighted row, keys typed at milliseconds, expected row)
type TypeAheadRow = (
    &'static str,
    Option<usize>,
    &'static [(&'static str, u64)],
    Option<usize>,
);

#[test]
fn type_ahead_matches_label_starts() {
    let menu = items(&[
        ("Copy", true),
        ("Cut", true),
        ("Paste", true),
        ("Close", false),
        ("Cancel", true),
    ]);
    let now = Instant::now();
    let later = |ms| now + Duration::from_millis(ms);
    // (name, highlighted, keys typed at times, expected row)
    let rows: [TypeAheadRow; 6] = [
        ("a letter finds the first match", None, &[("p", 0)], Some(2)),
        (
            "the same letter again moves to the next match",
            Some(0),
            &[("c", 0)],
            Some(1),
        ),
        (
            "disabled rows are skipped, the search wraps",
            Some(1),
            &[("c", 0)],
            Some(4),
        ),
        (
            "letters typed quickly add up",
            None,
            &[("c", 0), ("u", 100)],
            Some(1),
        ),
        (
            "a pause starts a new search",
            Some(2),
            &[("c", 0), ("p", 900)],
            Some(2),
        ),
        ("upper case matches too", None, &[("P", 0)], Some(2)),
    ];
    for (name, from, keys, expected) in rows {
        let mut search = TypeAhead::default();
        let mut found = None;
        for (key, at) in keys {
            let query = search.push(key, later(*at)).to_owned();
            found = type_ahead(&menu, from, &query);
        }
        assert_eq!(found, expected, "{name}");
    }
    let mut search = TypeAhead::default();
    let query = search.push("z", now).to_owned();
    assert_eq!(
        type_ahead(&menu, Some(0), &query),
        None,
        "no match leaves it"
    );
}

/// A window with a dropdown menu ("Edit") whose items record what was chosen, and a context menu region below.
struct Harness {
    trigger: FocusHandle,
    region: FocusHandle,
    chosen: Rc<RefCell<Vec<&'static str>>>,
    wrap: bool,
}

impl Render for Harness {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let pick = |label: &'static str| {
            let chosen = self.chosen.clone();
            move |_: &mut Window, _: &mut App| chosen.borrow_mut().push(label)
        };
        let edit = || {
            [
                MenuItem::new("Cut")
                    .shortcut("Ctrl+X")
                    .on_select(pick("Cut")),
                MenuItem::new("Copy").disabled(true),
                MenuItem::new("Paste").on_select(pick("Paste")),
                MenuItem::separator(),
                MenuItem::label("View"),
                MenuItem::checkbox("Wrap", self.wrap).on_select(pick("Wrap")),
                MenuItem::radio("Spaces", true),
                MenuItem::submenu(
                    "Share",
                    [
                        MenuItem::new("Mail").on_select(pick("Mail")),
                        MenuItem::new("Print").on_select(pick("Print")),
                    ],
                ),
            ]
        };
        div()
            .size_full()
            .flex()
            .flex_col()
            .child(
                DropdownMenu::new("edit")
                    .label("Edit")
                    .accessibility_id("edit-menu")
                    .trigger(
                        Button::new("edit-button")
                            .debug_selector(|| "edit-button".into())
                            .track_focus(&self.trigger)
                            .accessibility_label("Edit")
                            .child("Edit"),
                    )
                    .items(edit()),
            )
            .child(div().h(px(200.)))
            .child(
                div().pl(px(200.)).child(
                    ContextMenu::new("region")
                        .label("Region")
                        .child(
                            div()
                                .id("region-child")
                                .debug_selector(|| "region".into())
                                .track_focus(&self.region)
                                .size(px(100.)),
                        )
                        .items(edit()),
                ),
            )
    }
}

fn harness(
    cx: &mut TestAppContext,
) -> (
    &mut VisualTestContext,
    FocusHandle,
    Rc<RefCell<Vec<&'static str>>>,
) {
    cx.update(init_with_theme);
    let trigger = cx.update(|cx| cx.focus_handle());
    let chosen = Rc::new(RefCell::new(Vec::new()));
    let (_, cx) = cx.add_window_view({
        let (trigger, chosen) = (trigger.clone(), chosen.clone());
        move |_, cx| Harness {
            trigger,
            region: cx.focus_handle(),
            chosen,
            wrap: false,
        }
    });
    cx.simulate_resize(gpui::size(px(800.), px(600.)));
    draw(cx);
    (cx, trigger, chosen)
}

fn draw(cx: &mut VisualTestContext) {
    cx.run_until_parked();
    cx.update(|window, cx| window.draw(cx).clear(cx));
}

fn settle(cx: &mut VisualTestContext) {
    cx.executor().advance_clock(Duration::from_millis(400));
    draw(cx);
    draw(cx);
}

fn path(cx: &mut VisualTestContext, bounds_of: &'static str) -> bool {
    cx.debug_bounds(bounds_of).is_some()
}

fn center(cx: &mut VisualTestContext, selector: &'static str) -> Point<Pixels> {
    cx.debug_bounds(selector).expect(selector).center()
}

fn focus_trigger(cx: &mut VisualTestContext, trigger: &FocusHandle) {
    cx.update(|window, cx| {
        trigger.focus(window, cx);
        window.draw(cx).clear(cx);
    });
}

/// WAI-ARIA menu button: Down opens on the first row, arrows move, Right opens a submenu on its first row, Escape
/// closes one level, then the menu, and focus returns to the button.
#[gpui::test]
fn keyboard_walks_the_menu_and_its_submenu(cx: &mut TestAppContext) {
    let (cx, trigger, chosen) = harness(cx);
    focus_trigger(cx, &trigger);

    let steps: [(&str, &[&str], Option<&'static str>); 8] = [
        (
            "down opens on the first row",
            &["down"],
            Some("menu-item:Cut"),
        ),
        (
            "down skips the disabled row",
            &["down"],
            Some("menu-item:Paste"),
        ),
        (
            "end goes to the last row",
            &["end"],
            Some("menu-item:Share"),
        ),
        ("home back to the first", &["home"], Some("menu-item:Cut")),
        ("up wraps to the last", &["up"], Some("menu-item:Share")),
        (
            "right opens the submenu",
            &["right"],
            Some("menu-item:Mail"),
        ),
        (
            "escape closes only the submenu",
            &["escape"],
            Some("menu-item:Share"),
        ),
        ("escape closes the menu", &["escape"], None),
    ];
    for (name, keys, shown) in steps {
        for key in keys {
            cx.simulate_keystrokes(key);
        }
        settle(cx);
        match shown {
            Some(row) => assert!(path(cx, row), "{name}: {row} drawn"),
            None => assert!(!path(cx, "menu-level-0"), "{name}: menu gone"),
        }
    }
    cx.update(|window, _| assert!(trigger.is_focused(window), "focus returns to the button"));
    assert!(chosen.borrow().is_empty(), "nothing chosen yet");

    press(cx, "enter");
    settle(cx);
    assert!(path(cx, "menu-level-0"), "Enter on the button opens it");
    cx.simulate_keystrokes("down enter");
    settle(cx);
    assert_eq!(
        *chosen.borrow(),
        ["Paste"],
        "Enter chooses the highlighted row"
    );
    assert!(!path(cx, "menu-level-0"), "and closes the menu");
    cx.update(|window, _| assert!(trigger.is_focused(window)));

    cx.simulate_keystrokes("up left right enter");
    settle(cx);
    assert_eq!(
        *chosen.borrow(),
        ["Paste", "Mail"],
        "a submenu row runs its command"
    );
}

#[gpui::test]
fn typing_moves_to_a_matching_row(cx: &mut TestAppContext) {
    let (cx, trigger, chosen) = harness(cx);
    focus_trigger(cx, &trigger);
    cx.simulate_keystrokes("down p enter");
    settle(cx);
    assert_eq!(*chosen.borrow(), ["Paste"]);
}

#[gpui::test]
fn right_to_left_mirrors_the_submenu_keys(cx: &mut TestAppContext) {
    let (cx, trigger, chosen) = harness(cx);
    cx.update(|_, cx| LayoutDirection::Rtl.set_global(cx));
    focus_trigger(cx, &trigger);
    cx.simulate_keystrokes("up right");
    settle(cx);
    assert!(
        !path(cx, "menu-item:Mail"),
        "right does not open a submenu in RTL"
    );
    cx.simulate_keystrokes("left");
    settle(cx);
    assert!(path(cx, "menu-item:Mail"), "left does");
    cx.simulate_keystrokes("right");
    settle(cx);
    assert!(!path(cx, "menu-item:Mail"), "right closes it");
    assert!(chosen.borrow().is_empty());
}

/// Mouse: a click opens, hovering a submenu row opens it, a click chooses, a press outside closes.
#[gpui::test]
fn the_mouse_opens_chooses_and_dismisses(cx: &mut TestAppContext) {
    let (cx, _, chosen) = harness(cx);
    let button = center(cx, "edit-button");
    cx.simulate_click(button, Modifiers::default());
    settle(cx);
    assert!(path(cx, "menu-level-0"), "click opens");

    let share = center(cx, "menu-item:Share");
    cx.simulate_mouse_move(share, None, Modifiers::default());
    settle(cx);
    assert!(path(cx, "menu-item:Print"), "hover opens the submenu");
    let print = center(cx, "menu-item:Print");
    cx.simulate_mouse_move(print, None, Modifiers::default());
    cx.simulate_click(print, Modifiers::default());
    settle(cx);
    assert_eq!(*chosen.borrow(), ["Print"]);
    assert!(!path(cx, "menu-level-0"));

    cx.simulate_click(button, Modifiers::default());
    settle(cx);
    cx.simulate_click(point(px(700.), px(500.)), Modifiers::default());
    settle(cx);
    assert!(!path(cx, "menu-level-0"), "a press outside closes it");

    cx.simulate_click(button, Modifiers::default());
    settle(cx);
    cx.simulate_click(button, Modifiers::default());
    settle(cx);
    assert!(
        !path(cx, "menu-level-0"),
        "a second click on the button closes it"
    );
}

#[gpui::test]
fn taps_open_and_choose(cx: &mut TestAppContext) {
    let (cx, _, chosen) = harness(cx);
    let at = center(cx, "edit-button");
    tap(cx, at);
    settle(cx);
    assert!(path(cx, "menu-level-0"), "a tap opens");
    let at = center(cx, "menu-item:Wrap");
    tap(cx, at);
    settle(cx);
    assert_eq!(*chosen.borrow(), ["Wrap"], "a tap chooses");
    assert!(!path(cx, "menu-level-0"));
}

/// Context menu: a right click opens it at the pointer, a long press at the finger, Shift+F10 from the keyboard.
#[gpui::test]
fn the_context_menu_opens_by_right_click_long_press_and_shift_f10(cx: &mut TestAppContext) {
    let (cx, _, chosen) = harness(cx);
    let region_focus = cx.update(|window, cx| {
        let view = window.root::<Harness>().flatten().expect("the harness");
        view.read(cx).region.clone()
    });
    let region = center(cx, "region");

    cx.simulate_mouse_down(region, MouseButton::Right, Modifiers::default());
    cx.simulate_mouse_up(region, MouseButton::Right, Modifiers::default());
    settle(cx);
    let menu = cx
        .debug_bounds("menu-level-0")
        .expect("right click opens it");
    assert_eq!(
        menu.origin.x, region.x,
        "at the pointer (moved up to fit the window)"
    );
    cx.simulate_keystrokes("escape");
    settle(cx);
    assert!(!path(cx, "menu-level-0"));

    let touch = |cx: &mut VisualTestContext, phase| {
        cx.simulate_event(TouchEvent {
            id: TouchId(7),
            phase,
            position: region,
            predicted_position: None,
            force: None,
            device: PointerDevice::Touch,
            time_stamp: None,
        });
    };
    touch(cx, TouchPhase::Started);
    cx.executor().advance_clock(Duration::from_millis(600));
    cx.run_until_parked();
    touch(cx, TouchPhase::Ended);
    settle(cx);
    assert!(path(cx, "menu-level-0"), "a long press opens it");
    let at = center(cx, "menu-item:Cut");
    tap(cx, at);
    settle(cx);
    assert_eq!(*chosen.borrow(), ["Cut"]);

    cx.update(|window, cx| {
        region_focus.focus(window, cx);
        window.draw(cx).clear(cx);
    });
    cx.simulate_keystrokes("shift-f10");
    settle(cx);
    let menu = cx.debug_bounds("menu-level-0").expect("Shift+F10 opens it");
    let region_bounds = cx.debug_bounds("region").expect("region");
    assert_eq!(
        menu.origin.x,
        region_bounds.left(),
        "at the element's start edge"
    );
    cx.simulate_keystrokes("enter");
    settle(cx);
    assert_eq!(
        *chosen.borrow(),
        ["Cut", "Cut"],
        "with the first row highlighted"
    );
    cx.update(|window, _| assert!(region_focus.is_focused(window), "focus returns"));
}

/// Screen readers: the menu and its rows with their roles, a check row's state, the expanded submenu row and button.
#[gpui::test]
fn the_accessibility_tree_shows_the_menu(cx: &mut TestAppContext) {
    let (cx, trigger, _) = harness(cx);
    cx.simulate_a11y_activation();
    focus_trigger(cx, &trigger);
    cx.simulate_keystrokes("up right");
    settle(cx);
    let update = cx.a11y_tree_updates().pop().expect("a tree update");
    let node = |label: &str, role: A11yRole| {
        update
            .nodes
            .iter()
            .find(|(_, node)| node.role() == role && node.label() == Some(label))
            .map(|(_, node)| node.clone())
            .expect(label)
    };
    let menu = node("Edit", A11yRole::Menu);
    assert_eq!(menu.author_id(), Some("edit-menu"));
    assert_eq!(
        node("Edit", A11yRole::Button).is_expanded(),
        Some(true),
        "the button"
    );
    assert_eq!(
        node("Wrap", A11yRole::MenuItemCheckBox).toggled(),
        Some(Toggled::False)
    );
    assert_eq!(
        node("Spaces", A11yRole::MenuItemRadio).toggled(),
        Some(Toggled::True)
    );
    assert_eq!(
        node("Share", A11yRole::MenuItem).is_expanded(),
        Some(true),
        "open submenu row"
    );
    assert!(
        node("Copy", A11yRole::MenuItem).is_disabled(),
        "disabled row"
    );
    assert_eq!(
        node("Cut", A11yRole::MenuItem).keyboard_shortcut(),
        Some("Ctrl+X")
    );
    let mail = update
        .nodes
        .iter()
        .find(|(_, node)| node.label() == Some("Mail"))
        .map(|(id, _)| *id)
        .expect("the submenu's first row");
    assert_eq!(
        update.focus, mail,
        "the highlighted row is the screen reader's focus"
    );
}

#[gpui::test]
fn reduced_motion_opens_and_closes_in_one_frame(cx: &mut TestAppContext) {
    let (cx, trigger, _) = harness(cx);
    cx.update(|_, cx| cx.set_reduce_motion(true));
    focus_trigger(cx, &trigger);
    cx.simulate_keystrokes("down");
    draw(cx);
    draw(cx);
    assert!(path(cx, "menu-level-0"));
    cx.simulate_keystrokes("escape");
    draw(cx);
    draw(cx);
    assert!(
        !path(cx, "menu-level-0"),
        "gone without waiting for the close motion"
    );
}
