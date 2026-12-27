//! gpui-base's check box tests, one row or test per source test (named after it), plus touch, the touch target and
//! the window's accessibility tree.

use std::{cell::RefCell, rc::Rc};

use gpui::{
    Context, Entity, Modifiers, Render, TestAppContext, VisualTestContext, accesskit::Action, div,
    point, px,
};

use super::*;
use crate::{
    button::tests::{press, tap},
    test_support::{init_with_theme, redraw_with_sheet},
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
) -> (VisualTestContext, Changes, Rc<RefCell<usize>>) {
    cx.update(init_with_theme);
    let changes = Changes::default();
    let parent_clicks = Rc::new(RefCell::new(0));
    let (_, mut cx) = cx.add_window_view({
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
        let (ref mut cx, changes, _) = harness(cx, state, false);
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
    let (ref mut cx, changes, _) = harness(cx, CheckboxState::Checked, false);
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
    let (ref mut cx, changes, parent_clicks) = harness(cx, CheckboxState::Unchecked, true);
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
    let (_, ref mut cx) = cx.add_window_view(|_, _| Probe);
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
    let (ref mut cx, changes, _) = harness(cx, CheckboxState::Indeterminate, false);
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
    let (_, ref mut cx) = cx.add_window_view(|_, _| Sized);
    cx.update(|window, cx| window.draw(cx).clear(cx));
    let bounds = cx.debug_bounds("checkbox").expect("checkbox bounds");
    assert!(bounds.size.width >= px(48.), "{bounds:?}");
    assert!(bounds.size.height >= px(48.), "{bounds:?}");
}

/// A check box with a test's builder settings, its state set by the test.
struct Restyled {
    state: CheckboxState,
    configure: fn(Checkbox) -> Checkbox,
}

impl Render for Restyled {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div().w(px(200.)).child((self.configure)(
            Checkbox::new("styled")
                .debug_selector(|| "checkbox-root".into())
                .state(self.state)
                .accessibility_label("Terms")
                .child("I agree"),
        ))
    }
}

fn styled(
    cx: &mut TestAppContext,
    state: CheckboxState,
    configure: fn(Checkbox) -> Checkbox,
) -> (VisualTestContext, Entity<Restyled>) {
    cx.update(init_with_theme);
    let (view, mut cx) = cx.add_window_view(move |_, _| Restyled { state, configure });
    cx.update(|window, cx| window.draw(cx).clear(cx));
    (cx, view)
}

/// The styling contract: a root style, a part style and a part × state style each take effect. (row, state,
/// configure, selector, expected height).
#[gpui::test]
fn styles_refine_the_root_and_parts(cx: &mut TestAppContext) {
    use crate::{State, TogglePart};
    let rows: [(&str, CheckboxState, Configure, &str, f32); 4] = [
        (
            "root",
            CheckboxState::Unchecked,
            |c| c.h(px(70.)),
            "checkbox-root",
            70.,
        ),
        (
            "part",
            CheckboxState::Unchecked,
            |c| c.part(TogglePart::Indicator, |s| s.size(px(30.))),
            "checkbox-indicator",
            30.,
        ),
        (
            "part x state, off",
            CheckboxState::Unchecked,
            |c| c.part_state(TogglePart::Indicator, State::Checked, |s| s.size(px(30.))),
            "checkbox-indicator",
            16.,
        ),
        (
            "part x state, on",
            CheckboxState::Checked,
            |c| c.part_state(TogglePart::Indicator, State::Checked, |s| s.size(px(30.))),
            "checkbox-indicator",
            30.,
        ),
    ];
    for (row, state, configure, selector, height) in rows {
        let (ref mut cx, _) = styled(cx, state, configure);
        let bounds = cx.debug_bounds(selector).expect(selector);
        assert_eq!(bounds.size.height, px(height), "{row}");
    }
}

/// The check motion: the tick fades out on the theme's 150 ms, or on an app's 1 s transition: (configure) → whether
/// the mark is still drawn 400 ms after an uncheck.
#[gpui::test]
fn the_check_motion_can_be_overridden(cx: &mut TestAppContext) {
    let rows: [(Configure, bool); 2] = [
        (|c| c, false),
        (
            |c| {
                c.motion(|m| {
                    m.check(parallax_motion::Timing::new(
                        std::time::Duration::from_secs(1),
                        parallax_motion::Curves::LINEAR,
                    ))
                })
            },
            true,
        ),
    ];
    for (configure, still_drawn) in rows {
        let (ref mut cx, view) = styled(cx, CheckboxState::Checked, configure);
        view.update(cx, |view, cx| {
            view.state = CheckboxState::Unchecked;
            cx.notify();
        });
        cx.update(|window, cx| window.draw(cx).clear(cx));
        cx.advance_clock(std::time::Duration::from_millis(400));
        cx.run_until_parked();
        cx.update(|window, cx| window.draw(cx).clear(cx));
        assert_eq!(cx.debug_bounds("checkbox-mark").is_some(), still_drawn);
    }
}

/// `invalid` and `required` reach screen readers (patch 0108), and a slot replaces the tick.
#[gpui::test]
fn invalid_required_and_the_mark_slot(cx: &mut TestAppContext) {
    let (ref mut cx, _) = styled(cx, CheckboxState::Checked, |c| {
        c.invalid(true).required(true).slot(|_| {
            div()
                .debug_selector(|| "custom-mark".into())
                .size(px(4.))
                .into_any_element()
        })
    });
    cx.simulate_a11y_activation();
    let (_, node) = node(cx, "Terms");
    assert!(node.is_required());
    assert!(node.invalid().is_some());
    assert!(cx.debug_bounds("custom-mark").is_some());
}

/// A test row's builder settings.
type Configure = fn(Checkbox) -> Checkbox;

/// The theme sheet (docs/widgets-styling.md): a row in `theme.styles.checkbox` takes effect, and the app's own row
/// beats it. (row, configure, expected indicator height)
#[gpui::test]
fn a_theme_sheet_row_takes_effect_and_an_app_row_beats_it(cx: &mut TestAppContext) {
    use crate::{ThemeStyles, TogglePart};
    let rows: [(&str, Configure, f32); 2] = [
        ("the sheet's row", |c| c, 30.),
        (
            "the app's row beats it",
            |c| c.part(TogglePart::Indicator, |s| s.size(px(40.))),
            40.,
        ),
    ];
    for (row, configure, height) in rows {
        let (ref mut cx, _) = styled(cx, CheckboxState::Unchecked, configure);
        redraw_with_sheet(cx, |s| ThemeStyles {
            checkbox: s.checkbox.part(TogglePart::Indicator, |s| s.size(px(30.))),
            ..s
        });
        let bounds = cx.debug_bounds("checkbox-indicator").expect("indicator");
        assert_eq!(bounds.size.height, px(height), "{row}");
    }
}

/// G6: (name, draw in, check progress, expected (fill opacity, tick drawn)). The default fades as one.
#[test]
fn the_check_draws_in_over_the_second_half() {
    let rows = [
        ("default fades", false, 0.3, (0.3, 1.)),
        ("drawing in, start", true, 0., (0., 0.)),
        ("drawing in, filled", true, 0.5, (1., 0.)),
        ("drawing in, half drawn", true, 0.75, (1., 0.5)),
        ("drawing in, done", true, 1., (1., 1.)),
    ];
    for (name, on, shown, expected) in rows {
        assert_eq!(
            draw_in(shown, CheckDraw { draw_in: on }),
            expected,
            "{name}"
        );
    }
}

/// The tick polyline cut at a fraction of its length: (name, progress, corner count, last corner).
#[test]
fn the_tick_is_cut_by_length() {
    let rows = [
        ("nothing", 0., 1, (0., 0.5)),
        ("whole", 1., 3, (1., 0.125)),
        ("past the end", 2., 3, (1., 0.125)),
    ];
    for (name, progress, corners, last) in rows {
        let points = tick_points(progress);
        assert_eq!(points.len(), corners, "{name}");
        assert_eq!(points.last().copied(), Some(last), "{name}");
    }
    let mid = tick_points(0.5);
    assert!(mid.len() == 2 || mid.len() == 3, "half is part of the way");
    assert!(
        mid.last().is_some_and(|p| p.0 < 1.),
        "half stops short of the end"
    );
}
