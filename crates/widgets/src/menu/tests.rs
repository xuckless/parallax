//! Menu tests: the navigation, Right/Left and type-ahead tables (component popup_menu.rs's `select_down`/`select_up`
//! rules and the WAI-ARIA menu pattern), then the dropdown and context menu driven by keyboard, mouse, touch and a
//! screen reader on GPUI's test platform.

use std::{
    cell::{Cell, RefCell},
    ops::Range,
    rc::Rc,
    time::Duration,
};

use gpui::{
    AppContext as _, Context, FocusHandle, Modifiers, MouseButton, Render, TestAppContext,
    TouchEvent, TouchId, VisualTestContext, accesskit::Role as A11yRole, point, px,
};

use super::*;
use crate::{
    button::tests::{press, tap},
    test_support::{init_with_theme, redraw_with_sheet},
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
        (
            "up from nothing is the last row",
            None,
            Nav::Previous,
            Some(4),
        ),
        (
            "down skips the separator and the disabled row",
            Some(0),
            Nav::Next,
            Some(3),
        ),
        ("up skips them too", Some(3), Nav::Previous, Some(0)),
        (
            "down from the last wraps to the first",
            Some(4),
            Nav::Next,
            Some(0),
        ),
        (
            "up from the first wraps to the last",
            Some(0),
            Nav::Previous,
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
        (
            "LTR right opens",
            true,
            LayoutDirection::Ltr,
            Horizontal::Open,
        ),
        (
            "LTR left closes",
            false,
            LayoutDirection::Ltr,
            Horizontal::Close,
        ),
        (
            "RTL left opens",
            false,
            LayoutDirection::Rtl,
            Horizontal::Open,
        ),
        (
            "RTL right closes",
            true,
            LayoutDirection::Rtl,
            Horizontal::Close,
        ),
    ];
    for (name, right, direction, expected) in rows {
        assert_eq!(horizontal(right, direction), expected, "{name}");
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
    let labels: Vec<(&str, bool)> = menu
        .iter()
        .map(|item| (item.label.as_ref(), item.choosable()))
        .collect();
    let rows: [TypeAheadRow; 7] = [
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
        (
            "the same letter typed quickly cycles (APG), as in a select",
            Some(0),
            &[("c", 0), ("c", 100)],
            Some(1),
        ),
    ];
    for (name, from, keys, expected) in rows {
        let mut search = TypeAhead::Idle;
        let mut found = None;
        for (key, at) in keys {
            let query = search.push(key, later(*at), MENU_TIMEOUT);
            found = type_ahead(&labels, query, from);
        }
        assert_eq!(found, expected, "{name}");
    }
    let mut search = TypeAhead::Idle;
    let query = search.push("z", now, MENU_TIMEOUT);
    assert_eq!(
        type_ahead(&labels, query, Some(0)),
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
                    .accessibility_label("Edit")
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
                div().pl(px(200.)).w(px(300.)).child(
                    ContextMenu::new("region")
                        .accessibility_label("Region")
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
    VisualTestContext,
    FocusHandle,
    Rc<RefCell<Vec<&'static str>>>,
) {
    cx.update(init_with_theme);
    let trigger = cx.update(|cx| cx.focus_handle());
    let chosen = Rc::new(RefCell::new(Vec::new()));
    let (_, mut cx) = cx.add_window_view({
        let (trigger, chosen) = (trigger.clone(), chosen.clone());
        move |_, cx| Harness {
            trigger,
            region: cx.focus_handle(),
            chosen,
            wrap: false,
        }
    });
    cx.simulate_resize(gpui::size(px(800.), px(600.)));
    draw(&mut cx);
    (cx, trigger, chosen)
}

fn draw(cx: &mut VisualTestContext) {
    cx.run_until_parked_with_frame();
    cx.update(|window, cx| window.draw(cx).clear(cx));
}

fn settle(cx: &mut VisualTestContext) {
    // The frame that starts a motion, then those after its time.
    draw(cx);
    cx.advance_clock(Duration::from_millis(400));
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
    let (ref mut cx, trigger, chosen) = harness(cx);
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
    let (ref mut cx, trigger, chosen) = harness(cx);
    focus_trigger(cx, &trigger);
    cx.simulate_keystrokes("down p enter");
    settle(cx);
    assert_eq!(*chosen.borrow(), ["Paste"]);
}

#[gpui::test]
fn right_to_left_mirrors_the_submenu_keys(cx: &mut TestAppContext) {
    let (ref mut cx, trigger, chosen) = harness(cx);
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
    let (ref mut cx, _, chosen) = harness(cx);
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
    let (ref mut cx, _, chosen) = harness(cx);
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
    let (ref mut cx, _, chosen) = harness(cx);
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
        cx.simulate_event(TouchEvent::new(TouchId(7), phase, region));
    };
    touch(cx, TouchPhase::Started);
    cx.advance_clock(Duration::from_millis(600));
    cx.run_until_parked_with_frame();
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
    let (ref mut cx, trigger, _) = harness(cx);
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
    let (ref mut cx, trigger, _) = harness(cx);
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

// ---- Long menus, rows and options (wave 19 fixes) ----

fn row_items(spec: &str) -> Vec<MenuItem> {
    // One character per row: '-' separator, 'L' label, 'R' radio, anything else a command.
    spec.chars()
        .map(|kind| match kind {
            '-' => MenuItem::separator(),
            'L' => MenuItem::label("Heading"),
            'R' => MenuItem::radio("Choice", false),
            _ => MenuItem::new("Command"),
        })
        .collect()
}

#[test]
#[allow(clippy::single_range_in_vec_init)]
fn separators_collapse_and_runs_become_groups() {
    let runs: [(&str, &str, Vec<Range<usize>>); 4] = [
        (
            "leading, doubled and trailing separators are not drawn",
            "-a--b-",
            vec![1..2, 4..5],
        ),
        ("no separators: one run", "ab", vec![0..2]),
        ("only separators: nothing", "--", vec![]),
        ("one between two runs stays", "a-b", vec![0..1, 2..3]),
    ];
    for (name, spec, expected) in runs {
        assert_eq!(sections(&row_items(spec)), expected, "{name}");
    }
    let kinds = [
        ("plain commands", "ab", Section::Plain),
        ("radio rows are one exclusive set", "aR", Section::Group),
        ("a leading label names the group", "La", Section::Labelled),
        (
            "a label over radios names that set",
            "LRR",
            Section::Labelled,
        ),
        ("a label further down names nothing", "aL", Section::Plain),
    ];
    for (name, spec, expected) in kinds {
        assert_eq!(section(&row_items(spec)), expected, "{name}");
    }
    assert!(!has_rows(&row_items("-L-")), "nothing to choose: no menu");
    assert!(
        has_rows(&[MenuItem::new("Gone").disabled(true)]),
        "a disabled row still shows"
    );
}

#[test]
fn rows_are_numbered_within_their_set() {
    // (name, rows, expected (position, size) per row)
    type Numbers = Vec<Option<(usize, usize)>>;
    let rows: [(&str, &str, Numbers); 3] = [
        (
            "separators and labels are not numbered",
            "a-bL",
            vec![Some((1, 2)), None, Some((2, 2)), None],
        ),
        (
            "a group numbers its own rows",
            "ab-LRR",
            vec![
                Some((1, 2)),
                Some((2, 2)),
                None,
                None,
                Some((1, 2)),
                Some((2, 2)),
            ],
        ),
        (
            "plain runs share the menu's numbering",
            "a-RR-b",
            vec![
                Some((1, 2)),
                None,
                Some((1, 2)),
                Some((2, 2)),
                None,
                Some((2, 2)),
            ],
        ),
    ];
    for (name, spec, expected) in rows {
        assert_eq!(set_positions(&row_items(spec)), expected, "{name}");
    }
}

/// gpui-kit popup_menu.rs `danger_items_use_theme_danger_color_only_when_actionable`, as the row colour table.
#[test]
fn danger_items_use_theme_danger_color_only_when_actionable() {
    let colors = ColorTokens::NEUTRAL_LIGHT;
    let rows = [
        (
            "plain",
            false,
            false,
            false,
            (colors.surface_foreground, None),
        ),
        (
            "plain highlighted",
            false,
            false,
            true,
            (colors.accent_foreground, Some(colors.accent)),
        ),
        ("danger", false, true, false, (colors.danger, None)),
        (
            "danger highlighted",
            false,
            true,
            true,
            (colors.danger_foreground, Some(colors.danger)),
        ),
        (
            "disabled danger is muted",
            true,
            true,
            false,
            (colors.muted_foreground, None),
        ),
        (
            "disabled never lights up",
            true,
            false,
            true,
            (colors.muted_foreground, None),
        ),
    ];
    for (name, muted, danger, highlighted, expected) in rows {
        assert_eq!(
            row_colors(&colors, muted, danger, highlighted),
            expected,
            "{name}"
        );
    }
}

#[test]
fn shortcut_text_follows_the_os() {
    let held = |control, alt, shift, platform| Modifiers {
        control,
        alt,
        shift,
        platform,
        function: false,
    };
    let (none, ctrl_shift, cmd, alt) = (
        held(false, false, false, false),
        held(true, false, true, false),
        held(false, false, false, true),
        held(false, true, false, false),
    );
    let rows = [
        (
            "macOS glyphs in ⌃⌥⇧⌘ order",
            ctrl_shift,
            "s",
            OperatingSystem::Mac,
            "⌃⇧S",
        ),
        (
            "Linux words joined by +",
            ctrl_shift,
            "s",
            OperatingSystem::Linux,
            "Ctrl+Shift+S",
        ),
        (
            "Windows names the platform key Win",
            cmd,
            "k",
            OperatingSystem::Windows,
            "Win+K",
        ),
        (
            "macOS command and a named key",
            cmd,
            "backspace",
            OperatingSystem::Mac,
            "⌘⌫",
        ),
        (
            "iOS hardware keyboards show glyphs",
            cmd,
            "c",
            OperatingSystem::Ios,
            "⌘C",
        ),
        (
            "macOS option and an arrow",
            alt,
            "up",
            OperatingSystem::Mac,
            "⌥↑",
        ),
        (
            "an unnamed key is capitalised",
            none,
            "f10",
            OperatingSystem::Linux,
            "F10",
        ),
        (
            "a named key elsewhere",
            none,
            "escape",
            OperatingSystem::Windows,
            "Esc",
        ),
    ];
    for (name, modifiers, key, os, expected) in rows {
        assert_eq!(shortcut_text(&modifiers, key, os), expected, "{name}");
    }
}

#[test]
fn scroll_offset_brings_the_row_into_view() {
    let bounds = |top: f32, height: f32| {
        Bounds::new(point(px(0.), px(top)), gpui::size(px(100.), px(height)))
    };
    let viewport = bounds(100., 200.);
    let max = px(500.);
    // (name, offset now, row as painted, align, offset after)
    let rows = [
        (
            "a row in view stays",
            0.,
            bounds(150., 30.),
            ScrollAlign::Nearest,
            0.,
        ),
        (
            "below: its bottom meets the view's",
            0.,
            bounds(320., 30.),
            ScrollAlign::Nearest,
            -50.,
        ),
        (
            "above: its top meets the view's",
            -100.,
            bounds(60., 30.),
            ScrollAlign::Nearest,
            -60.,
        ),
        (
            "top: the checked row comes first",
            0.,
            bounds(320., 30.),
            ScrollAlign::Top,
            -220.,
        ),
        (
            "never past the end",
            0.,
            bounds(900., 30.),
            ScrollAlign::Top,
            -500.,
        ),
        (
            "never before the start",
            -10.,
            bounds(50., 30.),
            ScrollAlign::Top,
            0.,
        ),
    ];
    for (name, offset, row, align, expected) in rows {
        assert_eq!(
            scroll_offset(px(offset), max, viewport, row, align),
            px(expected),
            "{name}"
        );
    }
}

#[test]
fn the_grace_area_covers_the_way_to_the_submenu() {
    let now = Instant::now();
    let later = |ms| now + Duration::from_millis(ms);
    let submenu = |x: f32| Bounds::new(point(px(x), px(40.)), gpui::size(px(100.), px(200.)));
    let exit = point(px(100.), px(50.));
    let right = Grace::toward(0, exit, submenu(120.), now);
    let left = Grace::toward(0, exit, submenu(-20.), now);
    let inside = point(px(110.), px(80.));
    let rows = [
        (
            "toward the submenu, inside the area",
            &right,
            0,
            inside,
            later(100),
            true,
        ),
        (
            "below the area's slope",
            &right,
            0,
            point(px(101.), px(200.)),
            later(100),
            false,
        ),
        (
            "the exit point itself (the bleed)",
            &right,
            0,
            exit,
            later(0),
            true,
        ),
        ("after the grace time", &right, 0, inside, later(400), false),
        (
            "rows of another level",
            &right,
            1,
            inside,
            later(100),
            false,
        ),
        (
            "a submenu on the left (RTL)",
            &left,
            0,
            point(px(90.), px(80.)),
            later(100),
            true,
        ),
    ];
    for (name, grace, depth, position, at, expected) in rows {
        assert_eq!(grace.holds(depth, position, at), expected, "{name}");
    }
}

/// A window drawn by `build` (so each test states its own menu).
/// Draws a test window.
type Build = Rc<dyn Fn(&mut Window, &mut App) -> AnyElement>;

struct Scene(Build);

impl Render for Scene {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        (self.0)(window, cx)
    }
}

fn scene(
    cx: &mut TestAppContext,
    build: impl Fn(&mut Window, &mut App) -> AnyElement + 'static,
) -> VisualTestContext {
    cx.update(init_with_theme);
    let (_, mut cx) = cx.add_window_view(move |_, _| Scene(Rc::new(build)));
    cx.simulate_resize(gpui::size(px(800.), px(600.)));
    cx.update(|window, _| window.activate_window());
    draw(&mut cx);
    cx
}

fn bounds_of(cx: &mut VisualTestContext, selector: &'static str) -> Bounds<Pixels> {
    cx.debug_bounds(selector).expect(selector)
}

fn click(cx: &mut VisualTestContext, selector: &'static str) {
    let at = center(cx, selector);
    cx.simulate_click(at, Modifiers::default());
    settle(cx);
}

fn right_click(cx: &mut VisualTestContext, at: Point<Pixels>) {
    cx.simulate_mouse_down(at, MouseButton::Right, Modifiers::default());
    cx.simulate_mouse_up(at, MouseButton::Right, Modifiers::default());
    settle(cx);
}

fn long_press(cx: &mut VisualTestContext, at: Point<Pixels>) {
    let touch = |cx: &mut VisualTestContext, phase| {
        cx.simulate_event(TouchEvent::new(TouchId(9), phase, at));
    };
    touch(cx, TouchPhase::Started);
    cx.advance_clock(Duration::from_millis(600));
    cx.run_until_parked_with_frame();
    touch(cx, TouchPhase::Ended);
    settle(cx);
}

fn button(id: &'static str, text: &'static str) -> Button {
    Button::new(id)
        .debug_selector(move || id.into())
        .child(text)
}

/// Forty rows: "Row 0" … "Row 39"; with `checked`, radio rows with that one checked.
fn long_menu(checked: Option<usize>) -> DropdownMenu {
    const LABELS: [&str; 40] = [
        "Row 0", "Row 1", "Row 2", "Row 3", "Row 4", "Row 5", "Row 6", "Row 7", "Row 8", "Row 9",
        "Row 10", "Row 11", "Row 12", "Row 13", "Row 14", "Row 15", "Row 16", "Row 17", "Row 18",
        "Row 19", "Row 20", "Row 21", "Row 22", "Row 23", "Row 24", "Row 25", "Row 26", "Row 27",
        "Row 28", "Row 29", "Row 30", "Row 31", "Row 32", "Row 33", "Row 34", "Row 35", "Row 36",
        "Row 37", "Row 38", "Row 39",
    ];
    DropdownMenu::new("long")
        .accessibility_label("Long")
        .max_h(px(200.))
        .trigger(button("long-button", "Long"))
        .items(
            LABELS
                .iter()
                .enumerate()
                .map(|(index, label)| match checked {
                    Some(checked) => MenuItem::radio(*label, index == checked),
                    None => MenuItem::new(*label),
                }),
        )
}

fn in_view(outer: Bounds<Pixels>, inner: Bounds<Pixels>) -> bool {
    inner.top() >= outer.top() && inner.bottom() <= outer.bottom()
}

#[gpui::test]
fn a_long_menu_scrolls_and_keeps_the_highlight_in_view(cx: &mut TestAppContext) {
    let cx = &mut scene(cx, |_, _| div().child(long_menu(None)).into_any_element());
    click(cx, "long-button");
    let menu = bounds_of(cx, "menu-level-0");
    assert!(menu.size.height < px(260.), "capped near max_h: {menu:?}");
    let last = bounds_of(cx, "menu-item:Row 39");
    assert!(!in_view(menu, last), "the last row starts out of view");
    let steps = [
        (
            "End scrolls the last row into view",
            "end",
            "menu-item:Row 39",
        ),
        ("Home scrolls back", "home", "menu-item:Row 0"),
        (
            "Up wraps to the last row and shows it",
            "up",
            "menu-item:Row 39",
        ),
        ("type-ahead shows the row it finds", "r", "menu-item:Row 0"),
    ];
    for (name, keys, row) in steps {
        cx.simulate_keystrokes(keys);
        settle(cx);
        let menu = bounds_of(cx, "menu-level-0");
        assert!(in_view(menu, bounds_of(cx, row)), "{name}");
    }
}

/// gpui-kit popup_menu.rs `scrollable_menu_that_fits_has_nothing_to_scroll`.
#[gpui::test]
fn scrollable_menu_that_fits_has_nothing_to_scroll(cx: &mut TestAppContext) {
    let (ref mut cx, trigger, _) = harness(cx);
    focus_trigger(cx, &trigger);
    cx.simulate_keystrokes("end");
    settle(cx);
    cx.simulate_keystrokes("down");
    settle(cx);
    let menu = bounds_of(cx, "menu-level-0");
    for row in ["menu-item:Cut", "menu-item:Share"] {
        assert!(in_view(menu, bounds_of(cx, row)), "{row} in view");
    }
}

#[gpui::test]
fn opening_scrolls_to_the_checked_row(cx: &mut TestAppContext) {
    let cx = &mut scene(cx, |_, _| {
        div().child(long_menu(Some(30))).into_any_element()
    });
    click(cx, "long-button");
    let menu = bounds_of(cx, "menu-level-0");
    assert!(
        in_view(menu, bounds_of(cx, "menu-item:Row 30")),
        "the checked row is in view"
    );
    assert!(
        !in_view(menu, bounds_of(cx, "menu-item:Row 0")),
        "scrolled past the first rows"
    );
}

/// A dropdown near the window's bottom opens above its button; a long one is capped at the room it has there.
#[gpui::test]
fn a_dropdown_near_the_bottom_flips_and_fits(cx: &mut TestAppContext) {
    let cx = &mut scene(cx, |_, _| {
        div()
            .size_full()
            .flex()
            .flex_col()
            .justify_end()
            .child(
                DropdownMenu::new("low")
                    .trigger(button("low-button", "Low"))
                    .items([MenuItem::new("One"), MenuItem::new("Two")]),
            )
            .into_any_element()
    });
    click(cx, "low-button");
    let (menu, trigger) = (bounds_of(cx, "menu-level-0"), bounds_of(cx, "low-button"));
    assert!(
        menu.bottom() <= trigger.top(),
        "above its button: {menu:?} {trigger:?}"
    );
}

/// gpui-kit popup_menu.rs `long_menu_item_labels_stay_within_max_width`.
#[gpui::test]
fn long_menu_item_labels_stay_within_max_width(cx: &mut TestAppContext) {
    const LONG: &str = "A label far too long for any menu, going on past every edge of the window and well \
        beyond it, so it must be cut short with an ellipsis instead of widening the menu without bound";
    let cx = &mut scene(cx, |_, _| {
        div()
            .child(
                DropdownMenu::new("wide")
                    .max_w(px(300.))
                    .trigger(button("wide-button", "Wide"))
                    .items([MenuItem::new(LONG), MenuItem::new("Short")]),
            )
            .into_any_element()
    });
    click(cx, "wide-button");
    let menu = bounds_of(cx, "menu-level-0");
    assert!(menu.size.width <= px(300.), "max_w holds: {menu:?}");
    let short = bounds_of(cx, "menu-item:Short");
    let long = cx.debug_bounds("menu-item:A label far too long for any menu, going on past every edge of the window and well beyond it, so it must be cut short with an ellipsis instead of widening the menu without bound").expect("long row");
    assert_eq!(
        long.size.height, short.size.height,
        "one line, like the others"
    );
}

actions!(menu_test, [Rename]);

/// gpui-kit `action_bubbles_from_trigger_and_focus_restores_on_dismiss` and
/// `shortcut_hint_is_painted_on_the_frame_the_menu_opens`: an action row shows its binding and dispatches it.
#[gpui::test]
fn an_action_row_shows_its_binding_and_dispatches_it(cx: &mut TestAppContext) {
    let renamed = Rc::new(Cell::new(0));
    let editor = cx.update(|cx| cx.focus_handle());
    let cx = &mut scene(cx, {
        let (renamed, editor) = (renamed.clone(), editor.clone());
        move |_, _| {
            let renamed = renamed.clone();
            div()
                .key_context("Editor")
                .track_focus(&editor)
                .on_action(move |_: &Rename, _, _| renamed.set(renamed.get() + 1))
                .child(
                    DropdownMenu::new("file")
                        .action_context(editor.clone())
                        .trigger(button("file-button", "File"))
                        .items([MenuItem::new("Rename").action(Box::new(Rename))]),
                )
                .into_any_element()
        }
    });
    cx.update(|_, cx| cx.bind_keys([KeyBinding::new("ctrl-r", Rename, Some("Editor"))]));
    cx.simulate_a11y_activation();
    draw(cx);
    click(cx, "file-button");
    let os = cx.update(|_, cx| cx.platform_info().os);
    let expected = shortcut_text(&Modifiers::control(), "r", os);
    let update = cx.a11y_tree_updates().pop().expect("a tree update");
    let rename = update
        .nodes
        .iter()
        .find(|(_, node)| node.label() == Some("Rename") && node.role() == A11yRole::MenuItem)
        .map(|(_, node)| node.clone())
        .expect("the row");
    assert_eq!(
        rename.keyboard_shortcut(),
        Some(expected.as_str()),
        "the bound keystroke"
    );
    assert!(path(cx, "menu-shortcut:Rename"), "shown on the row");
    click(cx, "menu-item:Rename");
    assert_eq!(renamed.get(), 1, "dispatched to the action context");
    cx.update(|window, _| assert!(editor.is_focused(window), "which has focus"));
}

#[gpui::test]
fn a_row_can_stay_open_on_select(cx: &mut TestAppContext) {
    let flips = Rc::new(Cell::new(0));
    let cx = &mut scene(cx, {
        let flips = flips.clone();
        move |_, _| {
            let flips = flips.clone();
            div()
                .child(
                    DropdownMenu::new("view")
                        .trigger(button("view-button", "View"))
                        .items([
                            MenuItem::checkbox("Wrap", flips.get() % 2 == 1)
                                .close_on_select(false)
                                .on_select(move |_, _| flips.set(flips.get() + 1)),
                            MenuItem::new("Close"),
                        ]),
                )
                .into_any_element()
        }
    });
    click(cx, "view-button");
    click(cx, "menu-item:Wrap");
    click(cx, "menu-item:Wrap");
    assert_eq!(flips.get(), 2, "flipped twice");
    assert!(path(cx, "menu-level-0"), "still open");
    cx.simulate_keystrokes("enter");
    settle(cx);
    assert_eq!(flips.get(), 3, "Enter too");
    assert!(path(cx, "menu-level-0"), "still open after Enter");
}

#[gpui::test]
fn on_open_change_reports_and_open_controls(cx: &mut TestAppContext) {
    let changes = Rc::new(RefCell::new(Vec::new()));
    let want = Rc::new(Cell::new(false));
    let cx = &mut scene(cx, {
        let (changes, want) = (changes.clone(), want.clone());
        move |_, _| {
            let (changes, follow) = (changes.clone(), want.clone());
            div()
                .child(
                    DropdownMenu::new("controlled")
                        .open(want.get())
                        .on_open_change(move |open, _, _| {
                            changes.borrow_mut().push(open);
                            follow.set(open);
                        })
                        .trigger(button("c-button", "Menu"))
                        .items([MenuItem::new("One"), MenuItem::new("Two")]),
                )
                .into_any_element()
        }
    });
    click(cx, "c-button");
    assert_eq!(*changes.borrow(), [true], "a click asks to open");
    assert!(path(cx, "menu-level-0"), "and the app said yes");
    cx.simulate_keystrokes("escape");
    settle(cx);
    assert_eq!(*changes.borrow(), [true, false], "Escape asks to close");
    assert!(!path(cx, "menu-level-0"));
    for (name, open) in [("the app opens it", true), ("the app closes it", false)] {
        want.set(open);
        cx.update(|window, _| window.refresh());
        settle(cx);
        assert_eq!(path(cx, "menu-level-0"), open, "{name}");
        assert_eq!(
            *changes.borrow(),
            [true, false],
            "{name}: no report for the app's own change"
        );
    }
}

/// Review A2 #2: a context menu mounted open (`.open(true)`) opens at its element's bottom start corner once the
/// element is painted, not at the window's corner on the first frame.
#[gpui::test]
fn a_context_menu_mounted_open_opens_at_its_element(cx: &mut TestAppContext) {
    let cx = &mut scene(cx, |_, _| {
        div()
            .pl(px(300.))
            .pt(px(300.))
            .child(
                ContextMenu::new("mounted-open")
                    .open(true)
                    .child(
                        div()
                            .debug_selector(|| "region".into())
                            .w(px(100.))
                            .h(px(40.)),
                    )
                    .items([MenuItem::new("Copy"), MenuItem::new("Paste")]),
            )
            .into_any_element()
    });
    settle(cx);
    let region = bounds_of(cx, "region");
    let menu = bounds_of(cx, "menu-level-0");
    assert_eq!(menu.origin, region.bottom_left(), "region {region:?}");
}

/// gpui-kit context_menu.rs `an_empty_menu_leaves_focus_where_it_was`, for the dropdown.

#[gpui::test]
fn an_empty_menu_leaves_focus_where_it_was(cx: &mut TestAppContext) {
    let focus = cx.update(|cx| cx.focus_handle());
    let cx = &mut scene(cx, {
        let focus = focus.clone();
        move |_, _| {
            div()
                .child(
                    DropdownMenu::new("empty")
                        .trigger(button("empty-button", "Empty").track_focus(&focus))
                        .items([MenuItem::separator(), MenuItem::label("Nothing")]),
                )
                .into_any_element()
        }
    });
    focus_trigger(cx, &focus);
    cx.simulate_keystrokes("down");
    settle(cx);
    assert!(!path(cx, "menu-level-0"), "Down opens nothing");
    click(cx, "empty-button");
    assert!(!path(cx, "menu-level-0"), "a click opens nothing");
    cx.update(|window, _| assert!(focus.is_focused(window), "focus stays on the button"));
}

/// Nested context menus: the inner one opens (a long press too: it used to open the outer one); an empty inner one
/// lets the outer one open (component's candidate walk).
#[gpui::test]
fn the_innermost_context_menu_with_rows_opens(cx: &mut TestAppContext) {
    let inner_items = Rc::new(Cell::new(true));
    let inner_focus = cx.update(|cx| cx.focus_handle());
    let cx = &mut scene(cx, {
        let (inner_items, inner_focus) = (inner_items.clone(), inner_focus.clone());
        move |_, _| {
            let inner = ContextMenu::new("inner")
                .items(inner_items.get().then(|| MenuItem::new("Inner")))
                .child(
                    div()
                        .id("inner-region")
                        .debug_selector(|| "inner-region".into())
                        .track_focus(&inner_focus)
                        .size(px(80.)),
                );
            div()
                .p(px(100.))
                .child(
                    ContextMenu::new("outer")
                        .items([MenuItem::new("Outer")])
                        .child(div().p(px(40.)).child(inner)),
                )
                .into_any_element()
        }
    });
    let at = center(cx, "inner-region");
    let rows = [
        (
            "the inner menu takes it",
            true,
            "menu-item:Inner",
            "menu-item:Outer",
        ),
        (
            "an empty inner menu gives it to the outer",
            false,
            "menu-item:Outer",
            "menu-item:Inner",
        ),
    ];
    for (name, has_items, shown, hidden) in rows {
        inner_items.set(has_items);
        cx.update(|window, _| window.refresh());
        draw(cx);
        type Open<'a> = &'a dyn Fn(&mut VisualTestContext);
        let opens: [(&str, Open); 3] = [
            ("right click", &|cx| right_click(cx, at)),
            ("long press", &|cx| long_press(cx, at)),
            ("Shift+F10", &|cx| {
                cx.update(|window, cx| {
                    inner_focus.focus(window, cx);
                    window.draw(cx).clear(cx);
                });
                cx.simulate_keystrokes("shift-f10");
                settle(cx);
            }),
        ];
        for (how, open) in opens {
            open(cx);
            assert!(path(cx, shown) && !path(cx, hidden), "{how}: {name}");
            cx.simulate_keystrokes("escape");
            settle(cx);
        }
    }
}

#[gpui::test]
fn a_long_press_claimed_by_a_text_field_or_covered_opens_nothing(cx: &mut TestAppContext) {
    cx.update(init_with_theme);
    let (_, ref mut cx) = cx.add_window_view(|_, cx| {
        let field = cx.new(|cx| crate::text_field::TextField::new("field", cx));
        Scene(Rc::new(move |_, _| {
            div()
                .flex()
                .flex_col()
                .gap(px(40.))
                .p(px(40.))
                .child(
                    ContextMenu::new("with-field")
                        .items([MenuItem::new("Field menu")])
                        .child(
                            div()
                                .debug_selector(|| "field".into())
                                .w(px(200.))
                                .child(field.clone()),
                        ),
                )
                .child(
                    div()
                        .relative()
                        .child(
                            ContextMenu::new("covered")
                                .items([MenuItem::new("Covered menu")])
                                .child(div().debug_selector(|| "covered".into()).size(px(100.))),
                        )
                        .child(
                            div()
                                .id("cover")
                                .absolute()
                                .top_0()
                                .left_0()
                                .size(px(100.))
                                .occlude(),
                        ),
                )
                .into_any_element()
        }))
    });
    cx.simulate_resize(gpui::size(px(800.), px(600.)));
    cx.update(|window, _| window.activate_window());
    draw(cx);
    let rows = [
        ("the text field selects instead", "field"),
        ("a covering element has the press", "covered"),
    ];
    for (name, selector) in rows {
        let at = center(cx, selector);
        long_press(cx, at);
        assert!(!path(cx, "menu-level-0"), "{name}");
    }
}

#[gpui::test]
fn tab_closes_the_menu_and_moves_on(cx: &mut TestAppContext) {
    let (first, second) = cx.update(|cx| (cx.focus_handle(), cx.focus_handle()));
    let cx = &mut scene(cx, {
        let (first, second) = (first.clone(), second.clone());
        move |_, _| {
            div()
                .flex()
                .child(
                    DropdownMenu::new("tabbed")
                        .trigger(button("tab-button", "Menu").track_focus(&first))
                        .items([MenuItem::new("One")]),
                )
                .child(button("next", "Next").track_focus(&second))
                .into_any_element()
        }
    });
    focus_trigger(cx, &first);
    cx.simulate_keystrokes("down");
    settle(cx);
    assert!(path(cx, "menu-level-0"));
    cx.simulate_keystrokes("tab");
    settle(cx);
    assert!(!path(cx, "menu-level-0"), "Tab closes the menu");
    cx.update(|window, _| assert!(second.is_focused(window), "and focus moves past the button"));
}

/// The keyboard ways to a context menu: Shift+F10 and the Menu key, at the element's start corner in both
/// directions (Shift+F10 in RTL used to open off the element's left edge); reopening from inside keeps the focus to
/// give back (gpui-kit `preserves_action_context_while_switching_menus`).
#[gpui::test]
fn the_keyboard_opens_a_context_menu_at_the_start_corner(cx: &mut TestAppContext) {
    let (ref mut cx, _, _) = harness(cx);
    let region_focus = cx.update(|window, cx| {
        let view = window.root::<Harness>().flatten().expect("the harness");
        view.read(cx).region.clone()
    });
    let rows = [
        ("the Menu key, LTR", "menu", LayoutDirection::Ltr),
        (
            "Shift+F10, RTL: the right edge",
            "shift-f10",
            LayoutDirection::Rtl,
        ),
        ("the Menu key, RTL", "menu", LayoutDirection::Rtl),
    ];
    for (name, key, direction) in rows {
        cx.update(|_, cx| direction.set_global(cx));
        cx.update(|window, cx| {
            region_focus.focus(window, cx);
            window.draw(cx).clear(cx);
        });
        cx.simulate_keystrokes(key);
        settle(cx);
        let menu = cx.debug_bounds("menu-level-0").expect(name);
        let region = bounds_of(cx, "region");
        match direction {
            LayoutDirection::Ltr => assert_eq!(menu.left(), region.left(), "{name}"),
            LayoutDirection::Rtl => assert_eq!(menu.right(), region.right(), "{name}"),
        }
        cx.simulate_keystrokes("escape");
        settle(cx);
        cx.update(|window, _| assert!(region_focus.is_focused(window), "{name}: focus returns"));
    }

    cx.update(|_, cx| LayoutDirection::Ltr.set_global(cx));
    let region = center(cx, "region");
    right_click(cx, region);
    cx.simulate_keystrokes("shift-f10");
    settle(cx);
    assert!(path(cx, "menu-level-0"), "reopened from inside");
    cx.simulate_keystrokes("escape");
    settle(cx);
    cx.update(|window, _| {
        assert!(
            region_focus.is_focused(window),
            "focus goes back to the element, not the old menu"
        )
    });
}

/// The highlighted row's label as the screen reader's focus (the menu's own label when no row is highlighted).
fn focus_label(cx: &mut VisualTestContext) -> Option<String> {
    let update = cx.a11y_tree_updates().pop().expect("a tree update");
    update
        .nodes
        .iter()
        .find(|(id, _)| *id == update.focus)
        .and_then(|(_, node)| node.label().map(str::to_owned))
}

#[gpui::test]
fn the_highlight_leaves_with_the_pointer(cx: &mut TestAppContext) {
    let (ref mut cx, _, _) = harness(cx);
    cx.simulate_a11y_activation();
    click(cx, "edit-button");
    let cut = center(cx, "menu-item:Cut");
    cx.simulate_mouse_move(cut, None, Modifiers::default());
    settle(cx);
    assert_eq!(focus_label(cx).as_deref(), Some("Cut"), "hover highlights");
    let menu = bounds_of(cx, "menu-level-0");
    cx.simulate_mouse_move(
        point(menu.right() + px(40.), cut.y),
        None,
        Modifiers::default(),
    );
    settle(cx);
    assert_eq!(
        focus_label(cx).as_deref(),
        Some("Edit"),
        "leaving clears it"
    );
}

#[gpui::test]
fn the_pointer_crosses_rows_on_the_way_to_a_submenu(cx: &mut TestAppContext) {
    let cx = &mut scene(cx, |_, _| {
        div()
            .child(
                DropdownMenu::new("nested")
                    .trigger(button("nested-button", "Menu"))
                    .items([
                        MenuItem::new("Before"),
                        MenuItem::submenu("More", [MenuItem::new("Inside"), MenuItem::new("Also")]),
                        MenuItem::new("Below"),
                        MenuItem::new("Last"),
                    ]),
            )
            .into_any_element()
    });
    click(cx, "nested-button");
    let more = bounds_of(cx, "menu-item:More");
    cx.simulate_mouse_move(
        point(more.right() - px(2.), more.center().y),
        None,
        Modifiers::default(),
    );
    settle(cx);
    assert!(path(cx, "menu-item:Inside"), "hover opens the submenu");
    let below = bounds_of(cx, "menu-item:Below");
    // Down and to the right, toward the submenu, over the next row.
    let on_the_way = point(below.right() - px(1.), below.top() + px(4.));
    cx.simulate_mouse_move(on_the_way, None, Modifiers::default());
    settle(cx);
    assert!(
        path(cx, "menu-item:Inside"),
        "a row on the way does not close the submenu"
    );
    cx.advance_clock(Duration::from_millis(400));
    cx.simulate_mouse_move(below.center(), None, Modifiers::default());
    settle(cx);
    assert!(
        !path(cx, "menu-item:Inside"),
        "moving on the row after the grace time takes it"
    );
}

#[gpui::test]
fn right_to_left_rows_are_mirrored(cx: &mut TestAppContext) {
    let (ref mut cx, trigger, _) = harness(cx);
    for direction in [LayoutDirection::Ltr, LayoutDirection::Rtl] {
        cx.update(|_, cx| direction.set_global(cx));
        focus_trigger(cx, &trigger);
        cx.simulate_keystrokes("down");
        settle(cx);
        let label = bounds_of(cx, "menu-label:Cut");
        let shortcut = bounds_of(cx, "menu-shortcut:Cut");
        match direction {
            LayoutDirection::Ltr => {
                assert!(shortcut.left() > label.left(), "LTR: shortcut at the end")
            }
            LayoutDirection::Rtl => {
                assert!(shortcut.left() < label.left(), "RTL: shortcut at the left")
            }
        }
        cx.simulate_keystrokes("escape");
        settle(cx);
    }
}

/// gpui-kit `custom_menu_item_preserves_mouse_event` and `popup_menu_item_a11y_label_uses_visible_label`: a custom
/// row draws its elements, keeps its label as its name and is chosen by a click on them.
#[gpui::test]
fn custom_rows_draw_their_elements_and_keep_the_label(cx: &mut TestAppContext) {
    let chosen = Rc::new(Cell::new(false));
    let cx = &mut scene(cx, {
        let chosen = chosen.clone();
        move |_, _| {
            let chosen = chosen.clone();
            div()
                .child(
                    DropdownMenu::new("colours")
                        .trigger(button("colours-button", "Colour"))
                        .items([MenuItem::new("Red")
                            .leading(|_, _| div().debug_selector(|| "swatch".into()).size(px(8.)))
                            .content(|_, _| {
                                div().debug_selector(|| "red-content".into()).child("Red!")
                            })
                            .on_select(move |_, _| chosen.set(true))]),
                )
                .into_any_element()
        }
    });
    cx.simulate_a11y_activation();
    click(cx, "colours-button");
    assert!(
        path(cx, "swatch") && path(cx, "red-content"),
        "both elements drawn"
    );
    let update = cx.a11y_tree_updates().pop().expect("a tree update");
    assert!(
        update
            .nodes
            .iter()
            .any(|(_, node)| node.role() == A11yRole::MenuItem && node.label() == Some("Red")),
        "named by its label"
    );
    click(cx, "red-content");
    assert!(
        chosen.get(),
        "a click on the custom element chooses the row"
    );
}

/// Screen readers: rows numbered without separators and labels, a labelled group, the submenu named after its row
/// and announcing it opens a menu (gpui-kit popup_menu.rs set position and submenu label).
#[gpui::test]
fn the_accessibility_tree_numbers_rows_and_names_groups(cx: &mut TestAppContext) {
    let (ref mut cx, trigger, _) = harness(cx);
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
    };
    // (row, role, position: AccessKit counts from 0, so ARIA's "1 of 3" is 0 here)
    let rows = [
        ("Cut", A11yRole::MenuItem, 0),
        ("Copy", A11yRole::MenuItem, 1),
        ("Wrap", A11yRole::MenuItemCheckBox, 0),
        ("Share", A11yRole::MenuItem, 2),
        ("Mail", A11yRole::MenuItem, 0),
    ];
    for (label, role, position) in rows {
        let row = node(label, role).expect(label);
        assert_eq!(row.position_in_set(), Some(position), "{label} position");
    }
    // AccessKit reads the set's size from the container: the menu, a group.
    let sets = [
        ("Edit", A11yRole::Menu, 3),
        ("View", A11yRole::Group, 3),
        ("Share", A11yRole::Menu, 2),
    ];
    for (label, role, size) in sets {
        let set = node(label, role).expect(label);
        assert_eq!(set.size_of_set(), Some(size), "{label} set size");
    }
    assert!(
        node("View", A11yRole::Group).is_some(),
        "the label names its group"
    );
    assert!(
        node("View", A11yRole::Label).is_none(),
        "and is not read twice"
    );
    assert!(
        node("Share", A11yRole::Menu).is_some(),
        "the submenu is named after its row"
    );
    assert_eq!(
        node("Share", A11yRole::MenuItem).and_then(|row| row.has_popup()),
        Some(gpui::accesskit::HasPopup::Menu),
        "the submenu row opens a menu"
    );
    assert_eq!(
        node("Edit", A11yRole::Button).and_then(|button| button.has_popup()),
        Some(gpui::accesskit::HasPopup::Menu),
        "so does the dropdown's button"
    );
}

/// gpui-kit context_menu.rs `opening_the_menu_hides_the_triggers_managed_tooltip`.
#[gpui::test]
fn opening_the_menu_hides_the_triggers_managed_tooltip(cx: &mut TestAppContext) {
    cx.update(init_with_theme);
    let (_, ref mut cx) = cx.add_window_view(|window, cx| {
        let content = cx.new(|_| {
            Scene(Rc::new(|_, _| {
                div()
                    .p(px(100.))
                    .child(
                        ContextMenu::new("tipped")
                            .items([MenuItem::new("Act")])
                            .child(
                                crate::Tooltip::new("tip", "Helpful").trigger(
                                    div()
                                        .id("tipped")
                                        .debug_selector(|| "tipped".into())
                                        .size(px(60.)),
                                ),
                            ),
                    )
                    .into_any_element()
            }))
        });
        crate::Root::new(content, window, cx)
    });
    cx.simulate_resize(gpui::size(px(800.), px(600.)));
    cx.update(|window, _| window.activate_window());
    draw(cx);
    let shown = |cx: &mut VisualTestContext| {
        cx.update(|window, cx| {
            TooltipLayer::layer(window, cx).and_then(|layer| layer.read(cx).shown_text(cx))
        })
    };
    let at = center(cx, "tipped");
    cx.simulate_mouse_move(at, None, Modifiers::default());
    cx.advance_clock(Duration::from_secs(2));
    draw(cx);
    assert!(shown(cx).is_some(), "hovering shows the tooltip");
    right_click(cx, at);
    assert!(path(cx, "menu-level-0"), "the menu opens");
    assert_eq!(shown(cx), None, "and the tooltip is gone");
}

// ---- Styling contract (docs/widgets-styling.md) ----

/// A menu whose look is set by `style`: rows "Plain", "Off" (disabled) and "Danger".
fn styled_menu(
    style: fn(DropdownMenu) -> DropdownMenu,
) -> impl Fn(&mut Window, &mut App) -> AnyElement {
    move |_, _| {
        div()
            .child(style(
                DropdownMenu::new("styled")
                    .trigger(button("styled-button", "Styled"))
                    .items([
                        MenuItem::new("Plain").shortcut("Ctrl+P"),
                        MenuItem::new("Off").disabled(true),
                        MenuItem::new("Danger").danger(),
                    ]),
            ))
            .into_any_element()
    }
}

/// The styling contract's rows: (a) a root style, (b) a part style, (c) a part × state style, each read back from
/// layout.
#[gpui::test]
fn root_part_and_state_styles_take_effect(_: &mut TestAppContext) {
    type Check = fn(&mut VisualTestContext) -> bool;
    type Style = fn(DropdownMenu) -> DropdownMenu;
    let rows: [(&str, Style, Check); 4] = [
        (
            "root: Styled on the menu styles its surface",
            |menu| menu.min_w(px(420.)),
            |cx| bounds_of(cx, "menu-level-0").size.width >= px(420.),
        ),
        (
            "part: every row",
            |menu| menu.part(MenuPart::Item, |style| style.min_h(px(70.))),
            |cx| bounds_of(cx, "menu-item:Plain").size.height >= px(70.),
        ),
        (
            "part x state: only the disabled row",
            |menu| {
                menu.part_state(MenuPart::Item, State::Disabled, |style| {
                    style.min_h(px(90.))
                })
            },
            |cx| {
                bounds_of(cx, "menu-item:Off").size.height >= px(90.)
                    && bounds_of(cx, "menu-item:Plain").size.height < px(90.)
            },
        ),
        (
            "part: the shortcut hint",
            |menu| menu.part(MenuPart::ItemShortcut, |style| style.w(px(120.))),
            |cx| bounds_of(cx, "menu-shortcut:Plain").size.width == px(120.),
        ),
    ];
    for (name, style, check) in rows {
        let cx = &mut TestAppContext::single();
        let cx = &mut scene(cx, styled_menu(style));
        click(cx, "styled-button");
        assert!(check(cx), "{name}");
    }
}

/// The styling contract's row (d): a motion override takes effect (a slow close keeps the menu drawn).
#[gpui::test]
fn a_motion_override_takes_effect(_: &mut TestAppContext) {
    let slow =
        parallax_motion::Timing::new(Duration::from_secs(5), parallax_motion::Curves::LINEAR);
    let rows: [(&str, Option<parallax_motion::Timing>, bool); 2] = [
        ("the theme's close is over by the next settle", None, false),
        ("a five-second close is still fading", Some(slow), true),
    ];
    for (name, close, drawn) in rows {
        let cx = &mut TestAppContext::single();
        let cx = &mut scene(cx, move |_, _| {
            let menu = DropdownMenu::new("moving")
                .trigger(button("moving-button", "Moving"))
                .items([MenuItem::new("One")]);
            div()
                .child(match close.clone() {
                    Some(close) => menu.motion(move |motion| motion.close(close.clone())),
                    None => menu,
                })
                .into_any_element()
        });
        click(cx, "moving-button");
        cx.simulate_keystrokes("escape");
        settle(cx);
        assert_eq!(path(cx, "menu-level-0"), drawn, "{name}");
    }
}

/// The theme sheet (docs/widgets-styling.md): a row in `theme.styles.menu` takes effect, and the app's own row beats
/// it. (name, style, a row's least height)
#[gpui::test]
fn a_theme_sheet_row_takes_effect_and_an_app_row_beats_it(_: &mut TestAppContext) {
    type Style = fn(DropdownMenu) -> DropdownMenu;
    let rows: [(&str, Style, f32); 2] = [
        ("the sheet's row", |menu| menu, 70.),
        (
            "the app's row beats it",
            |menu| menu.part(MenuPart::Item, |style| style.min_h(px(90.))),
            90.,
        ),
    ];
    for (name, style, height) in rows {
        let cx = &mut TestAppContext::single();
        let cx = &mut scene(cx, styled_menu(style));
        redraw_with_sheet(cx, |s| crate::ThemeStyles {
            menu: s.menu.part(MenuPart::Item, |style| style.min_h(px(70.))),
            ..s
        });
        click(cx, "styled-button");
        assert_eq!(
            bounds_of(cx, "menu-item:Plain").size.height,
            px(height),
            "{name}"
        );
    }
}

/// G27 and G9: with `parts.pill` the checked row shows the pill (and only it); with `parts.menu_open` the menu still
/// lays out at full size while it grows from its anchor. (name, pill on, grows, pills drawn)
#[gpui::test]
fn a_checked_row_shows_the_pill_and_the_menu_grows_from_its_anchor(cx: &mut TestAppContext) {
    use crate::part_tokens::MenuOpen;
    let rows = [
        ("default look", false, false, 0),
        ("pill", true, false, 1),
        ("grows from the anchor", false, true, 0),
        ("both", true, true, 1),
    ];
    for (name, pill, grows, pills) in rows {
        let cx = &mut scene(cx, |_, _| {
            div().child(long_menu(Some(1))).into_any_element()
        });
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
        click(cx, "long-button");
        let menu = bounds_of(cx, "menu-level-0");
        assert!(menu.size.height > px(100.), "{name}: laid out at full size");
        assert_eq!(
            cx.debug_bounds("selection-pill").is_some(),
            pills > 0,
            "{name}"
        );
    }
}
