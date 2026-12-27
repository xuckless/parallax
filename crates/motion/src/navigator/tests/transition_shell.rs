// The navigator's transitions through GPUI's test platform: input to moving and covered routes (Flutter's
// `IgnorePointer` and modal barrier, routes.dart @ 3.50.1), which back starts it claims, no frames once a transition
// ends, reduce motion, and the edge drag right to left.

use std::cell::Cell;

use gpui::{InteractiveElement, Modifiers, Styled, div};

use super::*;

/// A full-size page that counts left clicks.
fn counting(name: &str, clicks: Rc<Cell<u32>>) -> Route {
    Route::new(move |_, _, _| {
        let clicks = clicks.clone();
        div()
            .size_full()
            .on_mouse_down(MouseButton::Left, move |_, _, _| {
                clicks.set(clicks.get() + 1)
            })
            .into_any_element()
    })
    .name(name.to_string())
}

fn open_with(
    cx: &mut TestAppContext,
    initial: Route,
) -> (gpui::Entity<Navigator>, VisualTestContext) {
    let (shell, cx) = cx.add_window_view(|_, cx| Shell {
        navigator: cx.new(|cx| Navigator::new([initial], cx)),
    });
    let navigator = shell.read_with(&cx, |shell, _| shell.navigator.clone());
    (navigator, cx)
}

/// Advances one 16 ms frame.
fn frame(cx: &mut VisualTestContext) {
    cx.advance_clock(Duration::from_millis(16));
    cx.run_until_parked_with_frame();
    cx.update(|window, cx| window.run_next_frame_callbacks(cx));
    cx.run_until_parked_with_frame();
}

fn click(cx: &mut VisualTestContext) {
    cx.simulate_click(point(px(50.), px(50.)), Modifiers::default());
    cx.run_until_parked_with_frame();
}

#[gpui::test]
fn covered_and_moving_routes_take_no_clicks(cx: &mut TestAppContext) {
    let home = Rc::new(Cell::new(0));
    let top = Rc::new(Cell::new(0));
    let (navigator, ref mut cx) = open_with(cx, counting("/", home.clone()));
    // A non-opaque route at rest: its modal barrier keeps clicks from the route below.
    cx.update(|window, cx| {
        navigator.update(cx, |n, cx| {
            drop(n.push::<()>(counting("/dialog", top.clone()).opaque(false), window, cx))
        })
    });
    // While it pushes, it paints away from its hitboxes (a paint transform), so it takes no click either.
    frame(cx);
    click(cx);
    assert_eq!(
        (home.get(), top.get()),
        (0, 0),
        "a pushing route ignores input"
    );
    settle(cx);
    click(cx);
    assert_eq!(
        (home.get(), top.get()),
        (0, 1),
        "barrier under a resting route"
    );
    // While it pops, neither it nor (GPUI passes no input through it) the route below takes a click.
    cx.update(|window, cx| navigator.update(cx, |n, cx| n.pop(window, cx)))
        .expect("pop");
    frame(cx);
    click(cx);
    assert_eq!(
        (home.get(), top.get()),
        (0, 1),
        "a popping route ignores input"
    );
    settle(cx);
    click(cx);
    assert_eq!(
        (home.get(), top.get()),
        (1, 1),
        "the route below takes input again"
    );
}

