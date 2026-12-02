//! gpui-base's switch tests, one per source test (named after it), plus touch, the screen reader's Click and the
//! thumb's motion.

use std::{cell::RefCell, rc::Rc, time::Duration};

use gpui::{
    ClickEvent, Context, Modifiers, Render, TestAppContext, VisualTestContext, accesskit::Action,
    div, point, px,
};
use parallax_motion::ReduceMotion;

use super::*;
use crate::{
    Theme,
    button::tests::{press, tap},
    test_support::init_with_theme,
    toggle_control::tests::{act, node},
};

/// What the switch reported: (next value, from the keyboard).
type Reports = Rc<RefCell<Vec<(bool, bool)>>>;

struct Harness {
    checked: bool,
    disabled: bool,
    reports: Reports,
    parent_clicks: Rc<RefCell<usize>>,
}

impl Render for Harness {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let reports = self.reports.clone();
        let parent_clicks = self.parent_clicks.clone();
        div()
            .id("switch-parent")
            .tab_group()
            .size(px(100.))
            .on_click(move |_, _, _| *parent_clicks.borrow_mut() += 1)
            .child(
                Switch::new("switch")
                    .checked(self.checked)
                    .disabled(self.disabled)
                    .accessibility_label("Airplane mode")
                    .size_full()
                    .on_change({
                        let listener = cx.listener(|this: &mut Self, value: &bool, _, cx| {
                            this.checked = *value;
                            cx.notify();
                        });
                        move |value, event, window, cx| {
                            reports
                                .borrow_mut()
                                .push((value, matches!(event, ClickEvent::Keyboard(_))));
                            listener(&value, window, cx);
                        }
                    }),
            )
    }
}

fn harness(
    cx: &mut TestAppContext,
    checked: bool,
    disabled: bool,
) -> (&mut VisualTestContext, Reports, Rc<RefCell<usize>>) {
    cx.update(init_with_theme);
    let reports = Reports::default();
    let parent_clicks = Rc::new(RefCell::new(0));
    let (_, cx) = cx.add_window_view({
        let (reports, parent_clicks) = (reports.clone(), parent_clicks.clone());
        move |_, _| Harness {
            checked,
            disabled,
            reports,
            parent_clicks,
        }
    });
    cx.update(|window, cx| window.draw(cx).clear(cx));
    (cx, reports, parent_clicks)
}

/// gpui-base's `pointer_reports_the_next_value_once`, with a tap row: each input reports the next value once, not
/// from the keyboard.
#[gpui::test]
fn pointer_reports_the_next_value_once(cx: &mut TestAppContext) {
    for input in ["click", "tap"] {
        let (cx, reports, _) = harness(cx, false, false);
        let at = point(px(10.), px(10.));
        match input {
            "click" => cx.simulate_click(at, Modifiers::default()),
            _ => tap(cx, at),
        }
        assert_eq!(&*reports.borrow(), &[(true, false)], "{input}");
    }
}

/// gpui-base's `enter_and_space_report_one_native_keyboard_activation_each`: the app renders each value back, so the
/// two keys toggle on and off.
#[gpui::test]
fn enter_and_space_report_one_native_keyboard_activation_each(cx: &mut TestAppContext) {
    let (cx, reports, _) = harness(cx, false, false);
    cx.simulate_click(point(px(10.), px(10.)), Modifiers::default());
    reports.borrow_mut().clear();
    for key in ["enter", "space"] {
        press(cx, key);
    }
    assert_eq!(&*reports.borrow(), &[(false, true), (true, true)]);
}

/// gpui-base's `disabled_switch_is_inert_and_blocks_parent_activation`, plus a tap and a screen reader's Click.
#[gpui::test]
fn disabled_switch_is_inert_and_blocks_parent_activation(cx: &mut TestAppContext) {
    let (cx, reports, parent_clicks) = harness(cx, false, true);
    cx.simulate_a11y_activation();
    cx.simulate_click(point(px(10.), px(10.)), Modifiers::default());
    tap(cx, point(px(10.), px(10.)));
    cx.update(|window, cx| window.focus_next(cx));
    cx.simulate_keystrokes("enter space");
    act(cx, "Airplane mode", Action::Click, None);
    assert!(reports.borrow().is_empty());
    assert_eq!(*parent_clicks.borrow(), 0);
}

/// gpui-base's `accessibility_exposes_switch_role_label_and_toggled_state`, from the window's tree, and the screen
/// reader's Click toggling it.
#[gpui::test]
fn accessibility_exposes_switch_role_label_and_toggled_state(cx: &mut TestAppContext) {
    for (checked, disabled) in [(true, false), (false, true)] {
        let (cx, reports, _) = harness(cx, checked, disabled);
        cx.simulate_a11y_activation();
        let (_, switch) = node(cx, "Airplane mode");
        assert_eq!(switch.role(), Role::Switch);
        let toggled = if checked {
            Toggled::True
        } else {
            Toggled::False
        };
        assert_eq!(switch.toggled(), Some(toggled));
        assert_eq!(switch.supports_action(Action::Click), !disabled);
        assert_eq!(switch.is_disabled(), disabled);

        act(cx, "Airplane mode", Action::Click, None);
        let expected: &[(bool, bool)] = if disabled { &[] } else { &[(false, false)] };
        assert_eq!(&*reports.borrow(), expected, "disabled {disabled}");
    }
}

/// The thumb slides on the theme's `motion.toggle` (150 ms in the neutral preset), or lands at once under reduced
/// motion: (reduce motion, ms after the click) → where the thumb's left edge is, from off (2 px) to on (18 px).
#[gpui::test]
fn the_thumb_moves_with_the_theme_motion(cx: &mut TestAppContext) {
    let rows = [
        (ReduceMotion::Never, 0, Some(px(2.))),
        (ReduceMotion::Never, 60, None),
        (ReduceMotion::Never, 400, Some(px(18.))),
        (ReduceMotion::Always, 0, Some(px(18.))),
    ];
    for (reduce, ms, left) in rows {
        // The theme a window opens with: a thumb's motion keeps the reduce-motion setting it was made with.
        cx.update(|cx| {
            init_with_theme(cx);
            let mut theme = cx.global::<Theme>().clone();
            theme.motion.reduce_motion = reduce;
            theme.set(cx);
        });
        let (_, cx) = cx.add_window_view(|_, _| Harness {
            checked: false,
            disabled: false,
            reports: Reports::default(),
            parent_clicks: Rc::default(),
        });
        cx.update(|window, cx| window.draw(cx).clear(cx));
        let origin = cx.debug_bounds("switch-thumb").expect("thumb").origin.x;
        cx.simulate_click(point(px(10.), px(10.)), Modifiers::default());
        cx.update(|window, cx| window.draw(cx).clear(cx));
        cx.executor().advance_clock(Duration::from_millis(ms));
        cx.run_until_parked();
        cx.update(|window, cx| window.draw(cx).clear(cx));
        let moved = cx.debug_bounds("switch-thumb").expect("thumb").origin.x;
        let from_track = moved - (origin - px(2.));
        match left {
            Some(left) => assert_eq!(from_track, left, "{reduce:?} {ms} ms"),
            None => assert!(
                from_track > px(2.) && from_track < px(18.),
                "{reduce:?} {ms} ms: {from_track:?} is on its way"
            ),
        }
    }
}
