//! The combobox on GPUI's test platform: one row per APG editable-combobox key and state (list autocomplete,
//! automatic selection), rejected keys, a disabled combobox, a disabled option, an empty list, mouse and touch, and
//! the accessibility tree. gpui-base's own combobox tests are in combobox_root.rs.

use std::{cell::RefCell, rc::Rc};

use gpui::{
    Context, FocusHandle, Point, Render, TestAppContext, VisualTestContext,
    accesskit::Role as A11yRole, point, px,
};

use super::*;
use crate::{button::tests::tap, test_support::init_with_theme, text_field::TextField};

/// Six languages; "Perl" (3) is disabled.
fn languages() -> Vec<SelectItem> {
    ["Rust", "Ruby", "Python", "Perl", "PHP", "Pascal"]
        .into_iter()
        .enumerate()
        .map(|(ix, label)| SelectItem::new(label).disabled(ix == 3))
        .collect()
}

struct Harness {
    state: Entity<ComboboxState>,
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
                Combobox::new("language", &self.state)
                    .label("Language")
                    .accessibility_id("language")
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

fn harness(
    cx: &mut TestAppContext,
    items: Vec<SelectItem>,
    disabled: bool,
) -> (&mut VisualTestContext, Entity<Harness>) {
    cx.update(init_with_theme);
    let (view, cx) = cx.add_window_view(move |window, cx| {
        let state = cx.new(|cx| {
            ComboboxState::new(
                items,
                None,
                |cx| {
                    TextField::new("language-field", cx)
                        .label("Language")
                        .placeholder("Type a language")
                },
                window,
                cx,
            )
        });
        let changes = Rc::new(RefCell::new(Vec::new()));
        let subscription = cx.subscribe(&state, {
            let changes = changes.clone();
            move |_, _, event: &ComboboxEvent, _| match event {
                ComboboxEvent::Change(ix) => changes.borrow_mut().push(*ix),
                ComboboxEvent::Query(_) => {}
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
        let (cx, view) = harness(cx, languages(), false);
        press(cx, keys);
        assert_eq!(seen(cx, &view), expected, "{name}: {keys}");
    }
}

/// A disabled combobox takes no text and does not open.
#[gpui::test]
fn a_disabled_combobox_ignores_keys(cx: &mut TestAppContext) {
    for keys in ["down", "up", "enter", "r"] {
        let (cx, view) = harness(cx, languages(), true);
        press(cx, keys);
        assert_eq!(seen(cx, &view), closed("", None), "{keys}");
    }
}

/// An empty list opens with nothing active; Enter closes without choosing; text finds no match.
#[gpui::test]
fn an_empty_list(cx: &mut TestAppContext) {
    let nothing_open = Seen {
        active: None,
        ..open(0, "")
    };
    let rows = [
        ("down opens with nothing active", "down", nothing_open),
        ("enter closes", "down enter", closed("", None)),
        ("text matches nothing", "a", closed("a", None)),
    ];
    for (name, keys, expected) in rows {
        let (cx, view) = harness(cx, vec![], false);
        press(cx, keys);
        assert_eq!(seen(cx, &view), expected, "{name}");
    }
}

fn tree(cx: &mut VisualTestContext) -> gpui::accesskit::TreeUpdate {
    cx.a11y_tree_updates().pop().expect("a tree update")
}

/// Where to press for `target`: an option's centre, or (for "▾") just inside the combobox's right edge, where its
/// button is.
fn press_point(update: &gpui::accesskit::TreeUpdate, target: &str) -> Point<gpui::Pixels> {
    let (role, label) = match target {
        "▾" => (A11yRole::ComboBox, "Language"),
        option => (A11yRole::ListBoxOption, option),
    };
    let bounds = update
        .nodes
        .iter()
        .find(|(_, node)| node.role() == role && node.label() == Some(label))
        .and_then(|(_, node)| node.bounds())
        .expect("a node with that role and label, with bounds");
    // Node bounds are in device pixels; the test window's scale factor is 2.
    let x = match target {
        "▾" => bounds.x1 / 2. - 6.,
        _ => (bounds.x0 + bounds.x1) / 4.,
    };
    point(px(x as f32), px(((bounds.y0 + bounds.y1) / 4.) as f32))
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
            let (cx, view) = harness(cx, languages(), false);
            cx.simulate_a11y_activation();
            draw(cx);
            for label in labels {
                let at = press_point(&tree(cx), label);
                press(cx, at);
                draw(cx);
            }
            assert_eq!(&seen(cx, &view), expected, "{device}: {name}");
        }
    }
}

/// Screen readers: a combobox named "Language" whose value is the text, expanded while open, around the focused
/// text field; a labelled listbox of the matching options with set size. (The active option is not yet reported as the focus:
/// see docs/widgets-select.md, "Known gaps".)
#[gpui::test]
fn the_accessibility_tree(cx: &mut TestAppContext) {
    let (cx, _) = harness(cx, languages(), false);
    cx.simulate_a11y_activation();
    press(cx, "p");
    let update = tree(cx);
    let (_, combobox) = update
        .nodes
        .iter()
        .find(|(_, node)| node.role() == A11yRole::ComboBox)
        .expect("a combobox node");
    assert_eq!(combobox.label(), Some("Language"));
    assert_eq!(combobox.value(), Some("p"));
    assert_eq!(combobox.is_expanded(), Some(true));
    assert_eq!(combobox.author_id(), Some("language"));
    let (field_id, field) = update
        .nodes
        .iter()
        .find(|(id, _)| *id == update.focus)
        .expect("the focused node");
    assert_eq!(field.label(), Some("Language"), "the field has focus");
    assert!(
        combobox.children().contains(field_id),
        "inside the combobox"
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
        .find(|(_, node)| node.role() == A11yRole::ComboBox)
        .and_then(|(_, node)| node.is_expanded());
    assert_eq!(expanded, Some(false));
}
