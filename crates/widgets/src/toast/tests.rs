//! Toasts on GPUI's test platform: gpui-kit's notification-list rows (named after the source test), Flutter's
//! snack bar and `Dismissible` rows, Sonner's pauses, update by id and promise; keyboard, mouse, touch and screen
//! reader; placement, insets and the layout direction; the styling contract.

use std::{cell::RefCell, rc::Rc, time::Duration};

use gpui::{
    AppContext as _, Context, Edges, FocusHandle, Modifiers, PointerDevice, Render, TestAppContext,
    TouchEvent, TouchId, VisualTestContext, WindowInsets, WindowVisibility,
    accesskit::{Live, Role as A11yRole},
    size,
};

use super::*;
use crate::test_support::{init_with_theme, redraw_with_sheet};

/// App content: one focusable button, where focus starts.
struct Content {
    focus: FocusHandle,
}

impl Render for Content {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div().size_full().child(
            Button::new("app-button")
                .track_focus(&self.focus)
                .child("App"),
        )
    }
}

fn harness(cx: &mut TestAppContext) -> (VisualTestContext, FocusHandle) {
    cx.update(init_with_theme);
    let focus = cx.update(|cx| cx.focus_handle());
    let (_, mut cx) = cx.add_window_view({
        let focus = focus.clone();
        move |window, cx| {
            let content = cx.new(|_| Content { focus });
            Root::new(content, window, cx)
        }
    });
    cx.simulate_resize(size(px(800.), px(600.)));
    cx.update(|window, _| window.activate_window());
    cx.update(|window, cx| {
        focus.focus(window, cx);
        window.draw(cx).clear(cx);
    });
    (cx, focus)
}

/// `ms` of frames, 16 ms apart, each drawn as a display would.
fn frames(cx: &mut VisualTestContext, ms: u64) {
    for _ in 0..ms / 16 {
        cx.advance_clock(Duration::from_millis(16));
        cx.run_until_parked_with_frame();
        cx.update(|window, cx| window.draw(cx).clear(cx));
    }
}

fn show(cx: &mut VisualTestContext, toast: Toast) {
    cx.update(|window, cx| {
        Toasts::show(window, cx, toast).expect("the window's root is a Root");
    });
    frames(cx, 480);
}

fn toasts(cx: &mut VisualTestContext) -> Vec<(String, Life)> {
    cx.update(|window, cx| {
        let layer = Toasts::layer(window, cx).expect("a toast layer");
        layer
            .read(cx)
            .toasts()
            .into_iter()
            .map(|(id, life)| (id.to_string(), life))
            .collect()
    })
}

fn shown(cx: &mut VisualTestContext) -> Vec<String> {
    toasts(cx)
        .into_iter()
        .filter(|(_, life)| matches!(life, Life::Shown { .. }))
        .map(|(id, _)| id)
        .collect()
}

fn bounds(cx: &mut VisualTestContext, id: &str) -> Bounds<Pixels> {
    let selector = format!("toast-{id}");
    let selector: &'static str = Box::leak(selector.into_boxed_str());
    cx.debug_bounds(selector).expect(selector)
}

type Closes = Rc<RefCell<Vec<ToastCloseReason>>>;

fn recorded(id: &str, closes: &Closes) -> Toast {
    let closes = closes.clone();
    Toast::new("Saved")
        .id(id.to_string())
        .description("The file is on this device.")
        .on_close(move |reason, _, _| closes.borrow_mut().push(reason))
}

/// Flutter `SnackBar`'s live region and gpui-kit's alert role: each status's role and politeness, the label read
/// out, and no focus taken. (name, status, role, live)
#[gpui::test]
fn a_toast_is_a_live_region_that_keeps_focus_away(cx: &mut TestAppContext) {
    let rows = [
        (
            "info is polite",
            Status::Info,
            A11yRole::Status,
            Live::Polite,
        ),
        (
            "success is polite",
            Status::Success,
            A11yRole::Status,
            Live::Polite,
        ),
        (
            "danger is assertive",
            Status::Danger,
            A11yRole::Alert,
            Live::Assertive,
        ),
    ];
    for (name, status, role, live) in rows {
        let (ref mut cx, focus) = harness(cx);
        cx.simulate_a11y_activation();
        show(
            cx,
            Toast::new("Saved")
                .id("t")
                .description("Done.")
                .status(status),
        );
        let nodes = cx.a11y_tree_updates().pop().expect("a tree update").nodes;
        let (_, node) = nodes
            .iter()
            .find(|(_, node)| node.author_id() == Some("t"))
            .expect("the toast node");
        assert_eq!((node.role(), node.live()), (role, Some(live)), "{name}");
        assert_eq!(node.label(), Some("Saved. Done."), "{name}");
        cx.update(|window, _| assert!(focus.is_focused(window), "{name}: focus stays"));
        let close = nodes
            .iter()
            .find(|(_, node)| node.author_id() == Some("t-close"));
        assert_eq!(close.and_then(|(_, n)| n.label()), Some("Close"), "{name}");
    }
}

