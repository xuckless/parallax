//! gpui-base's slider tests, one row or test per source test (named after it; the value-mapping ones went with
//! `ValueMapping`), plus each input through GPUI's test platform: keys, mouse, touch and the screen reader.

use std::{cell::RefCell, rc::Rc, time::Duration};

use gpui::{
    Context, Keystroke, Modifiers, MouseButton, PointerDevice, Render, TestAppContext, TouchEvent,
    TouchId, VisualTestContext,
    accesskit::{Action, ActionData},
    point, px,
};

use super::*;
use crate::{
    button::tests::{press, tap},
    test_support::init_with_theme,
    toggle_control::tests::{act, node, nodes},
};

#[test]
fn legacy_value_conversions_and_clamping_are_preserved() {
    assert_eq!(SliderValue::from(5.), SliderValue::Single(5.));
    assert_eq!(SliderValue::from((2., 8.)), SliderValue::Range(2., 8.));
    assert_eq!(SliderValue::from(2.0..8.0), SliderValue::Range(2., 8.));
    assert_eq!(
        SliderValue::Range(-1., 12.).clamp(0., 10.),
        SliderValue::Range(0., 10.)
    );
}

/// gpui-base's `legacy_linear_state_keeps_percentage_and_range_ordering` and
/// `min_can_be_set_above_the_default_max_before_max`: (state) → where the fill runs.
#[test]
fn fractions_follow_the_value_and_builder_order() {
    let rows = [
        (
            SliderState::new()
                .min(0.)
                .max(200.)
                .default_value((50., 150.)),
            0.25..0.75,
        ),
        (
            SliderState::new().min(150.).max(200.).default_value(175.),
            0.0..0.5,
        ),
        (
            SliderState::new()
                .default_value((160., 180.))
                .min(150.)
                .max(200.),
            0.2..0.6,
        ),
        // Clamped into the range.
        (SliderState::new().default_value(150.), 0.0..1.0),
        // An empty range stands at the start.
        (
            SliderState::new().min(5.).max(5.).default_value(5.),
            0.0..0.0,
        ),
    ];
    for (ix, (state, fractions)) in rows.into_iter().enumerate() {
        assert_eq!(state.fractions(), fractions, "row {ix}");
    }
}

/// gpui-base's `keys_map_to_steps`: (key, axis, rtl) → delta, with step 5 over a range of 100.
#[test]
fn keys_map_to_steps() {
    let h = Axis::Horizontal;
    let v = Axis::Vertical;
    let rows = [
        ("right", h, false, Some(5.)),
        ("left", h, false, Some(-5.)),
        ("up", h, false, Some(5.)),
        ("down", h, false, Some(-5.)),
        ("pageup", h, false, Some(50.)),
        ("pagedown", h, false, Some(-50.)),
        ("home", h, false, Some(-100.)),
        ("end", h, false, Some(100.)),
        ("right", v, false, Some(5.)),
        ("down", v, false, Some(-5.)),
        ("a", h, false, None),
        ("ctrl-right", h, false, None),
        ("shift-home", v, false, None),
        // Right to left turns only a horizontal slider's left and right.
        ("right", h, true, Some(-5.)),
        ("left", h, true, Some(5.)),
        ("up", h, true, Some(5.)),
        ("home", h, true, Some(-100.)),
        ("right", v, true, Some(5.)),
    ];
    for (key, axis, rtl, delta) in rows {
        let keystroke = Keystroke::parse(key).expect("a valid keystroke");
        assert_eq!(
            key_delta(&keystroke, axis, rtl, 5., 100.),
            delta,
            "{key} {axis:?} rtl {rtl}"
        );
    }
}

/// gpui-base's `dragging_snaps_from_min`: (value, min, max, step) → snapped.
#[test]
fn dragging_snaps_from_min() {
    let rows = [
        // Steps count from `min`: 3 + 5k, not multiples of 5.
        (9.4, 3., 100., 5., 8.),
        (11., 3., 100., 5., 13.),
        // A step past the end stays inside the range.
        (99., 3., 100., 5., 98.),
        (100., 0., 99., 10., 99.),
        // A step that is not a positive finite number leaves the value continuous.
        (42.5, 0., 100., 0., 42.5),
        (42.5, 0., 100., -5., 42.5),
        (42.5, 0., 100., f32::NAN, 42.5),
        (42.5, 0., 100., f32::INFINITY, 42.5),
    ];
    for (value, min, max, step, snapped) in rows {
        assert_eq!(
            snap_to_step(value, min, max, step),
            snapped,
            "{value} step {step}"
        );
    }
}

