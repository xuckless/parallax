//! gpui-base's check box tests, one row or test per source test (named after it), plus touch, the touch target and
//! the window's accessibility tree.

use std::{cell::RefCell, rc::Rc};

use gpui::{
    Context, InteractiveElement as _, Modifiers, Render, TestAppContext, VisualTestContext,
    accesskit::Action, div, point, px,
};

use super::*;
use crate::{
    button::tests::{press, tap},
    test_support::init_with_theme,
    toggle_control::tests::{act, node},
};

struct Harness {
    state: CheckboxState,
    disabled: bool,
    changes: Rc<RefCell<Vec<CheckboxState>>>,
    parent_clicks: Rc<RefCell<usize>>,
}

impl Render for Harness {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let changes = self.changes.clone();
        let parent_clicks = self.parent_clicks.clone();
        div()
            .id("checkbox-parent")
            .tab_group()
            .size(px(100.))
            .on_click(move |_, _, _| *parent_clicks.borrow_mut() += 1)
            .child(
                Checkbox::new("checkbox")
                    .state(self.state)
                    .disabled(self.disabled)
                    .accessibility_label("Remember me")
                    .size_full()
                    .on_change(move |state, _, _, _| changes.borrow_mut().push(state)),
            )
    }
}

type Changes = Rc<RefCell<Vec<CheckboxState>>>;

fn harness(
    cx: &mut TestAppContext,
    state: CheckboxState,
    disabled: bool,
) -> (&mut VisualTestContext, Changes, Rc<RefCell<usize>>) {
    cx.update(init_with_theme);
    let changes = Changes::default();
    let parent_clicks = Rc::new(RefCell::new(0));
    let (_, cx) = cx.add_window_view({
        let (changes, parent_clicks) = (changes.clone(), parent_clicks.clone());
        move |_, _| Harness {
            state,
            disabled,
            changes,
            parent_clicks,
        }
    });
    cx.update(|window, cx| window.draw(cx).clear(cx));
    (cx, changes, parent_clicks)
}

/// gpui-base's `pointer_activation_emits_the_next_state_once` and `indeterminate_activation_becomes_checked`, with a
/// tap for each: (state, input) → the one state reported.
#[gpui::test]
fn activation_emits_the_next_state_once(cx: &mut TestAppContext) {
    let rows = [
        (CheckboxState::Unchecked, "click", CheckboxState::Checked),
        (CheckboxState::Checked, "click", CheckboxState::Unchecked),
        (
            CheckboxState::Indeterminate,
            "click",
            CheckboxState::Checked,
        ),
        (CheckboxState::Unchecked, "tap", CheckboxState::Checked),
        (CheckboxState::Indeterminate, "tap", CheckboxState::Checked),
    ];
    for (state, input, next) in rows {
        let (cx, changes, _) = harness(cx, state, false);
        let at = point(px(10.), px(10.));
        match input {
            "click" => cx.simulate_click(at, Modifiers::default()),
            _ => tap(cx, at),
        }
        assert_eq!(&*changes.borrow(), &[next], "{state:?} {input}");
    }
}

/// gpui-base's `enter_and_space_each_emit_once`.
#[gpui::test]
fn enter_and_space_each_emit_once(cx: &mut TestAppContext) {
    let (cx, changes, _) = harness(cx, CheckboxState::Checked, false);
    cx.simulate_click(point(px(10.), px(10.)), Modifiers::default());
    changes.borrow_mut().clear();
    for key in ["enter", "space"] {
        press(cx, key);
    }
    assert_eq!(
        &*changes.borrow(),
        &[CheckboxState::Unchecked, CheckboxState::Unchecked]
    );
}

/// gpui-base's `disabled_checkbox_is_inert_and_allows_pointer_events_to_bubble`, under the one rule of this crate's
/// controls: disabled takes nothing (click, tap, keys, screen reader) and keeps the press from its parent too.
#[gpui::test]
fn disabled_checkbox_is_inert(cx: &mut TestAppContext) {
    let (cx, changes, parent_clicks) = harness(cx, CheckboxState::Unchecked, true);
    cx.simulate_a11y_activation();
    cx.simulate_click(point(px(10.), px(10.)), Modifiers::default());
    tap(cx, point(px(10.), px(10.)));
    cx.update(|window, cx| window.focus_next(cx));
    cx.simulate_keystrokes("enter space");
    act(cx, "Remember me", Action::Click, None);
    assert!(changes.borrow().is_empty());
    assert_eq!(*parent_clicks.borrow(), 0);
}

