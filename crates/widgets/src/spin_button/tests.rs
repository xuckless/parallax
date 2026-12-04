//! React Aria's number field stepping and GTK's wrap as rows, typed text, the keys and steppers, the spin button node,
//! and the styling contract's rows.

use std::{cell::RefCell, rc::Rc};

use gpui::{Modifiers, TestAppContext, VisualTestContext, accesskit::Role as A11yRole, px};

use super::*;
use crate::test_support::{a11y_node, init_with_theme, redraw_with_sheet};

const RANGE: Range = Range {
    min: 0.,
    max: 10.,
    step: 1.,
    page: 5.,
    wrap: false,
};

/// (name, range, value, move, expected)
#[test]
fn spinning_snaps_steps_and_wraps() {
    let wrap = Range {
        wrap: true,
        ..RANGE
    };
    let tenth = Range {
        step: 0.1,
        max: 1.,
        ..RANGE
    };
    let offset = Range {
        min: 0.5,
        step: 2.,
        ..RANGE
    };
    let rows = [
        ("a step up", RANGE, 3., Spin::Step(1), 4.),
        ("a step down", RANGE, 3., Spin::Step(-1), 2.),
        (
            "off-step snaps up first (safeNextStep)",
            RANGE,
            3.6,
            Spin::Step(1),
            4.,
        ),
        (
            "off-step below the half steps on",
            RANGE,
            3.2,
            Spin::Step(1),
            4.,
        ),
        ("off-step snaps down first", RANGE, 3.4, Spin::Step(-1), 3.),
        ("clamped at the maximum", RANGE, 10., Spin::Step(1), 10.),
        ("clamped at the minimum", RANGE, 0., Spin::Step(-1), 0.),
        ("a page up", RANGE, 3., Spin::Page(1), 8.),
        ("a page up clamps", RANGE, 8., Spin::Page(1), 10.),
        ("a page down", RANGE, 8., Spin::Page(-1), 3.),
        ("home", RANGE, 6., Spin::Min, 0.),
        ("end", RANGE, 6., Spin::Max, 10.),
        (
            "wrap: past the maximum goes to the minimum",
            wrap,
            10.,
            Spin::Step(1),
            0.,
        ),
        (
            "wrap: past the minimum goes to the maximum",
            wrap,
            0.,
            Spin::Step(-1),
            10.,
        ),
        (
            "wrap: short of a limit, steps clamp first",
            wrap,
            9.5,
            Spin::Page(1),
            10.,
        ),
        (
            "decimal steps shed binary noise",
            tenth,
            0.2,
            Spin::Step(1),
            0.3,
        ),
        (
            "steps count from the minimum",
            offset,
            0.5,
            Spin::Step(1),
            2.5,
        ),
        (
            "the last whole step under the maximum",
            offset,
            8.5,
            Spin::Step(1),
            8.5,
        ),
    ];
    for (name, range, value, spin, expected) in rows {
        let got = range.spin(value, spin);
        assert!(
            (got - expected).abs() < 1e-9,
            "{name}: {got}, expected {expected}"
        );
    }
}

/// React Aria's `commit` and `isValidPartialNumber`: (name, text, committed value).
#[test]
fn typed_text_commits_clamped_and_snapped() {
    let rows = [
        ("a number", "7", Some(7.)),
        ("spaces trimmed", " 7 ", Some(7.)),
        ("snapped to the step", "6.6", Some(7.)),
        ("clamped above", "40", Some(10.)),
        ("clamped below", "-3", Some(0.)),
        ("empty reverts", "", None),
        ("junk reverts", "abc", None),
    ];
    for (name, text, expected) in rows {
        assert_eq!(RANGE.commit(text), expected, "{name}");
    }
    // (name, text, negatives allowed, decimals allowed, kept)
    let partial = [
        ("digits", "12", false, false, true),
        ("a lone minus with negatives", "-", true, false, true),
        ("a minus without negatives", "-1", false, false, false),
        ("a point with decimals", "1.", false, true, true),
        ("a point without decimals", "1.5", false, false, false),
        ("two points", "1.2.3", false, true, false),
        ("a letter", "1a", true, true, false),
    ];
    for (name, text, negative, decimal, kept) in partial {
        assert_eq!(partial_number(text, negative, decimal), kept, "{name}");
    }
    assert_eq!(format(2.5, 2), "2.50");
    assert_eq!(format(2.5, 0), "2");
}

struct Host {
    state: Entity<SpinButtonState>,
}