/// gpui-base's `accessibility_steps_move_only_the_stepped_thumb`, `accessibility_steps_land_on_the_step_grid`,
/// `stepping_leaves_an_invalid_value_or_range_alone` and `an_accessibility_step_keeps_a_range`:
/// (value, thumb, delta, min, max, step) → value.
#[test]
fn steps_move_one_thumb_onto_the_grid_and_clamp() {
    use SliderValue::{Range as R, Single as S};
    use Thumb::{End, Start};
    let rows = [
        (R(20., 60.), End, 1., 0., 100., 1., R(20., 61.), "end up"),
        (
            R(20., 20.),
            End,
            -1.,
            0.,
            100.,
            1.,
            R(20., 20.),
            "the end never passes the start",
        ),
        (S(99.5), End, 1., 0., 100., 1., S(100.), "clamped at max"),
        (S(0.), End, -1., 0., 100., 1., S(0.), "clamped at min"),
        (
            R(20., 60.),
            Start,
            -1.,
            0.,
            100.,
            1.,
            R(19., 60.),
            "start down",
        ),
        (
            R(60., 60.),
            Start,
            1.,
            0.,
            100.,
            1.,
            R(60., 60.),
            "the start never passes the end",
        ),
        (
            R(25., 61.),
            Start,
            100.,
            0.,
            100.,
            1.,
            R(61., 61.),
            "a thumb stops at the other",
        ),
        (S(33.), End, 10., 0., 100., 10., S(40.), "onto the grid up"),
        (
            S(33.),
            End,
            -10.,
            0.,
            100.,
            10.,
            S(20.),
            "onto the grid down",
        ),
        (
            S(33.),
            End,
            0.5,
            0.,
            100.,
            0.,
            S(33.5),
            "a continuous slider does not snap",
        ),
        (S(50.), End, 1., 100., 0., 1., S(50.), "min above max"),
        (
            R(60., 20.),
            Start,
            1.,
            0.,
            100.,
            1.,
            R(60., 20.),
            "a reversed range",
        ),
    ];
    for (value, thumb, delta, min, max, step, expected, why) in rows {
        assert_eq!(
            step_thumb(value, thumb, delta, min, max, step),
            expected,
            "{why}"
        );
    }
    let nan = step_thumb(S(f32::NAN), End, 1., 0., 100., 1.);
    assert!(nan.end().is_nan(), "a NaN value does not jump to max");
}

/// gpui-base's `a_continuous_slider_steps_by_a_hundredth_of_its_range`.
#[test]
fn a_continuous_slider_steps_by_a_hundredth_of_its_range() {
    for step in [0., -1., f32::NAN] {
        let state = SliderState::new().min(0.).max(200.).step(step);
        assert_eq!(state.accessibility_step(), 2., "step {step}");
    }
    assert_eq!(SliderState::new().step(5.).accessibility_step(), 5.);
}

/// A 200 px wide (or tall) slider and the events it emitted.
struct Harness {
    state: Entity<SliderState>,
    axis: Axis,
    disabled: bool,
}

impl Render for Harness {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div().w(px(200.)).h(px(200.)).flex().child(
            Slider::new(&self.state)
                .axis(self.axis)
                .disabled(self.disabled)
                .accessibility_label("Volume"),
        )
    }
}

type Events = Rc<RefCell<Vec<SliderEvent>>>;

struct Fixture<'a> {
    cx: &'a mut VisualTestContext,
    view: Entity<Harness>,
    state: Entity<SliderState>,
    events: Events,
}

impl Fixture<'_> {
    fn draw(&mut self) {
        self.cx.update(|window, cx| window.draw(cx).clear(cx));
    }

    fn value(&mut self) -> SliderValue {
        self.state.read_with(self.cx, |state, _| state.value())
    }

    fn take(&mut self) -> Vec<SliderEvent> {
        std::mem::take(&mut *self.events.borrow_mut())
    }

    fn focus(&mut self) {
        self.cx.update(|window, cx| {
            window.focus_next(cx);
            window.draw(cx).clear(cx);
        });
    }

    fn set_disabled(&mut self, disabled: bool) {
        self.view.update(self.cx, |view, cx| {
            view.disabled = disabled;
            cx.notify();
        });
        self.draw();
    }

    fn touch(&mut self, phase: TouchPhase, x: f32, y: f32) {
        self.cx.simulate_event(TouchEvent {
            id: TouchId(1),
            phase,
            position: point(px(x), px(y)),
            predicted_position: None,
            force: None,
            device: PointerDevice::Touch,
            time_stamp: None,
        });
        self.cx.executor().advance_clock(Duration::from_millis(16));
        self.cx.run_until_parked();
        self.draw();
    }
}