/// gpui-kit `closing_toast_stays_mounted_until_its_transition_finishes` and Flutter's 4 s display duration: a toast
/// leaves by itself, stays drawn while it fades, then is gone.
#[gpui::test]
fn closing_toast_stays_mounted_until_its_transition_finishes(cx: &mut TestAppContext) {
    let (ref mut cx, _) = harness(cx);
    let closes = Closes::default();
    show(cx, recorded("a", &closes));
    assert_eq!(shown(cx), ["a"]);
    frames(cx, 3600);
    assert_eq!(
        toasts(cx),
        [("a".into(), Life::Leaving(ToastCloseReason::Timeout))]
    );
    assert!(cx.debug_bounds("toast-a").is_some(), "drawn while it fades");
    frames(cx, 400);
    assert!(toasts(cx).is_empty());
    assert_eq!(*closes.borrow(), [ToastCloseReason::Timeout]);
}

/// Sonner's pauses: the countdown holds while the pointer is over the toasts, a finger is held on one or the window
/// is hidden, and runs on after. (name, pause, resume)
#[gpui::test]
fn a_countdown_holds_while_hovered_held_or_hidden(cx: &mut TestAppContext) {
    type Step = fn(&mut VisualTestContext, Point<Pixels>);
    let rows: [(&str, Step, Step); 3] = [
        (
            "hover",
            |cx, at| cx.simulate_mouse_move(at, None, Modifiers::default()),
            |cx, _| cx.simulate_mouse_move(point(px(5.), px(5.)), None, Modifiers::default()),
        ),
        (
            "a finger held",
            |cx, at| touch(cx, TouchPhase::Started, at),
            |cx, at| touch(cx, TouchPhase::Ended, at),
        ),
        (
            "the app in the background",
            |cx, _| cx.simulate_visibility_change(WindowVisibility::Hidden),
            |cx, _| cx.simulate_visibility_change(WindowVisibility::Visible),
        ),
    ];
    for (name, pause, resume) in rows {
        let (ref mut cx, _) = harness(cx);
        show(cx, Toast::new("Saved").id("a").close_button(false));
        let at = bounds(cx, "a").center();
        pause(cx, at);
        frames(cx, 6000);
        assert_eq!(shown(cx), ["a"], "{name}: held");
        resume(cx, at);
        frames(cx, 4000);
        assert!(shown(cx).is_empty(), "{name}: runs on");
    }
}

/// Flutter: a snack bar with an action does not time out while a screen reader runs (`accessibleNavigation`).
#[gpui::test]
fn an_action_waits_for_a_screen_reader_user(cx: &mut TestAppContext) {
    for (screen_reader, stays) in [(false, false), (true, true)] {
        let (ref mut cx, _) = harness(cx);
        if screen_reader {
            cx.simulate_a11y_activation();
        }
        show(cx, Toast::new("Deleted").id("a").action("Undo", |_, _| {}));
        frames(cx, 5000);
        assert_eq!(shown(cx) == ["a"], stays, "screen reader {screen_reader}");
    }
}