struct Probe;

impl Render for Probe {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let row = |id: &'static str, state, disabled| {
            Checkbox::new(id)
                .state(state)
                .disabled(disabled)
                .accessibility_label(id)
                .on_change(|_, _, _, _| {})
        };
        div()
            .flex()
            .child(row("unchecked", CheckboxState::Unchecked, false))
            .child(row("checked", CheckboxState::Checked, false))
            .child(row("mixed", CheckboxState::Indeterminate, false))
            .child(row("disabled", CheckboxState::Unchecked, true))
            .child(
                Checkbox::new("plain")
                    .accessibility_label("plain")
                    .role(RoleOverride::Presentational),
            )
    }
}

/// gpui-base's `accessibility_exposes_role_label_and_all_toggle_states`, read from the window's tree:
/// label → (role, toggled, offers Click, disabled).
#[gpui::test]
fn accessibility_exposes_role_label_and_all_toggle_states(cx: &mut TestAppContext) {
    cx.update(init_with_theme);
    let (_, cx) = cx.add_window_view(|_, _| Probe);
    cx.simulate_a11y_activation();
    cx.update(|window, cx| window.draw(cx).clear(cx));
    let rows = [
        ("unchecked", Toggled::False, true, false),
        ("checked", Toggled::True, true, false),
        ("mixed", Toggled::Mixed, true, false),
        ("disabled", Toggled::False, false, true),
    ];
    for (label, toggled, click, disabled) in rows {
        let (_, node) = node(cx, label);
        assert_eq!(node.role(), Role::CheckBox, "{label}");
        assert_eq!(node.toggled(), Some(toggled), "{label}");
        assert_eq!(node.supports_action(Action::Click), click, "{label}");
        assert_eq!(node.is_disabled(), disabled, "{label}");
    }
    let plain = crate::toggle_control::tests::nodes(cx)
        .into_iter()
        .any(|(_, node)| node.label() == Some("plain") && node.role() == Role::CheckBox);
    assert!(!plain, "a presentational check box has no check box node");
}

/// A screen reader's Click toggles like a tap.
#[gpui::test]
fn screen_reader_click_reports_the_next_state(cx: &mut TestAppContext) {
    let (cx, changes, _) = harness(cx, CheckboxState::Indeterminate, false);
    cx.simulate_a11y_activation();
    act(cx, "Remember me", Action::Click, None);
    assert_eq!(&*changes.borrow(), &[CheckboxState::Checked]);
}

/// gpui-base's `controlled_state_and_styling_are_application_owned`: the builders' last word wins.
#[test]
fn controlled_state_follows_the_last_builder() {
    let rows = [
        (Checkbox::new("a").checked(true), CheckboxState::Checked),
        (
            Checkbox::new("b").checked(true).indeterminate(true),
            CheckboxState::Indeterminate,
        ),
        (
            Checkbox::new("c").indeterminate(true).indeterminate(false),
            CheckboxState::Unchecked,
        ),
        (
            Checkbox::new("d").checked(true).indeterminate(false),
            CheckboxState::Checked,
        ),
    ];
    for (ix, (checkbox, state)) in rows.into_iter().enumerate() {
        assert_eq!(checkbox.state, state, "row {ix}");
    }
}

struct Sized;

impl Render for Sized {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div().child(
            Checkbox::new("sized")
                .debug_selector(|| "checkbox".into())
                .accessibility_label("Sized"),
        )
    }
}

/// The hit area is at least the theme's touch target (48 px on the test's behaviour row).
#[gpui::test]
fn the_hit_area_is_at_least_the_touch_target(cx: &mut TestAppContext) {
    cx.update(init_with_theme);
    let (_, cx) = cx.add_window_view(|_, _| Sized);
    cx.update(|window, cx| window.draw(cx).clear(cx));
    let bounds = cx.debug_bounds("checkbox").expect("checkbox bounds");
    assert!(bounds.size.width >= px(48.), "{bounds:?}");
    assert!(bounds.size.height >= px(48.), "{bounds:?}");
}