#[gpui::test]
fn a_cupertino_swipe_on_a_vetoing_route_is_the_platforms(cx: &mut TestAppContext) {
    let (navigator, ref mut cx) = open(cx);
    let invoked = Rc::new(RefCell::new(Vec::new()));
    cx.update(|window, cx| {
        let invoked = invoked.clone();
        navigator.update(cx, |n, cx| {
            drop(
                n.push::<()>(
                    route("/A")
                        .can_pop(false)
                        .on_pop_invoked(move |pop, _, _| invoked.borrow_mut().push(pop.did_pop)),
                    window,
                    cx,
                ),
            )
        })
    });
    settle(cx);
    // iOS's edge swipe: not claimed, so UIKit cancels it and no pop is attempted.
    assert!(!back(
        cx,
        BackGesturePhase::Started,
        BackGestureSource::EdgeSwipe
    ));
    assert!(invoked.borrow().is_empty());
    // A back press is claimed and vetoed (`onPopInvokedWithResult(false)`).
    assert!(back(cx, BackGesturePhase::Started, BackGestureSource::Key));
    back(cx, BackGesturePhase::Committed, BackGestureSource::Key);
    settle(cx);
    assert_eq!(*invoked.borrow(), [false]);
    assert_eq!(navigator.read_with(cx, |n, _| n.routes().len()), 2);
}

#[gpui::test]
fn every_transition_ends_with_no_frames(cx: &mut TestAppContext) {
    let (navigator, ref mut cx) = open(cx);
    for transition in PageTransition::ALL {
        cx.update(|window, cx| {
            navigator.update(cx, |n, cx| {
                drop(n.push::<()>(route("/A").page_transition(transition), window, cx))
            })
        });
        settle(cx);
        let frames = cx.update(|window, cx| window.run_next_frame_callbacks(cx));
        assert_eq!(frames, 0, "{transition:?} pushed");
        cx.update(|window, cx| navigator.update(cx, |n, cx| n.pop(window, cx)))
            .expect("pop");
        settle(cx);
        let frames = cx.update(|window, cx| window.run_next_frame_callbacks(cx));
        assert_eq!(frames, 0, "{transition:?} popped");
    }
}

#[gpui::test]
fn reduce_motion_ends_every_push_within_two_frames(cx: &mut TestAppContext) {
    // `AnimationBehavior.normal` under `disableAnimations`: 5% of the duration, "to limit most animations to a single
    // frame" (animation_controller.dart); Cupertino's 500 ms becomes 25 ms.
    let (navigator, ref mut cx) = open(cx);
    cx.update(|_, cx| cx.set_reduce_motion(true));
    for transition in PageTransition::ALL {
        cx.update(|window, cx| {
            navigator.update(cx, |n, cx| {
                drop(n.push::<()>(route("/A").page_transition(transition), window, cx))
            })
        });
        frame(cx);
        frame(cx);
        frame(cx);
        assert!(
            !navigator.read_with(cx, |n, _| n.history.is_animating()),
            "{transition:?}"
        );
        cx.update(|window, cx| navigator.update(cx, |n, cx| n.pop(window, cx)))
            .expect("pop");
        settle(cx);
    }
}

#[gpui::test]
fn cupertino_edge_drag_right_to_left_starts_at_the_right_edge(cx: &mut TestAppContext) {
    use gpui::TouchPhase::{Ended, Moved, Started};
    let (navigator, ref mut cx) = open(cx);
    cx.update(|window, cx| {
        navigator.update(cx, |n, cx| {
            n.set_edge_swipe(super::super::EdgeSwipe::Cupertino, cx);
            n.set_text_direction(TextDirection::Rtl, cx);
            drop(n.push::<()>(route("/A"), window, cx));
        })
    });
    settle(cx);
    let width = navigator.read_with(cx, |n, _| {
        n.frames
            .borrow()
            .as_ref()
            .map_or(0., |hitbox| f32::from(hitbox.bounds.size.width))
    });
    // From the right edge strip, slowly leftwards past halfway: the route pops.
    touch(cx, Started, width - 5.);
    for step in 1..=10 {
        touch(cx, Moved, width - 5. - width * 0.07 * step as f32);
        cx.update(|window, cx| window.run_next_frame_callbacks(cx));
    }
    assert!(navigator.read_with(cx, |n, _| n.user_gesture_in_progress()));
    cx.advance_clock(Duration::from_millis(200));
    touch(cx, Ended, width - 5. - width * 0.7);
    settle(cx);
    assert_eq!(navigator.read_with(cx, |n, _| n.routes().len()), 1);
}
