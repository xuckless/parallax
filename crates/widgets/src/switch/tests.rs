//! gpui-base's switch tests, one per source test (named after it), plus touch, the screen reader's Click and the
//! thumb's motion.

use std::{cell::RefCell, rc::Rc, time::Duration};

use gpui::{
    ClickEvent, Context, Modifiers, MouseButton, Render, TestAppContext, TouchPhase,
    VisualTestContext, accesskit::Action, div, point, px,
};
use parallax_motion::ReduceMotion;

use super::*;
use crate::{
    LabelSide, LayoutDirection, Theme,
    button::tests::{press, tap, touch},
    test_support::{init_with_theme, redraw_with_sheet},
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
) -> (VisualTestContext, Reports, Rc<RefCell<usize>>) {
    cx.update(init_with_theme);
    let reports = Reports::default();
    let parent_clicks = Rc::new(RefCell::new(0));
    let (_, mut cx) = cx.add_window_view({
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
        let (ref mut cx, reports, _) = harness(cx, false, false);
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
    let (ref mut cx, reports, _) = harness(cx, false, false);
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
    let (ref mut cx, reports, parent_clicks) = harness(cx, false, true);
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
        let (ref mut cx, reports, _) = harness(cx, checked, disabled);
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
        let (_, ref mut cx) = cx.add_window_view(|_, _| Harness {
            checked: false,
            disabled: false,
            reports: Reports::default(),
            parent_clicks: Rc::default(),
        });
        cx.update(|window, cx| window.draw(cx).clear(cx));
        let origin = cx.debug_bounds("switch-thumb").expect("thumb").origin.x;
        cx.simulate_click(point(px(10.), px(10.)), Modifiers::default());
        cx.update(|window, cx| window.draw(cx).clear(cx));
        cx.advance_clock(Duration::from_millis(ms));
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

/// Flutter's switch drag (`_handleDragUpdate`/`_handleDragEnd`), by mouse and by finger: (input, x positions after
/// the press at the thumb, what the switch reported). The track starts at x 2 (the focus ring's border); the thumb
/// rests at 4 off and travels 16 px, so letting go at or past 8 px of travel flips it. A mouse's first move past
/// GPUI's 2 px threshold starts the drag; the moves after it move the thumb.
#[gpui::test]
fn dragging_the_thumb_past_halfway_flips_the_switch(cx: &mut TestAppContext) {
    // (input, x positions, reports, clicks that reached the parent: a drag is the switch's alone).
    let rows: [(&str, &[f32], Reported, usize); 6] = [
        ("mouse", &[15., 30.], &[(true, false)], 0),
        ("mouse", &[15., 19.], &[], 0),
        ("mouse", &[15., 40., 13.], &[], 0),
        ("touch", &[14., 40.], &[(true, false)], 0),
        ("touch", &[14., 40., 14.], &[], 0),
        // Inside the touch slop it stays a tap, which toggles and bubbles as any click.
        ("touch", &[14., 16.], &[(true, false)], 1),
    ];
    for (input, xs, expected, parent) in rows {
        let (ref mut cx, reports, parent_clicks) = harness(cx, false, false);
        let at = |x: f32| point(px(x), px(50.));
        let last = at(*xs.last().expect("a move"));
        match input {
            "mouse" => {
                cx.simulate_mouse_down(at(12.), MouseButton::Left, Modifiers::default());
                for &x in xs {
                    cx.simulate_mouse_move(at(x), MouseButton::Left, Modifiers::default());
                }
                cx.simulate_mouse_up(last, MouseButton::Left, Modifiers::default());
            }
            _ => {
                touch(cx, TouchPhase::Started, at(12.));
                for &x in xs {
                    touch(cx, TouchPhase::Moved, at(x));
                }
                touch(cx, TouchPhase::Ended, last);
            }
        }
        cx.update(|window, cx| window.draw(cx).clear(cx));
        assert_eq!(&*reports.borrow(), expected, "{input} {xs:?}");
        assert_eq!(*parent_clicks.borrow(), parent, "{input} {xs:?}");
    }
}

/// A drag on a disabled switch moves nothing and reports nothing.
#[gpui::test]
fn a_disabled_switch_cannot_be_dragged(cx: &mut TestAppContext) {
    let (ref mut cx, reports, _) = harness(cx, false, true);
    let at = |x: f32| point(px(x), px(50.));
    cx.simulate_mouse_down(at(12.), MouseButton::Left, Modifiers::default());
    for x in [15., 30.] {
        cx.simulate_mouse_move(at(x), MouseButton::Left, Modifiers::default());
    }
    cx.simulate_mouse_up(at(30.), MouseButton::Left, Modifiers::default());
    touch(cx, TouchPhase::Started, at(12.));
    touch(cx, TouchPhase::Moved, at(40.));
    touch(cx, TouchPhase::Ended, at(40.));
    assert!(reports.borrow().is_empty());
}

/// A labelled switch laid out for the layout rows.
struct Laid {
    checked: bool,
    side: LabelSide,
    size: crate::ControlSize,
}

impl Render for Laid {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div().w(px(200.)).child(
            Switch::new("laid")
                .checked(self.checked)
                .label_side(self.side)
                .size(self.size)
                .child(
                    div()
                        .debug_selector(|| "switch-label".into())
                        .child("Wi-Fi"),
                ),
        )
    }
}

fn laid(
    cx: &mut TestAppContext,
    checked: bool,
    side: LabelSide,
    size: crate::ControlSize,
    rtl: bool,
) -> VisualTestContext {
    cx.update(|cx| {
        init_with_theme(cx);
        let direction = if rtl {
            LayoutDirection::Rtl
        } else {
            LayoutDirection::Ltr
        };
        direction.set_global(cx);
    });
    let (_, mut cx) = cx.add_window_view(move |_, _| Laid {
        checked,
        side,
        size,
    });
    cx.update(|window, cx| window.draw(cx).clear(cx));
    cx
}

/// The thumb rests on the start edge (gpui-kit's `inset_s`, Flutter's text direction): (checked, rtl) → the thumb's
/// distance from the track's left edge (inset 2, travel 16).
#[gpui::test]
fn the_thumb_rests_on_the_start_edge(cx: &mut TestAppContext) {
    let rows = [
        (false, false, px(2.)),
        (true, false, px(18.)),
        (false, true, px(18.)),
        (true, true, px(2.)),
    ];
    for (checked, rtl, left) in rows {
        let cx = &mut laid(cx, checked, LabelSide::End, crate::ControlSize::Medium, rtl);
        let track = cx.debug_bounds("switch-track").expect("track");
        let thumb = cx.debug_bounds("switch-thumb").expect("thumb");
        assert_eq!(
            thumb.origin.x - track.origin.x,
            left,
            "checked {checked} rtl {rtl}"
        );
    }
}

/// gpui-kit's `label_side`, logical: (side, rtl) → whether the label sits left of the track.
#[gpui::test]
fn the_label_side_is_logical(cx: &mut TestAppContext) {
    let rows = [
        (LabelSide::End, false, false),
        (LabelSide::Start, false, true),
        (LabelSide::End, true, true),
        (LabelSide::Start, true, false),
    ];
    for (side, rtl, label_left) in rows {
        let cx = &mut laid(cx, false, side, crate::ControlSize::Medium, rtl);
        let track = cx.debug_bounds("switch-track").expect("track");
        let label = cx.debug_bounds("switch-label").expect("label");
        assert_eq!(
            label.origin.x < track.origin.x,
            label_left,
            "{side:?} rtl {rtl}"
        );
    }
}

/// gpui-kit's `Sizable` switch sizes: (size) → the track's width and height.
#[gpui::test]
fn sizes_come_from_the_theme_table(cx: &mut TestAppContext) {
    use crate::ControlSize::{Large, Medium, Small};
    for (size, w, h) in [(Small, 28., 16.), (Medium, 36., 20.), (Large, 44., 24.)] {
        let cx = &mut laid(cx, false, LabelSide::End, size, false);
        let track = cx.debug_bounds("switch-track").expect("track");
        assert_eq!(track.size, gpui::size(px(w), px(h)), "{size:?}");
    }
}

/// A switch with a test's builder settings.
struct Restyled {
    checked: bool,
    configure: fn(Switch) -> Switch,
}

impl Render for Restyled {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div().w(px(200.)).child((self.configure)(
            Switch::new("restyled")
                .debug_selector(|| "switch-root".into())
                .checked(self.checked),
        ))
    }
}

fn restyled(
    cx: &mut TestAppContext,
    checked: bool,
    configure: fn(Switch) -> Switch,
) -> (VisualTestContext, gpui::Entity<Restyled>) {
    cx.update(init_with_theme);
    let (view, mut cx) = cx.add_window_view(move |_, _| Restyled { checked, configure });
    cx.update(|window, cx| window.draw(cx).clear(cx));
    (cx, view)
}

/// The styling contract: a root style, a part style and a part × state style each take effect, and a thumb slot is
/// drawn. (row, checked, configure, selector, expected height).
#[gpui::test]
fn styles_refine_the_root_and_parts(cx: &mut TestAppContext) {
    use crate::{State, TogglePart};
    let rows: [(&str, bool, Configure, &str, f32); 5] = [
        ("root", false, |s| s.h(px(70.)), "switch-root", 70.),
        (
            "part",
            false,
            |s| s.part(TogglePart::Indicator, |s| s.h(px(30.))),
            "switch-track",
            30.,
        ),
        (
            "part x state, off",
            false,
            |s| s.part_state(TogglePart::Thumb, State::Checked, |s| s.size(px(10.))),
            "switch-thumb",
            16.,
        ),
        (
            "part x state, on",
            true,
            |s| s.part_state(TogglePart::Thumb, State::Checked, |s| s.size(px(10.))),
            "switch-thumb",
            10.,
        ),
        (
            "slot",
            true,
            |s| {
                s.slot(|_| {
                    div()
                        .debug_selector(|| "thumb-icon".into())
                        .size(px(6.))
                        .into_any_element()
                })
            },
            "thumb-icon",
            6.,
        ),
    ];
    for (row, checked, configure, selector, height) in rows {
        let (ref mut cx, _) = restyled(cx, checked, configure);
        let bounds = cx.debug_bounds(selector).expect(selector);
        assert_eq!(bounds.size.height, px(height), "{row}");
    }
}

/// The thumb motion: the theme's 150 ms slide is done after 400 ms; an app's 1 s one is still on its way.
#[gpui::test]
fn the_thumb_motion_can_be_overridden(cx: &mut TestAppContext) {
    let rows: [(Configure, bool); 2] = [
        (|s| s, false),
        (
            |s| {
                s.motion(|m| {
                    m.thumb(parallax_motion::Timing::new(
                        Duration::from_secs(1),
                        parallax_motion::Curves::LINEAR,
                    ))
                })
            },
            true,
        ),
    ];
    for (configure, moving) in rows {
        let (ref mut cx, view) = restyled(cx, false, configure);
        let track = cx.debug_bounds("switch-track").expect("track").origin.x;
        view.update(cx, |view, cx| {
            view.checked = true;
            cx.notify();
        });
        cx.update(|window, cx| window.draw(cx).clear(cx));
        cx.advance_clock(Duration::from_millis(400));
        cx.run_until_parked();
        cx.update(|window, cx| window.draw(cx).clear(cx));
        let left = cx.debug_bounds("switch-thumb").expect("thumb").origin.x - track;
        assert_eq!(left < px(18.), moving, "{left:?}");
    }
}

/// A test row's builder settings.
type Configure = fn(Switch) -> Switch;

/// What a drag row expects the switch to report.
type Reported = &'static [(bool, bool)];

/// The theme sheet (docs/widgets-styling.md): a row in `theme.styles.switch` takes effect, and the app's own row
/// beats it. (row, configure, expected track height)
#[gpui::test]
fn a_theme_sheet_row_takes_effect_and_an_app_row_beats_it(cx: &mut TestAppContext) {
    use crate::{ThemeStyles, TogglePart};
    let rows: [(&str, Configure, f32); 2] = [
        ("the sheet's row", |s| s, 30.),
        (
            "the app's row beats it",
            |s| s.part(TogglePart::Indicator, |s| s.h(px(40.))),
            40.,
        ),
    ];
    for (row, configure, height) in rows {
        let (ref mut cx, _) = restyled(cx, false, configure);
        redraw_with_sheet(cx, |s| ThemeStyles {
            switch: s.switch.part(TogglePart::Indicator, |s| s.h(px(30.))),
            ..s
        });
        let bounds = cx.debug_bounds("switch-track").expect("track");
        assert_eq!(bounds.size.height, px(height), "{row}");
    }
}

/// G5: the thumb's size by state, the strongest of pressed, hovered, then on or off that the token sets.
/// (name, tokens, pressed, hovered, checked, expected)
#[test]
fn the_thumb_size_follows_its_state() {
    let [small, wide, big] =
        [(10., 8.), (24., 14.), (28., 28.)].map(|(w, h)| gpui::size(px(w), px(h)));
    let tokens = SwitchThumb {
        off: Some(small),
        on: Some(big),
        pressed: Some(wide),
        hover: None,
        icon: false,
    };
    let rows = [
        ("off", false, false, false, Some(small)),
        ("on", false, false, true, Some(big)),
        ("pressed beats on", true, false, true, Some(wide)),
        (
            "no hover size falls to off",
            false,
            true,
            false,
            Some(small),
        ),
    ];
    for (name, pressed, hovered, checked, expected) in rows {
        assert_eq!(
            thumb_extent(tokens, pressed, hovered, checked),
            expected,
            "{name}"
        );
    }
    assert_eq!(
        thumb_extent(SwitchThumb::default(), true, true, true),
        None,
        "the default keeps the metrics' thumb"
    );
}