fn fixture(cx: &mut TestAppContext, state: SliderState, axis: Axis) -> Fixture<'_> {
    cx.update(init_with_theme);
    let events = Events::default();
    let (view, cx) = cx.add_window_view(|_, cx| Harness {
        state: cx.new(|_| state),
        axis,
        disabled: false,
    });
    let state = view.read_with(cx, |view, _| view.state.clone());
    cx.update({
        let events = events.clone();
        |_, cx| {
            cx.subscribe(&state, move |_, event: &SliderEvent, _| {
                events.borrow_mut().push(*event)
            })
            .detach()
        }
    });
    let mut f = Fixture {
        cx,
        view,
        state,
        events,
    };
    f.draw();
    f
}

/// The horizontal track's centre line: the root is the touch target's 48 px tall, the track centred in it.
const Y: f32 = 24.;

/// gpui-base's `a_focused_slider_steps_on_keys_and_reports_each_step`: each key row reports a change then a release
/// at the new value; at an end, with a modifier, or disabled, a key reports nothing.
#[gpui::test]
fn a_focused_slider_steps_on_keys_and_reports_each_step(cx: &mut TestAppContext) {
    let mut f = fixture(
        cx,
        SliderState::new().step(5.).default_value(50.),
        Axis::Horizontal,
    );
    f.focus();
    let rows = [
        ("right", 55.),
        ("left", 50.),
        ("up", 55.),
        ("down", 50.),
        ("pageup", 100.),
        ("pagedown", 50.),
        ("home", 0.),
        ("end", 100.),
    ];
    for (key, value) in rows {
        press(f.cx, key);
        let value = SliderValue::Single(value);
        assert_eq!(
            f.take(),
            [SliderEvent::Change(value), SliderEvent::Release(value)],
            "{key}"
        );
    }
    for key in ["end", "pageup", "ctrl-left"] {
        press(f.cx, key);
    }
    f.set_disabled(true);
    press(f.cx, "home");
    assert!(f.take().is_empty());
    assert_eq!(f.value(), SliderValue::Single(100.));
}

/// Right to left: a horizontal slider's right arrow moves toward its minimum.
#[gpui::test]
fn right_to_left_mirrors_left_and_right(cx: &mut TestAppContext) {
    let mut f = fixture(cx, SliderState::new().default_value(50.), Axis::Horizontal);
    f.cx.update(|_, cx| LayoutDirection::Rtl.set_global(cx));
    f.focus();
    for (key, value) in [("right", 49.), ("left", 50.), ("left", 51.), ("up", 52.)] {
        press(f.cx, key);
        assert_eq!(f.value(), SliderValue::Single(value), "{key}");
    }
}

/// Mouse: a press jumps the thumb to its step and reports a change, a drag follows, the release reports once.
/// (gpui-base's `a_drag_snaps_to_steps_counted_from_min` and `a_dropped_thumb_stands_at_its_value`.)
#[gpui::test]
fn a_press_jumps_and_a_drag_snaps_to_steps(cx: &mut TestAppContext) {
    let mut f = fixture(
        cx,
        SliderState::new().min(3.).max(103.).step(5.),
        Axis::Horizontal,
    );
    // 12 px of 200 is 6: between the steps 8 and 13 counted from 3, nearer 8.
    f.cx.simulate_mouse_down(
        point(px(12.), px(Y)),
        MouseButton::Left,
        Modifiers::default(),
    );
    f.draw();
    assert_eq!(f.value(), SliderValue::Single(8.));
    f.cx.simulate_mouse_move(
        point(px(60.), px(Y)),
        MouseButton::Left,
        Modifiers::default(),
    );
    f.cx.simulate_mouse_move(
        point(px(101.), px(Y)),
        MouseButton::Left,
        Modifiers::default(),
    );
    f.cx.simulate_mouse_up(
        point(px(101.), px(Y)),
        MouseButton::Left,
        Modifiers::default(),
    );
    f.draw();
    assert_eq!(f.value(), SliderValue::Single(53.));
    let events = f.take();
    assert_eq!(
        events.first(),
        Some(&SliderEvent::Change(SliderValue::Single(8.)))
    );
    assert_eq!(
        events.last(),
        Some(&SliderEvent::Release(SliderValue::Single(53.)))
    );
    let releases = events
        .iter()
        .filter(|event| matches!(event, SliderEvent::Release(_)))
        .count();
    assert_eq!(releases, 1);
    // Off the end the thumb stays at the end.
    f.cx.simulate_mouse_down(
        point(px(150.), px(Y)),
        MouseButton::Left,
        Modifiers::default(),
    );
    f.draw();
    // The first move starts GPUI's drag; the moves after it move the thumb.
    for x in [170., 400.] {
        f.cx.simulate_mouse_move(point(px(x), px(Y)), MouseButton::Left, Modifiers::default());
    }
    f.cx.simulate_mouse_up(
        point(px(400.), px(Y)),
        MouseButton::Left,
        Modifiers::default(),
    );
    assert_eq!(f.value(), SliderValue::Single(103.));
}