/// Sonner: showing an id that shows updates it in place (dedupe); `promise` shows a spinner until the work ends,
/// then the same toast says how it went.
#[gpui::test]
fn an_id_updates_in_place_and_a_promise_resolves(cx: &mut TestAppContext) {
    let (ref mut cx, _) = harness(cx);
    cx.simulate_a11y_activation();
    show(cx, Toast::new("Uploading").id("up"));
    show(cx, Toast::new("Uploading 50%").id("up"));
    assert_eq!(toasts(cx).len(), 1, "one toast");
    let label = |cx: &mut VisualTestContext| {
        let nodes = cx.a11y_tree_updates().pop().expect("a tree update").nodes;
        nodes
            .iter()
            .find(|(_, node)| node.author_id() == Some("up"))
            .and_then(|(_, node)| node.label().map(str::to_string))
    };
    assert_eq!(label(cx).as_deref(), Some("Uploading 50%"));

    let executor = cx.executor();
    cx.update(|window, cx| {
        Toasts::promise(
            window,
            cx,
            Toast::new("Saving").id("up"),
            async move {
                executor.timer(Duration::from_secs(6)).await;
                Ok::<u32, ()>(3)
            },
            |n| Toast::new(format!("Saved {n} files")).status(Status::Success),
            |_| Toast::new("Failed").status(Status::Danger),
        )
        .expect("a Root");
    });
    frames(cx, 5000);
    assert_eq!(shown(cx), ["up"], "loading never times out");
    assert!(cx.debug_bounds("spinner-indicator").is_some(), "a spinner");
    frames(cx, 1100);
    assert_eq!(label(cx).as_deref(), Some("Saved 3 files"));
    frames(cx, 4500);
    assert!(shown(cx).is_empty(), "the result times out");
}

/// Flutter `ScaffoldMessenger`: one snack bar at a time; Sonner's stack shows the newest `max_visible`.
/// (name, mode, toasts drawn)
#[gpui::test]
fn queue_shows_one_and_stack_shows_the_newest(cx: &mut TestAppContext) {
    let rows = [
        ("queue", ToastMode::Queue, vec!["a"]),
        ("stack of 3", ToastMode::Stack, vec!["b", "c", "d"]),
        ("expanded", ToastMode::Expanded, vec!["b", "c", "d"]),
    ];
    for (name, mode, drawn) in rows {
        let (ref mut cx, _) = harness(cx);
        cx.update(|window, cx| Toasts::configure(window, cx, |c| c.mode(mode)).expect("a Root"));
        for id in ["a", "b", "c", "d"] {
            show(cx, Toast::new(id).id(id).timeout(ToastTimeout::Never));
        }
        let found: Vec<&str> = ["a", "b", "c", "d"]
            .into_iter()
            .filter(|id| {
                let selector: &'static str = Box::leak(format!("toast-{id}").into_boxed_str());
                cx.debug_bounds(selector).is_some()
            })
            .collect();
        assert_eq!(found, drawn, "{name}");
    }
}

/// Keyboard (Radix Toast): the hotkey moves focus to the newest toast, Escape closes it and focus goes back to where
/// it was.
#[gpui::test]
fn the_hotkey_focuses_and_escape_closes(cx: &mut TestAppContext) {
    let (ref mut cx, focus) = harness(cx);
    let closes = Closes::default();
    show(cx, recorded("a", &closes));
    cx.simulate_keystrokes("f6");
    frames(cx, 32);
    let focused = cx.update(|window, cx| {
        let layer = Toasts::layer(window, cx).expect("a toast layer");
        let toasts = layer.read(cx);
        toasts
            .manager
            .get(&"a".into())
            .is_some_and(|(entry, _)| entry.focus.is_focused(window))
    });
    assert!(focused, "F6 focuses the toast");
    frames(cx, 6000);
    assert_eq!(shown(cx), ["a"], "focus holds the countdown");
    cx.simulate_keystrokes("escape");
    frames(cx, 400);
    assert!(toasts(cx).is_empty());
    assert_eq!(*closes.borrow(), [ToastCloseReason::Escape]);
    cx.update(|window, _| assert!(focus.is_focused(window), "focus returns"));
}

/// Mouse and touch on the close button, and a screen reader's click: each closes the toast. (name, how)
#[gpui::test]
fn the_close_button_closes(cx: &mut TestAppContext) {
    type Press = fn(&mut VisualTestContext, Point<Pixels>);
    let rows: [(&str, Press); 2] = [
        ("mouse", |cx, at| {
            cx.simulate_click(at, Modifiers::default())
        }),
        ("touch", |cx, at| {
            touch(cx, TouchPhase::Started, at);
            touch(cx, TouchPhase::Ended, at);
        }),
    ];
    for (name, press) in rows {
        let (ref mut cx, _) = harness(cx);
        let closes = Closes::default();
        show(cx, recorded("a", &closes));
        let target = close_centre(cx);
        press(cx, target);
        frames(cx, 400);
        assert!(toasts(cx).is_empty(), "{name}");
        assert_eq!(*closes.borrow(), [ToastCloseReason::Close], "{name}");
    }
}

