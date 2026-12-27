// Semantics and focus of the routes through GPUI's test platform: Flutter's `ModalBarrier` `BlockSemantics` and
// `Offstage` (routes.dart, modal_barrier.dart @ 3.50.1) keep only the top route in the accessibility tree, and each
// route's `FocusScope` takes focus when the route comes on top and gives it back when it does again.

use std::collections::{HashMap, HashSet};

use gpui::{
    Entity, FocusHandle, InteractiveElement, ParentElement, Render, StatefulInteractiveElement,
    Styled, Window,
    accesskit::{NodeId, Role},
    div,
};

use super::*;

/// A route whose page is one focusable button, its accessibility id and label the route's name.
fn page(name: &'static str, button: &FocusHandle) -> Route {
    let button = button.clone();
    Route::new(move |_, _, _| {
        div()
            .size_full()
            .child(
                div()
                    .id(name)
                    .accessibility_id(name)
                    .role(Role::Button)
                    .aria_label(name)
                    .track_focus(&button)
                    .size_10(),
            )
            .into_any_element()
    })
    .name(name)
}

/// A navigator beside a focusable strip outside it.
struct FocusShell {
    navigator: Entity<Navigator>,
    outside: FocusHandle,
}

impl Render for FocusShell {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div()
            .size_full()
            .flex()
            .child(div().w(px(20.)).h_full().track_focus(&self.outside))
            .child(div().flex_1().h_full().child(self.navigator.clone()))
    }
}

/// The pages' buttons, by route name.
const PAGES: [&str; 4] = ["/", "/A", "/B", "/C"];

fn open_pages(
    cx: &mut TestAppContext,
) -> (
    Entity<Navigator>,
    HashMap<&'static str, FocusHandle>,
    FocusHandle,
    VisualTestContext,
) {
    let buttons: HashMap<&'static str, FocusHandle> = cx.update(|cx| {
        PAGES
            .into_iter()
            .map(|name| (name, cx.focus_handle().tab_stop(true)))
            .collect()
    });
    let root = page("/", &buttons["/"]);
    let (shell, mut cx) = cx.add_window_view(|_, cx| FocusShell {
        navigator: cx.new(|cx| Navigator::new([root], cx)),
        outside: cx.focus_handle(),
    });
    let (navigator, outside) = shell.read_with(&cx, |shell, _| {
        (shell.navigator.clone(), shell.outside.clone())
    });
    cx.simulate_a11y_activation();
    settle(&mut cx);
    (navigator, buttons, outside, cx)
}

/// One frame 16 ms on: a transition is under way.
fn one_frame(cx: &mut VisualTestContext) {
    cx.advance_clock(Duration::from_millis(16));
    cx.run_until_parked_with_frame();
    cx.update(|window, cx| window.run_next_frame_callbacks(cx));
    cx.run_until_parked_with_frame();
}

/// The pages a screen reader reaches: the last tree's labelled nodes outside every `hidden` subtree (what
/// `accesskit_consumer`'s filter and the web's semantics DOM keep).
fn reachable(cx: &mut VisualTestContext) -> Vec<String> {
    let update = cx.a11y_tree_updates().pop().expect("a tree update");
    let nodes: HashMap<NodeId, _> = update.nodes.into_iter().collect();
    let mut hidden: Vec<NodeId> = nodes
        .iter()
        .filter(|(_, node)| node.is_hidden())
        .map(|(id, _)| *id)
        .collect();
    let mut dropped = HashSet::new();
    while let Some(id) = hidden.pop() {
        if dropped.insert(id) {
            hidden.extend(nodes[&id].children().iter().copied());
        }
    }
    let mut shown: Vec<String> = nodes
        .iter()
        .filter(|(id, _)| !dropped.contains(id))
        .filter_map(|(_, node)| node.author_id().map(str::to_string))
        .collect();
    shown.sort();
    shown
}