/// gpui-base's `a_right_to_left_slider_grows_from_the_right`: 30 px from the left is 70 px from the start edge.
#[gpui::test]
fn a_right_to_left_slider_grows_from_the_right(cx: &mut TestAppContext) {
    let mut f = fixture(cx, SliderState::new().step(25.), Axis::Horizontal);
    f.cx.update(|_, cx| LayoutDirection::Rtl.set_global(cx));
    f.draw();
    f.cx.simulate_click(point(px(60.), px(Y)), Modifiers::default());
    assert_eq!(f.value(), SliderValue::Single(75.));
}

/// Vertical: the minimum is at the bottom; up and down step it.
#[gpui::test]
fn a_vertical_slider_grows_upward(cx: &mut TestAppContext) {
    let mut f = fixture(cx, SliderState::new().step(25.), Axis::Vertical);
    f.cx.simulate_click(point(px(24.), px(40.)), Modifiers::default());
    assert_eq!(f.value(), SliderValue::Single(75.));
    press(f.cx, "down");
    assert_eq!(f.value(), SliderValue::Single(50.));
}

/// gpui-base's `a_zero_step_drags_continuously`.
#[gpui::test]
fn a_zero_step_drags_continuously(cx: &mut TestAppContext) {
    for step in [0., -5., f32::NAN, f32::INFINITY] {
        let mut f = fixture(cx, SliderState::new().step(step), Axis::Horizontal);
        f.cx.simulate_click(point(px(60.), px(Y)), Modifiers::default());
        let value = f.value().end();
        assert!((value - 30.).abs() < 1e-3, "step {step}: {value}");
    }
}

/// Touch: a tap jumps the thumb (GPUI's touch to mouse); a drag moves it once past the touch slop, with one release.
#[gpui::test]
fn a_tap_jumps_and_a_touch_drag_moves_the_thumb(cx: &mut TestAppContext) {
    let mut f = fixture(cx, SliderState::new(), Axis::Horizontal);
    tap(f.cx, point(px(150.), px(Y)));
    assert_eq!(f.value(), SliderValue::Single(75.));
    f.take();

    f.touch(TouchPhase::Started, 40., Y);
    f.touch(TouchPhase::Moved, 42., Y);
    assert_eq!(
        f.value(),
        SliderValue::Single(75.),
        "inside the slop the thumb stays"
    );
    f.touch(TouchPhase::Moved, 80., Y);
    f.touch(TouchPhase::Moved, 100., Y);
    f.touch(TouchPhase::Ended, 100., Y);
    assert_eq!(f.value(), SliderValue::Single(50.));
    let releases: Vec<_> = f
        .take()
        .into_iter()
        .filter(|event| matches!(event, SliderEvent::Release(_)))
        .collect();
    assert_eq!(releases, [SliderEvent::Release(SliderValue::Single(50.))]);
}

