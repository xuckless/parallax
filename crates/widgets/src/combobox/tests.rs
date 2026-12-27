//! The combobox on GPUI's test platform: one row per APG editable-combobox key and state (list autocomplete,
//! automatic selection), rejected keys, a disabled combobox, a disabled option, an empty list, mouse and touch, and
//! the accessibility tree. gpui-base's own combobox tests are in combobox_root.rs.

use std::{cell::RefCell, rc::Rc};

use gpui::{
    Context, FocusHandle, Point, Render, TestAppContext, VisualTestContext,
    accesskit::Role as A11yRole, point, px,
};

use super::*;
use crate::{
    button::tests::tap,
    test_support::{init_with_theme, redraw_with_sheet},
    text_field::TextField,
};
use gpui::SharedString;

/// Six languages; "Perl" (3) is disabled.
fn languages() -> Vec<SelectItem> {
    ["Rust", "Ruby", "Python", "Perl", "PHP", "Pascal"]
        .into_iter()
        .enumerate()
        .map(|(ix, label)| SelectItem::new(label).disabled(ix == 3))
        .collect()
}

/// Builder steps a test adds to the combobox (cleanable, ...).
type Configure = fn(Combobox) -> Combobox;

struct Harness {
    state: Entity<ComboboxState>,
    configure: Configure,
    after: FocusHandle,
    changes: Rc<RefCell<Vec<Option<usize>>>>,
    queries: Rc<RefCell<Vec<SharedString>>>,
    _subscription: gpui::Subscription,
}

