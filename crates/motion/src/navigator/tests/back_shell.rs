// Back input through GPUI's test platform and the edge drag's table: which navigator takes a back press when several
// draw (Flutter's `NavigationNotification`s, combined by patch 0100), a key press beside a sidebar, the `Back` action
// on the first route, and Cupertino's edge drag (`_CupertinoBackGestureDetectorState`, cupertino/route.dart @ 3.50.1).

use std::cell::Cell;

use gpui::{
    Entity, InteractiveElement, KeyBinding, ParentElement, Pixels, Render, Styled, Window, div,
    prelude::FluentBuilder,
};

use super::*;
use crate::navigator::element::{DragAction, DragStep, EdgeDrag};

/// One row per (state, step): the edge drag's next state and action, the rejected steps included.
#[test]
fn edge_drag_transitions() {
    use DragAction as A;
    use DragStep as S;
    use EdgeDrag as D;
    let x = |x: f32| px(x);
    let dragging = |last_x: f32| D::Dragging { last_x: x(last_x) };
    let rows: &[(&str, D, S, D, A)] = &[
        (
            "a touch in the strip competes",
            D::Idle,
            S::Down { in_strip: true },
            D::Competing,
            A::Compete,
        ),
        (
            "a touch outside the strip (or off the navigator) is not a back gesture",
            D::Idle,
            S::Down { in_strip: false },
            D::Idle,
            A::None,
        ),
        (
            "won horizontally: the drag starts",
            D::Competing,
            S::PastSlop {
                horizontal: true,
                x: x(30.),
            },
            dragging(30.),
            A::Start,
        ),
        (
            "won as a pan: not Cupertino's drag",
            D::Competing,
            S::PastSlop {
                horizontal: false,
                x: x(30.),
            },
            D::Idle,
            A::None,
        ),
        (
            "a move updates by its delta",
            dragging(30.),
            S::Moved { x: x(50.) },
            dragging(50.),
            A::Update { delta_x: x(20.) },
        ),
        ("the end releases", dragging(50.), S::Ended, D::Idle, A::End),
        (
            "a cancel releases at rest",
            dragging(50.),
            S::Cancelled,
            D::Idle,
            A::Cancel,
        ),
        (
            "a drag that lost ends with nothing",
            D::Competing,
            S::Ended,
            D::Idle,
            A::None,
        ),
        (
            "a cancelled competition ends with nothing",
            D::Competing,
            S::Cancelled,
            D::Idle,
            A::None,
        ),
        (
            "moves before the slop are not the drag's",
            D::Competing,
            S::Moved { x: x(10.) },
            D::Competing,
            A::None,
        ),
        (
            "a new touch in the strip while competing competes again",
            D::Competing,
            S::Down { in_strip: true },
            D::Competing,
            A::Compete,
        ),
        (
            "a stale drag meets a touch in the strip: cancel, then compete",
            dragging(50.),
            S::Down { in_strip: true },
            D::Competing,
            A::Restart,
        ),
        (
            "a stale drag meets a touch elsewhere: cancel",
            dragging(50.),
            S::Down { in_strip: false },
            D::Idle,
            A::Cancel,
        ),
        (
            "idle ignores a slop",
            D::Idle,
            S::PastSlop {
                horizontal: true,
                x: x(30.),
            },
            D::Idle,
            A::None,
        ),
        (
            "idle ignores a move",
            D::Idle,
            S::Moved { x: x(30.) },
            D::Idle,
            A::None,
        ),
        ("idle ignores an end", D::Idle, S::Ended, D::Idle, A::None),
        (
            "a second slop while dragging is ignored",
            dragging(50.),
            S::PastSlop {
                horizontal: true,
                x: x(60.),
            },
            dragging(50.),
            A::None,
        ),
    ];
    for (name, state, step, next, action) in rows {
        assert_eq!(state.next(*step), (*next, *action), "{name}");
    }
}

/// Navigators drawn side by side or nested, some hidden: `hidden` ones are inside an invisible element (an offstage
/// page), so they are not painted.
struct Stacks {
    navigators: Vec<(Entity<Navigator>, bool)>,
    /// A sidebar over the window's left edge, mid-height (where key back presses are delivered).
    sidebar: bool,
}

impl Render for Stacks {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div()
            .size_full()
            .relative()
            .children(self.navigators.iter().map(|(navigator, hidden)| {
                div()
                    .absolute()
                    .inset_0()
                    .when(*hidden, |this| this.invisible())
                    .child(navigator.clone())
            }))
            .when(self.sidebar, |this| {
                this.child(
                    div()
                        .absolute()
                        .left_0()
                        .top_0()
                        .w(px(100.))
                        .h_full()
                        .occlude(),
                )
            })
    }
}

fn open_stacks<'a>(
    cx: &'a mut TestAppContext,
    hidden: &[bool],
    sidebar: bool,
) -> (Vec<Entity<Navigator>>, &'a mut VisualTestContext) {
    let (stacks, cx) = cx.add_window_view(|_, cx| Stacks {
        navigators: hidden
            .iter()
            .map(|hidden| (cx.new(|cx| Navigator::new([route("/")], cx)), *hidden))
            .collect(),
        sidebar,
    });
    let navigators = stacks.read_with(cx, |stacks, _| {
        stacks.navigators.iter().map(|(n, _)| n.clone()).collect()
    });
    (navigators, cx)
}