type Op =
    fn(&mut Navigator, &HashMap<&'static str, FocusHandle>, &mut Window, &mut Context<Navigator>);

fn top(navigator: &Navigator) -> super::super::RouteId {
    navigator.routes().last().expect("a route").id
}

/// Push, pop and replace, each seen mid-transition and settled: only the top route is in the tree, the popping
/// route keeping it until it is gone (its barrier stays in the overlay through the pop).
#[gpui::test]
fn covered_routes_leave_the_accessibility_tree(cx: &mut TestAppContext) {
    let (navigator, buttons, _, ref mut cx) = open_pages(cx);
    let rows: [(&str, Op, bool, &[&str]); 7] = [
        ("first route", |_, _, _, _| {}, true, &["/"]),
        (
            "push: the new route as it comes in",
            |n, b, window, cx| drop(n.push::<()>(page("/A", &b["/A"]), window, cx)),
            false,
            &["/A"],
        ),
        (
            "push finished: the covered route stays out",
            |_, _, _, _| {},
            true,
            &["/A"],
        ),
        (
            "pop: the popping route until it is gone",
            |n, _, window, cx| n.pop(window, cx).expect("pop"),
            false,
            &["/A"],
        ),
        ("pop finished", |_, _, _, _| {}, true, &["/"]),
        (
            "pushed again",
            |n, b, window, cx| drop(n.push::<()>(page("/A", &b["/A"]), window, cx)),
            true,
            &["/A"],
        ),
        (
            "replace the top route",
            |n, b, window, cx| {
                let old = top(n);
                drop(
                    n.replace::<()>(old, page("/B", &b["/B"]), window, cx)
                        .expect("replace"),
                )
            },
            true,
            &["/B"],
        ),
    ];
    for (name, op, settled, expected) in rows {
        cx.update(|window, cx| navigator.update(cx, |n, cx| op(n, &buttons, window, cx)));
        match settled {
            true => settle(cx),
            false => one_frame(cx),
        }
        assert_eq!(reachable(cx), expected, "{name}");
    }
}

/// What has focus after a step.
#[derive(Clone, Copy, Debug)]
enum Focus {
    /// A page's button.
    Button(&'static str),
    /// The top route's own scope: its page, when it has no focusable.
    TopScope,
    /// The strip outside the navigator.
    Outside,
}

type Step = fn(&Entity<Navigator>, &HashMap<&'static str, FocusHandle>, &mut VisualTestContext);

fn act(
    navigator: &Entity<Navigator>,
    cx: &mut VisualTestContext,
    op: impl FnOnce(&mut Navigator, &mut Window, &mut Context<Navigator>),
) {
    cx.update(|window, cx| navigator.update(cx, |n, cx| op(n, window, cx)));
}

fn swipe(cx: &mut VisualTestContext, phase: BackGesturePhase) -> bool {
    cx.update(|window, cx| {
        window
            .dispatch_event(
                gpui::InputEvent::to_platform_input(BackGestureEvent::new(
                    phase,
                    point(px(30.), px(100.)),
                    0.3,
                    BackGestureSource::EdgeSwipe,
                )),
                cx,
            )
            .default_prevented
    })
}

/// Push moves focus to the new route (its first focusable right after the page is drawn, or the page when it has
/// none), pop gives the covered route its focused element back, a cancelled back swipe leaves focus where it was,
/// and a navigator never takes focus from outside it. One row per step, in order: focus right after the step (the test
/// platform draws at once), and once the routes settle.
#[gpui::test]
fn focus_follows_the_top_route(cx: &mut TestAppContext) {
    let (navigator, buttons, outside, ref mut cx) = open_pages(cx);
    cx.update(|window, cx| window.focus(&buttons["/"], cx));
    let rows: [(&str, Step, Focus, Focus); 9] = [
        (
            "push: the new page's first focusable, once the page is drawn",
            |nav, b, cx| {
                act(nav, cx, |n, window, cx| {
                    drop(n.push::<()>(page("/A", &b["/A"]), window, cx))
                })
            },
            Focus::Button("/A"),
            Focus::Button("/A"),
        ),
        (
            "pop: the covered route's button again",
            |nav, _, cx| act(nav, cx, |n, window, cx| n.pop(window, cx).expect("pop")),
            Focus::Button("/"),
            Focus::Button("/"),
        ),
        (
            "push a page without a focusable: the page keeps focus",
            |nav, _, cx| {
                act(nav, cx, |n, window, cx| {
                    drop(n.push::<()>(route("/E"), window, cx))
                })
            },
            Focus::TopScope,
            Focus::TopScope,
        ),
        (
            "replace it",
            |nav, b, cx| {
                act(nav, cx, |n, window, cx| {
                    let old = top(n);
                    drop(
                        n.replace::<()>(old, page("/B", &b["/B"]), window, cx)
                            .expect("replace"),
                    )
                })
            },
            Focus::Button("/B"),
            Focus::Button("/B"),
        ),
        (
            "a back swipe that is cancelled leaves focus where it was",
            |_, _, cx| {
                assert!(
                    swipe(cx, BackGesturePhase::Started),
                    "the navigator takes the swipe"
                );
                swipe(cx, BackGesturePhase::Progressed);
                swipe(cx, BackGesturePhase::Cancelled);
            },
            Focus::Button("/B"),
            Focus::Button("/B"),
        ),
        (
            "a back swipe that commits pops back to the first button",
            |_, _, cx| {
                swipe(cx, BackGesturePhase::Started);
                swipe(cx, BackGesturePhase::Committed);
            },
            Focus::Button("/"),
            Focus::Button("/"),
        ),
        (
            "a covered route's element comes back after a push and pop above it",
            |nav, b, cx| {
                act(nav, cx, |n, window, cx| {
                    drop(n.push::<()>(page("/A", &b["/A"]), window, cx))
                });
                settle(cx);
                act(nav, cx, |n, window, cx| {
                    drop(n.push::<()>(page("/C", &b["/C"]), window, cx))
                });
                settle(cx);
                act(nav, cx, |n, window, cx| n.pop(window, cx).expect("pop"));
            },
            Focus::Button("/A"),
            Focus::Button("/A"),
        ),
        (
            "focus outside the navigator",
            |_, _, _| {},
            Focus::Outside,
            Focus::Outside,
        ),
        (
            "a push does not take it",
            |nav, b, cx| {
                act(nav, cx, |n, window, cx| {
                    drop(n.push::<()>(page("/C", &b["/C"]), window, cx))
                })
            },
            Focus::Outside,
            Focus::Outside,
        ),
    ];
    for (name, step, at_once, settled) in rows {
        if let Focus::Outside = at_once {
            cx.update(|window, cx| window.focus(&outside, cx));
        }
        step(&navigator, &buttons, cx);
        cx.run_frame();
        for (when, expected) in [("at once", at_once), ("settled", settled)] {
            if when == "settled" {
                settle(cx);
            }
            let wanted = match expected {
                Focus::Button(page) => buttons[page].clone(),
                Focus::TopScope => navigator
                    .read_with(cx, |n, _| n.scope(top(n)).cloned())
                    .expect("the top route's scope"),
                Focus::Outside => outside.clone(),
            };
            let focused = cx.update(|window, cx| window.focused(cx));
            assert_eq!(focused, Some(wanted), "{name} ({when})");
        }
    }
}