/// The close button's centre: the toast's end, half a touch target in from its edge.
fn close_centre(cx: &mut VisualTestContext) -> Point<Pixels> {
    let target = cx.update(|_, cx| cx.theme().size.min_touch_target);
    let padding = cx.update(|_, cx| cx.theme().size.overlay_padding);
    let toast = bounds(cx, "a");
    point(toast.right() - padding - target / 2., toast.center().y)
}

/// A finger event, then a frame drawn (no time passes: the caller moves the clock).
fn touch(cx: &mut VisualTestContext, phase: TouchPhase, position: Point<Pixels>) {
    cx.simulate_event(TouchEvent::new(TouchId(7), phase, position));
    cx.run_until_parked_with_frame();
    cx.update(|window, cx| window.draw(cx).clear(cx));
}

/// Flutter's dismissible_test.dart by touch and by mouse, swiping down at the bottom: a drag past 40 % dismisses,
/// a quick flick dismisses, a slow short drag goes back. (name, distance, steps, ms per step, dismissed)
#[gpui::test]
fn a_swipe_dismisses_by_dismissibles_rule(cx: &mut TestAppContext) {
    // The swipe starts past the pointer's pan slop (36 px for a finger), which is not part of its extent.
    let rows = [
        ("drag past the threshold", 140., 14, 30, true),
        ("fling", 80., 16, 4, true),
        ("slow short drag returns", 50., 10, 60, false),
    ];
    for device in [PointerDevice::Touch, PointerDevice::Mouse] {
        for (name, distance, steps, step_ms, dismissed) in rows {
            let (ref mut cx, _) = harness(cx);
            let closes = Closes::default();
            show(
                cx,
                recorded("a", &closes).close_button(false).min_h(px(200.)),
            );
            let start = bounds(cx, "a").center();
            match device {
                PointerDevice::Mouse => {
                    cx.simulate_mouse_down(start, MouseButton::Left, Modifiers::default())
                }
                PointerDevice::Touch | PointerDevice::Pen => touch(cx, TouchPhase::Started, start),
            }
            for step in 1..=steps {
                cx.advance_clock(Duration::from_millis(step_ms));
                let at = start + point(px(0.), px(distance * step as f32 / steps as f32));
                match device {
                    PointerDevice::Mouse => {
                        cx.simulate_mouse_move(at, Some(MouseButton::Left), Modifiers::default())
                    }
                    PointerDevice::Touch | PointerDevice::Pen => touch(cx, TouchPhase::Moved, at),
                }
                cx.update(|window, cx| window.draw(cx).clear(cx));
            }
            let end = start + point(px(0.), px(distance));
            match device {
                PointerDevice::Mouse => {
                    cx.simulate_mouse_up(end, MouseButton::Left, Modifiers::default())
                }
                PointerDevice::Touch | PointerDevice::Pen => touch(cx, TouchPhase::Ended, end),
            }
            frames(cx, 600);
            let case = format!("{device:?}: {name}");
            assert_eq!(toasts(cx).is_empty(), dismissed, "{case}");
            let expected: &[ToastCloseReason] = if dismissed {
                &[ToastCloseReason::Swipe]
            } else {
                &[]
            };
            assert_eq!(*closes.borrow(), expected, "{case}");
            if !dismissed {
                assert!(
                    (bounds(cx, "a").center().y - start.y).abs() < px(1.),
                    "{case}: back in place"
                );
            }
        }
    }
}