/// Disabled: no key, click, tap, drag or screen reader action changes the value.
#[gpui::test]
fn a_disabled_slider_rejects_every_input(cx: &mut TestAppContext) {
    let mut f = fixture(cx, SliderState::new().default_value(50.), Axis::Horizontal);
    f.cx.simulate_a11y_activation();
    f.set_disabled(true);
    f.focus();
    press(f.cx, "right");
    f.cx.simulate_click(point(px(20.), px(Y)), Modifiers::default());
    tap(f.cx, point(px(20.), px(Y)));
    f.touch(TouchPhase::Started, 40., Y);
    f.touch(TouchPhase::Moved, 120., Y);
    f.touch(TouchPhase::Ended, 120., Y);
    for (action, data) in [
        (Action::Increment, None),
        (Action::SetValue, Some(ActionData::NumericValue(10.))),
    ] {
        act(f.cx, "Volume", action, data);
    }
    assert_eq!(f.value(), SliderValue::Single(50.));
    assert!(f.take().is_empty());
    let (_, slider) = node(f.cx, "Volume");
    assert!(slider.is_disabled());
}

/// gpui-base's `a_slider_takes_focus_on_its_own_node`, `a_continuous_slider_reports_a_usable_step`,
/// `an_accessibility_step_reports_a_change_then_a_release` and `accessibility_set_value_moves_the_reported_thumb`,
/// through the window's tree: the node's numbers, then each action row → value.
#[gpui::test]
fn screen_readers_read_and_move_the_slider(cx: &mut TestAppContext) {
    let mut f = fixture(
        cx,
        SliderState::new().step(5.).default_value(50.),
        Axis::Horizontal,
    );
    f.cx.simulate_a11y_activation();
    f.focus();
    let (_, slider) = node(f.cx, "Volume");
    assert_eq!(slider.role(), Role::Slider);
    assert_eq!(slider.numeric_value(), Some(50.));
    assert_eq!(slider.min_numeric_value(), Some(0.));
    assert_eq!(slider.max_numeric_value(), Some(100.));
    assert_eq!(slider.numeric_value_step(), Some(5.));
    for action in [
        Action::Increment,
        Action::Decrement,
        Action::SetValue,
        Action::Focus,
    ] {
        assert!(slider.supports_action(action), "{action:?}");
    }

    let rows = [
        (Action::Increment, None, 55.),
        (Action::Decrement, None, 50.),
        (Action::SetValue, Some(ActionData::NumericValue(72.)), 70.),
        (
            Action::SetValue,
            Some(ActionData::NumericValue(f64::NAN)),
            70.,
        ),
        (Action::SetValue, Some(ActionData::NumericValue(500.)), 100.),
        (Action::Increment, None, 100.),
    ];
    for (action, data, value) in rows {
        act(f.cx, "Volume", action, data.clone());
        assert_eq!(f.value(), SliderValue::Single(value), "{action:?} {data:?}");
        let (_, slider) = node(f.cx, "Volume");
        assert_eq!(slider.numeric_value(), Some(f64::from(value)));
    }
    // One change and one release per action that moved it (four of six).
    assert_eq!(f.take().len(), 8);
}

/// A range: one slider node per thumb, each bounded by the other, each with its own keys.
#[gpui::test]
fn a_range_has_a_slider_node_per_thumb(cx: &mut TestAppContext) {
    let mut f = fixture(
        cx,
        SliderState::new().default_value((20., 60.)),
        Axis::Horizontal,
    );
    f.cx.simulate_a11y_activation();
    let thumbs = |cx: &mut VisualTestContext| {
        let mut thumbs: Vec<_> = nodes(cx)
            .into_iter()
            .filter(|(_, node)| node.role() == Role::Slider)
            .map(|(_, node)| {
                (
                    node.numeric_value(),
                    node.min_numeric_value(),
                    node.max_numeric_value(),
                )
            })
            .collect();
        thumbs.sort_by(|a, b| a.partial_cmp(b).expect("numbers"));
        thumbs
    };
    assert_eq!(
        thumbs(f.cx),
        [
            (Some(20.), Some(0.), Some(60.)),
            (Some(60.), Some(20.), Some(100.))
        ]
    );
    // Tab reaches the start thumb, then the end thumb.
    f.focus();
    press(f.cx, "end");
    assert_eq!(
        f.value(),
        SliderValue::Range(60., 60.),
        "the start stops at the end"
    );
    f.focus();
    press(f.cx, "home");
    assert_eq!(
        f.value(),
        SliderValue::Range(60., 60.),
        "the end stops at the start"
    );
    press(f.cx, "end");
    assert_eq!(f.value(), SliderValue::Range(60., 100.));
    // A press moves the nearer thumb.
    f.cx.simulate_click(point(px(20.), px(Y)), Modifiers::default());
    assert_eq!(f.value(), SliderValue::Range(10., 100.));
}