impl Render for Harness {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div()
            .flex()
            .flex_col()
            .child((self.configure)(
                Combobox::new("language", &self.state)
                    .label("Language")
                    .accessibility_id("language")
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

fn harness(
    cx: &mut TestAppContext,
    items: Vec<SelectItem>,
    disabled: bool,
) -> (VisualTestContext, Entity<Harness>) {
    let configure: Configure = match disabled {
        true => |combobox| combobox.disabled(true),
        false => |combobox| combobox,
    };
    harness_with(cx, items, None, false, configure)
}

/// [`harness`] with a chosen option, custom values allowed or not, and builder steps.
fn harness_with(
    cx: &mut TestAppContext,
    items: Vec<SelectItem>,
    selected: Option<usize>,
    custom_value: bool,
    configure: Configure,
) -> (VisualTestContext, Entity<Harness>) {
    cx.update(init_with_theme);
    let (view, mut cx) = cx.add_window_view(move |window, cx| {
        let state = cx.new(|cx| {
            ComboboxState::new(
                items,
                selected,
                |cx| {
                    TextField::new("language-field", cx)
                        .label("Language")
                        .placeholder("Type a language")
                },
                window,
                cx,
            )
            .allows_custom_value(custom_value)
        });
        let changes = Rc::new(RefCell::new(Vec::new()));
        let queries = Rc::new(RefCell::new(Vec::new()));
        let subscription = cx.subscribe(&state, {
            let (changes, queries) = (changes.clone(), queries.clone());
            move |_, _, event: &ComboboxEvent, _| match event {
                ComboboxEvent::Change(ix) => changes.borrow_mut().push(*ix),
                ComboboxEvent::Query(text) => queries.borrow_mut().push(text.clone()),
            }
        });
        Harness {
            state,
            configure,
            after: cx.focus_handle(),
            changes,
            queries,
            _subscription: subscription,
        }
    });
    // An active window, so focus moving away from the field is a blur.
    cx.update(|window, _| window.activate_window());
    cx.run_until_parked();
    draw(&mut cx);
    cx.update(|window, cx| {
        let focus = view.read(cx).state.focus_handle(cx);
        focus.focus(window, cx);
    });
    draw(&mut cx);
    (cx, view)
}

fn press(cx: &mut VisualTestContext, keys: &str) {
    for key in keys.split(' ') {
        cx.simulate_keystrokes(key);
        draw(cx);
    }
}

/// The combobox as a test reads it: open, the active row of the list shown, the text, the chosen option, change
/// events, and whether focus moved on to the next tab stop (else it is on the combobox).
#[derive(Debug, PartialEq, Eq)]
struct Seen {
    open: bool,
    active: Option<usize>,
    text: String,
    selected: Option<usize>,
    changes: Vec<Option<usize>>,
    focus_moved_on: bool,
}

fn seen(cx: &mut VisualTestContext, view: &Entity<Harness>) -> Seen {
    cx.update(|window, cx| {
        let harness = view.read(cx);
        let state = harness.state.read(cx);
        let focus_moved_on = harness.after.is_focused(window);
        assert!(
            focus_moved_on || state.focus_handle(cx).is_focused(window),
            "focus is on the combobox or the next stop"
        );
        Seen {
            open: state.is_open(),
            active: state.active_index(),
            text: state.text(cx).to_owned(),
            selected: state.selected_index(),
            changes: harness.changes.borrow().clone(),
            focus_moved_on,
        }
    })
}

fn open(active: usize, text: &str) -> Seen {
    Seen {
        open: true,
        active: Some(active),
        text: text.into(),
        selected: None,
        changes: vec![],
        focus_moved_on: false,
    }
}

fn closed(text: &str, chosen: Option<usize>) -> Seen {
    Seen {
        open: false,
        active: None,
        text: text.into(),
        selected: chosen,
        changes: chosen.into_iter().map(Some).collect(),
        focus_moved_on: false,
    }
}

/// WAI-ARIA APG editable combobox with list autocomplete and automatic selection, one row per key and state.
/// Starts empty, closed and focused. Active indices are rows of the filtered list ("p": Python, Perl (disabled),
/// PHP, Pascal).
#[gpui::test]
fn apg_keyboard(cx: &mut TestAppContext) {
    #[rustfmt::skip]
    let rows: Vec<(&str, &str, Seen)> = vec![
        // Closed.
        ("down opens on the first option", "down", open(0, "")),
        ("alt+down opens on the first option", "alt-down", open(0, "")),
        ("up opens on the last option", "up", open(5, "")),
        ("enter while closed is the field's submit: rejected", "enter", closed("", None)),
        ("escape with no text is rejected", "escape", closed("", None)),
        ("typing filters and opens on the first match", "p", open(0, "p")),
        ("typing more narrows the list", "p y", open(0, "py")),
        ("text with no match closes", "z", closed("z", None)),
        ("space is text", "r space", closed("r ", None)),
        ("backspace edits and refilters", "r u backspace", open(0, "r")),
        // Open.
        ("down skips the disabled option", "p down", open(2, "p")),
        ("up moves to the previous option", "p down up", open(0, "p")),
        ("down stops at the last option", "p down down down", open(3, "p")),
        ("typing again makes the first match active", "p down h", open(0, "ph")),
        ("enter puts the option in the field and closes", "p down enter", closed("PHP", Some(4))),
        ("alt+up chooses and closes", "p alt-up", closed("Python", Some(2))),
        ("escape closes and keeps the text", "p escape", closed("p", None)),
        ("escape twice clears the text", "r u escape escape", closed("", None)),
        ("tab chooses, closes and moves focus on", "p tab",
            Seen { focus_moved_on: true, ..closed("Python", Some(2)) }),
    ];
    for (name, keys, expected) in rows {
        let (ref mut cx, view) = harness(cx, languages(), false);
        press(cx, keys);
        assert_eq!(seen(cx, &view), expected, "{name}: {keys}");
    }
}

/// A disabled combobox takes no text and does not open.
#[gpui::test]
fn a_disabled_combobox_ignores_keys(cx: &mut TestAppContext) {
    for keys in ["down", "up", "enter", "r"] {
        let (ref mut cx, view) = harness(cx, languages(), true);
        press(cx, keys);
        assert_eq!(seen(cx, &view), closed("", None), "{keys}");
    }
}

/// An empty list does not open (React Aria's `allowsEmptyCollection` false): no blank box. (It used to open one.)
#[gpui::test]
fn an_empty_list(cx: &mut TestAppContext) {
    let rows = [
        ("down does not open", "down", closed("", None)),
        ("enter does nothing", "down enter", closed("", None)),
        ("text matches nothing", "a", closed("a", None)),
    ];
    for (name, keys, expected) in rows {
        let (ref mut cx, view) = harness(cx, vec![], false);
        press(cx, keys);
        assert_eq!(seen(cx, &view), expected, "{name}");
    }
}

fn tree(cx: &mut VisualTestContext) -> gpui::accesskit::TreeUpdate {
    cx.a11y_tree_updates().pop().expect("a tree update")
}

/// Where to press for `target`: an option's centre, or (for "▾") the button's centre.
fn press_point(cx: &mut VisualTestContext, target: &str) -> Point<gpui::Pixels> {
    if target == "▾" {
        return cx
            .debug_bounds("select-trailing")
            .expect("the ▾ button")
            .center();
    }
    let update = tree(cx);
    let bounds = update
        .nodes
        .iter()
        .find(|(_, node)| node.role() == A11yRole::ListBoxOption && node.label() == Some(target))
        .and_then(|(_, node)| node.bounds())
        .expect("an option with that label, with bounds");
    // Node bounds are in device pixels; the test window's scale factor is 2.
    point(
        px(((bounds.x0 + bounds.x1) / 4.) as f32),
        px(((bounds.y0 + bounds.y1) / 4.) as f32),
    )
}

/// Mouse and touch: a press on the ▾ button opens the list on the first option; on an option puts it in the field;
/// on the disabled option does nothing. Rows run for a mouse click and a finger tap.
#[gpui::test]
fn presses_open_and_choose(cx: &mut TestAppContext) {
    type Press = fn(&mut VisualTestContext, Point<gpui::Pixels>);
    let click: Press = |cx, at| {
        cx.simulate_click(at, Default::default());
        draw(cx);
    };
    let presses: [(&str, Press); 2] = [("mouse", click), ("touch", tap)];
    #[rustfmt::skip]
    let rows: Vec<(&str, Vec<&str>, Seen)> = vec![
        ("the button opens", vec!["▾"], open(0, "")),
        ("the button again closes", vec!["▾", "▾"], closed("", None)),
        ("an option chooses", vec!["▾", "Pascal"], closed("Pascal", Some(5))),
        ("a disabled option is rejected", vec!["▾", "Perl"], open(0, "")),
    ];
    for (device, press) in presses {
        for (name, labels, expected) in &rows {
            let (ref mut cx, view) = harness(cx, languages(), false);
            cx.simulate_a11y_activation();
            draw(cx);
            for label in labels {
                let at = press_point(cx, label);
                press(cx, at);
                draw(cx);
            }
            assert_eq!(&seen(cx, &view), expected, "{device}: {name}");
        }
    }
}

/// Screen readers: the focused text field is the combobox (APG's editable combobox: `EditableComboBox`), named
/// "Language", its value the text, expanded while open; a labelled listbox of the matching options with set size.
/// (Review A2 #3: the role and states sat on a wrapper that never took focus, so the focused field read as a plain
/// edit field.)
#[gpui::test]
fn the_accessibility_tree(cx: &mut TestAppContext) {
    let (ref mut cx, _) = harness(cx, languages(), false);
    cx.simulate_a11y_activation();
    press(cx, "p");
    let update = tree(cx);
    let (_, combobox) = update
        .nodes
        .iter()
        .find(|(id, _)| *id == update.focus)
        .expect("the focused node");
    assert_eq!(
        combobox.role(),
        A11yRole::EditableComboBox,
        "the focused node is the combobox"
    );
    assert_eq!(combobox.label(), Some("Language"));
    assert_eq!(combobox.value(), Some("p"));
    assert_eq!(combobox.is_expanded(), Some(true));
    assert!(
        !update
            .nodes
            .iter()
            .any(|(_, node)| node.role() == A11yRole::ComboBox),
        "no second combobox node around it"
    );
    let (_, listbox) = update
        .nodes
        .iter()
        .find(|(_, node)| node.role() == A11yRole::ListBox)
        .expect("a listbox");
    assert_eq!(listbox.label(), Some("Language"));
    assert_eq!(listbox.size_of_set(), Some(4), "the four matches");
    let options: Vec<_> = update
        .nodes
        .iter()
        .filter(|(_, node)| node.role() == A11yRole::ListBoxOption)
        .map(|(_, node)| (node.label().map(str::to_owned), node.is_selected()))
        .collect();
    assert!(
        options.contains(&(Some("Python".into()), Some(true))),
        "{options:?}"
    );
    assert!(
        options.contains(&(Some("PHP".into()), Some(false))),
        "{options:?}"
    );

    press(cx, "escape");
    let update = tree(cx);
    let expanded = update
        .nodes
        .iter()
        .find(|(_, node)| node.role() == A11yRole::EditableComboBox)
        .and_then(|(_, node)| node.is_expanded());
    assert_eq!(expanded, Some(false));
}

/// React Aria's `useComboBoxState` rules for typed text, Rust (0) chosen: editing keeps the choice until the field
/// is left; leaving (or Enter while closed) reverts the text to the chosen label, or with custom values lets it
/// stand and clears the choice; clearing the text clears the choice at once. (Edited text used to leave a stale
/// choice behind.)
#[gpui::test]
fn typed_text_commits_or_reverts(cx: &mut TestAppContext) {
    let rust = |text: &str, open: bool, changes: Vec<Option<usize>>, moved: bool| Seen {
        open,
        active: open.then_some(0),
        text: text.into(),
        selected: Some(0),
        changes,
        focus_moved_on: moved,
    };
    let none = |text: &str, open: bool, changes: Vec<Option<usize>>, moved: bool| Seen {
        selected: None,
        ..rust(text, open, changes, moved)
    };
    #[rustfmt::skip]
    let rows: Vec<(&str, bool, &str, Seen)> = vec![
        // name, custom values, keys, expected
        ("editing keeps the choice", false, "backspace", rust("Rus", true, vec![], false)),
        ("leaving reverts", false, "backspace escape leave", rust("Rust", false, vec![], true)),
        ("enter while closed reverts", false, "backspace escape enter", rust("Rust", false, vec![], false)),
        ("leaving unedited does nothing", false, "leave", rust("Rust", false, vec![], true)),
        ("clearing the text clears the choice", false, "backspace backspace backspace backspace",
            none("", true, vec![None], false)),
        ("custom text stands and clears the choice", true, "backspace escape leave",
            none("Rus", false, vec![None], true)),
        ("custom: the chosen label stands", true, "backspace t escape leave", rust("Rust", false, vec![], true)),
    ];
    for (name, custom, keys, expected) in rows {
        let (ref mut cx, view) =
            harness_with(cx, languages(), Some(0), custom, |combobox| combobox);
        // "leave" moves focus to the next stop (the field types a Tab, as it has no tab binding here).
        for key in keys.split(' ') {
            match key {
                "leave" => cx.update(|window, cx| {
                    let after = view.read(cx).after.clone();
                    after.focus(window, cx);
                }),
                key => cx.simulate_keystrokes(key),
            }
            draw(cx);
        }
        assert_eq!(seen(cx, &view), expected, "{name}: {keys}");
    }
}

/// React Aria's `onInputChange`: every edit by the user is a `Query`; text set from code is not.
#[gpui::test]
fn edits_send_queries(cx: &mut TestAppContext) {
    let (ref mut cx, view) = harness(cx, languages(), false);
    press(cx, "r u backspace");
    cx.update(|window, cx| {
        let state = view.read(cx).state.clone();
        state.update(cx, |state, cx| state.set_text("Perl", window, cx));
    });
    let queries = view.read_with(cx, |view, _| view.queries.borrow().clone());
    assert_eq!(queries, ["r", "ru", "r"].map(SharedString::from).to_vec());
}

/// Options from code: `set_items` keeps the choice by value and refilters; a list closed because nothing matched
/// reopens when matching options arrive (React Aria's `closedDueToEmpty`); a loading list stays open with a loading
/// row; `set_selected_value` puts the label in the field without an event.
#[gpui::test]
fn options_from_code(cx: &mut TestAppContext) {
    let (ref mut cx, view) = harness(cx, languages(), false);
    let state = view.read_with(cx, |view, _| view.state.clone());
    cx.simulate_a11y_activation();
    press(cx, "z");
    assert!(
        !state.read_with(cx, |state, _| state.is_open()),
        "z matches nothing"
    );
    cx.update(|window, cx| state.update(cx, |state, cx| state.set_loading(true, window, cx)));
    draw(cx);
    let loading_row = |cx: &mut VisualTestContext| {
        tree(cx)
            .nodes
            .iter()
            .any(|(_, node)| node.role() == A11yRole::ProgressIndicator)
    };
    // Loading opens nothing by itself: the list reopens when options come.
    let mut items = languages();
    items.push(SelectItem::new("Zig"));
    cx.update(|window, cx| {
        state.update(cx, |state, cx| {
            state.set_items(items, window, cx);
        })
    });
    draw(cx);
    assert_eq!(seen(cx, &view), open(0, "z"), "Zig arrived: reopened on it");
    assert!(loading_row(cx), "still loading: a loading row");
    cx.update(|window, cx| state.update(cx, |state, cx| state.set_loading(false, window, cx)));
    draw(cx);
    assert!(!loading_row(cx), "loaded");

    cx.update(|window, cx| {
        state.update(cx, |state, cx| state.set_selected_value("Ruby", window, cx))
    });
    let (text, selected) = cx.update(|_, cx| {
        let state = state.read(cx);
        (state.text(cx).to_owned(), state.selected_index())
    });
    assert_eq!((text.as_str(), selected), ("Ruby", Some(1)));
    assert!(
        view.read_with(cx, |view, _| view.changes.borrow().is_empty()),
        "no events from code"
    );
}

/// gpui-kit's `cleanable`: the ✕ (touch-sized, "Clear") empties the field and the choice: `Change(None)`.
#[gpui::test]
fn the_clear_button_clears(cx: &mut TestAppContext) {
    let (ref mut cx, view) = harness_with(cx, languages(), Some(1), false, |combobox| {
        combobox.cleanable(true)
    });
    cx.simulate_a11y_activation();
    draw(cx);
    let update = tree(cx);
    let bounds = update
        .nodes
        .iter()
        .find(|(_, node)| node.role() == A11yRole::Button && node.label() == Some("Clear"))
        .and_then(|(_, node)| node.bounds())
        .expect("a Clear button");
    assert!((bounds.x1 - bounds.x0) / 2. >= 48., "touch-sized");
    let at = point(
        px(((bounds.x0 + bounds.x1) / 4.) as f32),
        px(((bounds.y0 + bounds.y1) / 4.) as f32),
    );
    tap(cx, at);
    draw(cx);
    assert_eq!(
        seen(cx, &view),
        Seen {
            changes: vec![None],
            ..closed("", None)
        }
    );
}

/// Flutter's `DropdownMenu`: a finger's tap on the field opens the list (a touch user has no Down key); a mouse
/// click only places the caret. The ▾ is at least the touch-target minimum wide. (Only the ▾'s glyph used to.)
#[gpui::test]
fn a_tap_on_the_field_opens(cx: &mut TestAppContext) {
    type Press = fn(&mut VisualTestContext, Point<gpui::Pixels>);
    let click: Press = |cx, at| {
        cx.simulate_click(at, Default::default());
        draw(cx);
    };
    let presses: [(&str, Press, bool); 2] = [("mouse", click, false), ("touch", tap, true)];
    for (device, press, opens) in presses {
        let (ref mut cx, view) = harness(cx, languages(), false);
        cx.simulate_a11y_activation();
        draw(cx);
        let update = tree(cx);
        let field = update
            .nodes
            .iter()
            .find(|(_, node)| node.role() == A11yRole::EditableComboBox)
            .and_then(|(_, node)| node.bounds())
            .expect("the field");
        let button = cx.debug_bounds("select-trailing").expect("the ▾ button");
        assert!(button.size.width >= px(48.), "the ▾ is touch-sized");
        press(
            cx,
            point(
                px(((field.x0 + field.x1) / 4.) as f32),
                px(((field.y0 + field.y1) / 4.) as f32),
            ),
        );
        draw(cx);
        assert_eq!(seen(cx, &view).open, opens, "{device}");
    }
}

/// Screen readers: the combobox opens a listbox, filters it (`aria-autocomplete="list"`) and, while open, controls
/// it; the highlighted option is the field's active descendant (patch 0109), so it is announced while focus stays
/// in the field. (The highlighted option used to be silent.)
#[gpui::test]
fn the_active_option_is_announced(cx: &mut TestAppContext) {
    let (ref mut cx, _) = harness(cx, languages(), false);
    cx.simulate_a11y_activation();
    for (keys, active) in [("p", "Python"), ("down", "PHP")] {
        press(cx, keys);
        let update = tree(cx);
        let find = |role, label: Option<&str>| {
            update
                .nodes
                .iter()
                .find(|(_, node)| node.role() == role && (label.is_none() || node.label() == label))
                .map(|(id, node)| (*id, node.clone()))
                .expect("a node")
        };
        let (field_id, combobox) = find(A11yRole::EditableComboBox, None);
        let (listbox, _) = find(A11yRole::ListBox, None);
        let (option, _) = find(A11yRole::ListBoxOption, Some(active));
        let field = &combobox;
        assert_eq!(
            combobox.has_popup(),
            Some(gpui::accesskit::HasPopup::Listbox)
        );
        assert_eq!(
            combobox.auto_complete(),
            Some(gpui::accesskit::AutoComplete::List)
        );
        assert_eq!(combobox.controls(), &[listbox]);
        assert_eq!(update.focus, field_id, "focus stays in the field");
        assert_eq!(field.active_descendant(), Some(option), "{active}");
    }
}

/// React Aria's `commitValue` as a table: (text, chosen label, custom values allowed) → what leaving does.
#[test]
fn settle_rows() {
    let rust = SharedString::from("Rust");
    #[rustfmt::skip]
    let rows: [(&str, &str, Option<&SharedString>, bool, Settle); 6] = [
        ("the chosen label stands", "Rust", Some(&rust), false, Settle::Keep),
        ("nothing chosen, nothing typed", "", None, false, Settle::Keep),
        ("edited: back to the label", "Ru", Some(&rust), false, Settle::Revert(rust.clone())),
        ("typed, nothing chosen: emptied", "Ru", None, false, Settle::Revert(SharedString::default())),
        ("custom: replaces the choice", "Ru", Some(&rust), true, Settle::ClearChoice),
        ("custom, nothing chosen: stands", "Ru", None, true, Settle::Keep),
    ];
    for (name, text, chosen, custom, expected) in rows {
        assert_eq!(settle(text, chosen, custom), expected, "{name}");
    }
}

/// The theme sheet (docs/widgets-styling.md): a row in `theme.styles.combobox` takes effect, and the app's own row
/// beats it. Typing opens the list. (name, configure, the listbox's width)
#[gpui::test]
fn a_theme_sheet_row_takes_effect_and_an_app_row_beats_it(cx: &mut TestAppContext) {
    let rows: [(&str, Configure, f64); 2] = [
        ("the sheet's row", |combobox| combobox, 260.),
        (
            "the app's row beats it",
            |combobox| combobox.part(SelectPart::Surface, |s| s.w(px(280.))),
            280.,
        ),
    ];
    for (name, configure, width) in rows {
        let (ref mut cx, _) = harness_with(cx, languages(), None, false, configure);
        redraw_with_sheet(cx, |s| crate::ThemeStyles {
            combobox: s.combobox.part(SelectPart::Surface, |s| s.w(px(260.))),
            ..s
        });
        cx.simulate_a11y_activation();
        press(cx, "p");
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