fn push(cx: &mut VisualTestContext, navigator: &Entity<Navigator>) {
    cx.update(|window, cx| {
        navigator.update(cx, |n, cx| drop(n.push::<()>(route("/A"), window, cx)))
    });
    settle(cx);
}

/// The window tells the platform the OR of the drawn navigators' answers, once per draw: one that can pop is enough,
/// and a hidden one does not count (S3).
#[gpui::test]
fn the_platform_hears_the_drawn_navigators_combined(cx: &mut TestAppContext) {
    let (navigators, cx) = open_stacks(cx, &[false, false, true], false);
    let handles =
        |cx: &mut VisualTestContext| cx.update(|window, _| window.framework_handles_back());
    settle(cx);
    assert!(!handles(cx), "no navigator can pop");
    push(cx, &navigators[2]);
    assert!(!handles(cx), "only a hidden navigator can pop");
    push(cx, &navigators[0]);
    assert!(handles(cx), "the first can pop, the second cannot");
    cx.update(|window, cx| navigators[0].update(cx, |n, cx| n.pop(window, cx)))
        .expect("pop");
    settle(cx);
    assert!(!handles(cx), "none drawn can pop again");
}

/// A back key press has no position: a navigator takes it even when a sidebar covers the window's left edge, where
/// the platform delivers it (S4).
#[gpui::test]
fn a_key_press_beside_a_sidebar_reaches_the_navigator(cx: &mut TestAppContext) {
    let (navigators, cx) = open_stacks(cx, &[false], true);
    push(cx, &navigators[0]);
    let at = cx.update(|window, _| BackGestureEvent::key_press_position(window.viewport_size()));
    assert!(at.x < px(100.), "the press lands on the sidebar");
    let press = |cx: &mut VisualTestContext, phase| {
        cx.update(|window, cx| {
            window
                .dispatch_event(
                    gpui::InputEvent::to_platform_input(BackGestureEvent {
                        phase,
                        start_position: at,
                        progress: 0.,
                        source: BackGestureSource::Key,
                    }),
                    cx,
                )
                .default_prevented
        })
    };
    assert!(
        press(cx, BackGesturePhase::Started),
        "the navigator claims it"
    );
    press(cx, BackGesturePhase::Committed);
    settle(cx);
    assert_eq!(navigators[0].read_with(cx, |n, _| n.routes().len()), 1);
}

/// A view around the navigator that hears `Back` when the navigator passes it on.
struct Around {
    navigator: Entity<Navigator>,
    heard: Rc<Cell<u32>>,
}

impl Render for Around {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let heard = self.heard.clone();
        div()
            .size_full()
            .on_action(move |_: &super::super::Back, _, _| heard.set(heard.get() + 1))
            .child(self.navigator.clone())
    }
}

/// `Back` pops while the navigator can; on the first route it goes on to the elements around it (S2). Escape is not
/// bound by default: an app binds it itself.
#[gpui::test]
fn the_back_action_on_the_first_route_propagates(cx: &mut TestAppContext) {
    assert!(!super::super::BACK_KEYS.contains(&"escape"));
    let heard = Rc::new(Cell::new(0));
    let (around, cx) = cx.add_window_view(|_, cx| Around {
        navigator: cx.new(|cx| Navigator::new([route("/")], cx)),
        heard: heard.clone(),
    });
    let navigator = around.read_with(cx, |around, _| around.navigator.clone());
    cx.update(|_, cx| {
        cx.bind_keys([KeyBinding::new(
            "escape",
            super::super::Back,
            Some("Navigator"),
        )])
    });
    push(cx, &navigator);
    cx.update(|window, cx| navigator.update(cx, |n, cx| window.focus(&n.focus, cx)));
    let rows: [(&str, usize, u32); 2] = [
        ("pops the pushed route", 1, 0),
        ("on the first route: passed on", 1, 1),
    ];
    for (name, routes, passed_on) in rows {
        cx.simulate_keystrokes("escape");
        settle(cx);
        assert_eq!(
            (
                navigator.read_with(cx, |n, _| n.routes().len()),
                heard.get()
            ),
            (routes, passed_on),
            "{name}"
        );
    }
}

/// The window's width, for drags.
fn width(cx: &mut VisualTestContext) -> Pixels {
    cx.update(|window, _| window.viewport_size().width)
}

/// An edge drag that starts on an element over the navigator's strip (a sidebar) is not the navigator's back gesture
/// (S5): the start is hit-tested against the navigator.
#[gpui::test]
fn an_edge_drag_left_of_the_navigator_is_not_a_back_gesture(cx: &mut TestAppContext) {
    use gpui::TouchPhase::{Ended, Moved, Started};
    let (navigators, cx) = open_stacks(cx, &[false], true);
    cx.update(|_, cx| {
        navigators[0].update(cx, |n, cx| {
            n.set_edge_swipe(super::super::EdgeSwipe::Cupertino, cx)
        })
    });
    push(cx, &navigators[0]);
    let width = f32::from(width(cx));
    touch(cx, Started, 5.);
    for step in 1..=10 {
        touch(cx, Moved, 5. + width * 0.07 * step as f32);
        cx.update(|window, cx| window.simulate_next_frame(cx));
    }
    touch(cx, Ended, 5. + width * 0.7);
    settle(cx);
    assert_eq!(navigators[0].read_with(cx, |n, _| n.routes().len()), 2);
}