impl gpui::Render for Host {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div()
            .w(px(240.))
            .child(SpinButton::new("copies", &self.state).accessibility_label("Copies"))
    }
}

fn harness(
    cx: &mut TestAppContext,
) -> (
    &mut VisualTestContext,
    Entity<SpinButtonState>,
    Rc<RefCell<Vec<f64>>>,
) {
    cx.update(|cx| {
        init_with_theme(cx);
        cx.set_reduce_motion(true);
    });
    let seen = Rc::new(RefCell::new(Vec::new()));
    let slot: Rc<RefCell<Option<Entity<SpinButtonState>>>> = Rc::default();
    let (_, cx) = cx.add_window_view({
        let (seen, slot) = (seen.clone(), slot.clone());
        move |window, cx| {
            let state = cx.new(|cx| {
                SpinButtonState::new(4., "Copies", window, cx)
                    .range(0., 10.)
                    .steps(1., 5.)
            });
            cx.subscribe(&state, move |_, _, event: &SpinButtonEvent, _| {
                let SpinButtonEvent::Change(value) = event;
                seen.borrow_mut().push(*value);
            })
            .detach();
            slot.replace(Some(state.clone()));
            Host { state }
        }
    });
    cx.simulate_a11y_activation();
    cx.update(|window, cx| window.draw(cx).clear(cx));
    let state = slot.borrow().clone().expect("the state");
    (cx, state, seen)
}

/// Steppers, keys in the entry and typed text each report a change. (name, input, value after)
#[gpui::test]
fn steppers_keys_and_typing_change_the_value(cx: &mut TestAppContext) {
    let (cx, state, seen) = harness(cx);
    let plus = cx.debug_bounds("spin-button-Increase").expect("+");
    cx.simulate_click(plus.center(), Modifiers::default());
    assert_eq!(state.read_with(cx, |s, _| s.value()), 5., "+");
    let minus = cx.debug_bounds("spin-button-Decrease").expect("−");
    cx.simulate_click(minus.center(), Modifiers::default());
    cx.simulate_click(minus.center(), Modifiers::default());
    assert_eq!(state.read_with(cx, |s, _| s.value()), 3., "− twice");

    let entry = cx.debug_bounds("spin-button-entry").expect("entry");
    cx.simulate_click(entry.center(), Modifiers::default());
    cx.update(|window, cx| window.draw(cx).clear(cx));
    for (key, value) in [
        ("up", 4.),
        ("pageup", 9.),
        ("end", 10.),
        ("home", 0.),
        ("down", 0.),
    ] {
        crate::button::tests::press(cx, key);
        assert_eq!(state.read_with(cx, |s, _| s.value()), value, "{key}");
    }
    let text = |cx: &mut VisualTestContext| {
        state.read_with(cx, |s, cx| s.field.read(cx).text().to_owned())
    };
    assert_eq!(text(cx), "0", "the entry shows the value");
    cx.simulate_keystrokes("backspace 7 x enter");
    assert_eq!(
        state.read_with(cx, |s, _| s.value()),
        7.,
        "typed, the letter refused"
    );
    assert_eq!(
        seen.borrow().as_slice(),
        &[5., 4., 3., 4., 9., 10., 0., 7.],
        "one change per move, none for a move that changes nothing"
    );
}

/// A spin button node with the value and range, which takes Increment; the steppers are out of the tab order but
/// named.
#[gpui::test]
fn it_is_a_spin_button(cx: &mut TestAppContext) {
    let (cx, _, _) = harness(cx);
    let node = a11y_node(cx, A11yRole::SpinButton, "Copies");
    assert_eq!(node.numeric_value(), Some(4.));
    assert_eq!(node.min_numeric_value(), Some(0.));
    assert_eq!(node.max_numeric_value(), Some(10.));
    assert!(node.supports_action(AccessibleAction::Increment));
}

/// The styling contract: (e) a theme sheet row on the entry box takes effect.
#[gpui::test]
fn a_theme_sheet_row_takes_effect(cx: &mut TestAppContext) {
    let (cx, _, _) = harness(cx);
    redraw_with_sheet(cx, |s| crate::ThemeStyles {
        spin_button: s
            .spin_button
            .part(SpinButtonPart::Entry, |s| s.w(px(90.)).flex_none()),
        ..s
    });
    assert_eq!(
        cx.debug_bounds("spin-button-entry").map(|b| b.size.width),
        Some(px(90.))
    );
}