/// gpui-kit `per_notification_placement_stacks_by_anchor` (by the window's placement here): each corner, mirrored in
/// right to left, inside the safe area and above the on-screen keyboard. (name, placement, rtl, insets, edges)
#[gpui::test]
fn placement_follows_corner_direction_and_insets(cx: &mut TestAppContext) {
    let keyboard = WindowInsets {
        safe_area: Edges {
            top: px(40.),
            ..Edges::default()
        },
        ime: Edges {
            bottom: px(250.),
            ..Edges::default()
        },
        corner_radii: Default::default(),
    };
    // (name, placement, rtl, insets, (left edge or right edge, distance), (top or bottom, distance))
    let rows = [
        (
            "top end",
            Anchor::TopRight,
            false,
            WindowInsets::default(),
            (false, 8.),
            (true, 8.),
        ),
        (
            "top end, right to left",
            Anchor::TopRight,
            true,
            WindowInsets::default(),
            (true, 8.),
            (true, 8.),
        ),
        (
            "bottom start",
            Anchor::BottomLeft,
            false,
            WindowInsets::default(),
            (true, 8.),
            (false, 8.),
        ),
        (
            "top: below the status bar",
            Anchor::TopLeft,
            false,
            keyboard.clone(),
            (true, 8.),
            (true, 48.),
        ),
        (
            "bottom: above the keyboard",
            Anchor::BottomLeft,
            false,
            keyboard,
            (true, 8.),
            (false, 258.),
        ),
    ];
    for (name, placement, rtl, insets, (left, x), (top, y)) in rows {
        let (ref mut cx, _) = harness(cx);
        cx.update(|_, cx| {
            let direction = if rtl {
                LayoutDirection::Rtl
            } else {
                LayoutDirection::Ltr
            };
            direction.set_global(cx);
        });
        cx.simulate_insets_change(insets);
        cx.update(|window, cx| {
            Toasts::configure(window, cx, |c| c.placement(placement)).expect("a Root")
        });
        show(
            cx,
            Toast::new("Placed").id("a").timeout(ToastTimeout::Never),
        );
        let b = bounds(cx, "a");
        let found_x = if left { b.left() } else { px(800.) - b.right() };
        let found_y = if top { b.top() } else { px(600.) - b.bottom() };
        assert!((found_x - px(x)).abs() < px(1.), "{name}: x {found_x:?}");
        assert!((found_y - px(y)).abs() < px(1.), "{name}: y {found_y:?}");
        cx.update(|_, cx| LayoutDirection::Ltr.set_global(cx));
    }
}

/// Reduced motion: a toast is in place on its first frame, and its exit takes one frame.
#[gpui::test]
fn reduced_motion_shows_and_hides_at_once(cx: &mut TestAppContext) {
    let (ref mut cx, _) = harness(cx);
    cx.update(|_, cx| cx.set_reduce_motion(true));
    cx.update(|window, cx| {
        Toasts::show(
            window,
            cx,
            Toast::new("Now").id("a").timeout(ToastTimeout::Never),
        )
        .expect("a Root");
    });
    frames(cx, 48);
    let first = bounds(cx, "a");
    frames(cx, 480);
    assert_eq!(bounds(cx, "a"), first, "no slide in");
    cx.update(|window, cx| Toasts::dismiss(window, cx, &"a".into()).expect("a Root"));
    frames(cx, 48);
    assert!(toasts(cx).is_empty(), "gone in a frame");
}

/// As a platform draws: a frame only while one is asked for (GPUI's next-frame callbacks), 16 ms apart.
fn asked_frames(cx: &mut VisualTestContext) {
    for _ in 0..60 {
        cx.advance_clock(Duration::from_millis(16));
        cx.run_until_parked_with_frame();
        if cx.update(|window, cx| window.run_next_frame_callbacks(cx)) == 0 {
            return;
        }
        cx.update(|window, cx| window.draw(cx).clear(cx));
    }
}

/// A toast rests where every-frame drawing puts it when the window draws only the frames asked for, with motion
/// (its own frames) or without (reduced: no motion frames, so its first measure asks for the frame that places it).
/// Windows CI (animations off on the runner) left a clicked toast at its unmeasured spot until something else drew.
/// (name, reduce motion)
#[gpui::test]
fn a_toast_asks_for_the_frames_that_place_it(cx: &mut TestAppContext) {
    for (name, reduce) in [("with motion", false), ("reduced motion", true)] {
        let (ref mut cx, _) = harness(cx);
        cx.update(|_, cx| cx.set_reduce_motion(reduce));
        asked_frames(cx);
        cx.update(|window, cx| {
            Toasts::show(
                window,
                cx,
                Toast::new("Asked").id("a").timeout(ToastTimeout::Never),
            )
            .expect("a Root");
        });
        asked_frames(cx);
        let asked = bounds(cx, "a");
        frames(cx, 480);
        assert_eq!(asked, bounds(cx, "a"), "{name}");
    }
}

/// The styling contract: (a) root style on the toast, (b) a part style, (c) a part × state style only while
/// hovered, (d) an enter override still sliding when the theme's has ended.
#[gpui::test]
fn root_part_and_motion_overrides_take_effect(cx: &mut TestAppContext) {
    let (ref mut cx, _) = harness(cx);
    cx.update(|window, cx| {
        Toasts::configure(window, cx, |c| {
            c.part(ToastPart::Region, |s| s.w(px(300.))).part_state(
                ToastPart::Surface,
                State::Hovered,
                |s| s.min_h(px(160.)),
            )
        })
        .expect("a Root")
    });
    show(
        cx,
        Toast::new("Styled")
            .id("a")
            .timeout(ToastTimeout::Never)
            .min_h(px(100.)),
    );
    assert_eq!(bounds(cx, "a").size.height, px(100.), "root style");
    assert_eq!(bounds(cx, "a").size.width, px(300.), "region part");
    let at = bounds(cx, "a").center();
    cx.simulate_mouse_move(at, None, Modifiers::default());
    frames(cx, 480);
    assert_eq!(bounds(cx, "a").size.height, px(160.), "hovered state");

    let mut moving = Vec::new();
    for long in [false, true] {
        let (ref mut cx, _) = harness(cx);
        cx.update(|window, cx| {
            let toast = Toast::new("Sliding").id("b").motion(move |m| match long {
                true => m.enter(parallax_motion::Timing::new(
                    Duration::from_secs(10),
                    parallax_motion::Curves::LINEAR,
                )),
                false => m,
            });
            Toasts::show(window, cx, toast).expect("a Root");
        });
        frames(cx, 400);
        let at_400 = bounds(cx, "b").top();
        frames(cx, 400);
        moving.push(bounds(cx, "b").top() != at_400);
    }
    assert_eq!(moving, [false, true], "enter override");
}

/// App content that counts the presses it gets, over the whole window.
struct Underneath {
    presses: Rc<RefCell<usize>>,
}

impl Render for Underneath {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let presses = self.presses.clone();
        div()
            .id("underneath")
            .size_full()
            .on_mouse_down(MouseButton::Left, move |_, _, _| *presses.borrow_mut() += 1)
    }
}

/// A toast's hitbox blocks the mouse from what it is drawn over, as the other widget overlays' do: since upstream
/// 48293a7 only such a hitbox keeps a click from a native view under it (a web view, an iframe), and GPUI content
/// under it took the press too. A press beside the toast still reaches the app. (name, where, presses the app gets)
#[gpui::test]
fn a_press_on_a_toast_stays_on_the_toast(cx: &mut TestAppContext) {
    type At = fn(&mut VisualTestContext) -> Point<Pixels>;
    let rows: [(&str, At, usize); 3] = [
        ("its body", |cx| bounds(cx, "a").center(), 0),
        ("its close button", close_centre, 0),
        (
            "beside it",
            |cx| bounds(cx, "a").origin - point(px(8.), px(8.)),
            1,
        ),
    ];
    cx.update(init_with_theme);
    for (name, at, want) in rows {
        let presses = Rc::new(RefCell::new(0));
        let (_, ref mut cx) = cx.add_window_view({
            let presses = presses.clone();
            move |window, cx| {
                let content = cx.new(|_| Underneath { presses });
                Root::new(content, window, cx)
            }
        });
        cx.simulate_resize(size(px(800.), px(600.)));
        cx.update(|window, cx| {
            window.activate_window();
            window.draw(cx).clear(cx);
        });
        show(cx, Toast::new("Saved").id("a"));
        let at = at(cx);
        cx.simulate_click(at, Modifiers::default());
        frames(cx, 32);
        assert_eq!(*presses.borrow(), want, "{name}");
    }
}

/// The theme sheet (docs/widgets-styling.md): a row in `theme.styles.toast` takes effect, and the app's own row (for
/// every toast, then the toast's own) beats it. (name, the app's rows, the toast's (width, height))
#[gpui::test]
fn a_theme_sheet_row_takes_effect_and_an_app_row_beats_it(cx: &mut TestAppContext) {
    let rows = [
        ("the sheet's rows", false, (px(280.), px(110.))),
        ("the app's rows beat them", true, (px(320.), px(130.))),
    ];
    for (name, own, (width, height)) in rows {
        let (ref mut cx, _) = harness(cx);
        redraw_with_sheet(cx, |s| crate::ThemeStyles {
            toast: s
                .toast
                .part(ToastPart::Region, |s| s.w(px(280.)))
                .part(ToastPart::Surface, |s| s.min_h(px(110.))),
            ..s
        });
        if own {
            cx.update(|window, cx| {
                Toasts::configure(window, cx, |c| c.part(ToastPart::Region, |s| s.w(px(320.))))
                    .expect("a Root")
            });
        }
        let toast = Toast::new("Sheeted").id("a").timeout(ToastTimeout::Never);
        show(
            cx,
            match own {
                true => toast.part(ToastPart::Surface, |s| s.min_h(px(130.))),
                false => toast,
            },
        );
        assert_eq!(bounds(cx, "a").size, gpui::size(width, height), "{name}");
    }
}
