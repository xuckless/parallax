// Ported from flutter/flutter @ 3.50.1 (ae9b586f34a8443573f82ef57c3bf914a908cbf7): test cases of
// packages/flutter/test/cupertino/route_test.dart, page_transitions_theme_test.dart and pop_scope_test.dart, as
// table rows named after the Flutter test, run on the navigator's history with its page transitions. Copyright 2014
// The Flutter Authors. BSD-3-Clause, see third_party/flutter/LICENSE.

use super::*;

/// A harness whose navigator defaults to Cupertino, with `initial` as its first route.
fn cupertino_harness(initial: Route) -> Harness {
    let mut history = History::new(PageTransitions {
        transition: PageTransition::Cupertino,
        ..PageTransitions::FALLBACK
    });
    history.add_initial([initial]);
    Harness {
        history,
        receivers: Vec::new(),
        events: Vec::new(),
        pop_invoked: Vec::new(),
        results: Vec::new(),
        now: Instant::now(),
    }
}

#[test]
fn cupertino_route_geometry() {
    // cupertino/route_test.dart: where pages paint while Cupertino routes push, pop and follow a back drag, on its
    // 800 px wide test surface.
    use Op::*;
    let drag = |px: f32| Back(BackInput::DragUpdate { delta: px / 800. });
    let rows: Vec<(&str, Vec<Op>)> = vec![
        (
            "Animated push/pop is not linear",
            vec![
                Push("2"),
                Tick(50),
                PageX("1", -69.),
                PageX("2", 609.),
                Tick(50),
                PageX("1", -136.),
                PageX("2", 362.),
                // Translation slows down as time goes on.
                Tick(50),
                PageX("1", -191.),
                PageX("2", 192.),
                Tick(351),
                Pop(None),
                Tick(50),
                PageX("1", -197.),
                PageX("2", 190.),
                Tick(50),
                PageX("1", -129.),
                PageX("2", 437.),
                Tick(50),
                PageX("1", -74.),
                PageX("2", 607.),
            ],
        ),
        (
            "CupertinoPageRoute has parallax when non fullscreenDialog route is pushed on top",
            vec![
                Push("2"),
                Tick(40),
                PageX("1", -55.),
                Tick(40),
                PageX("1", -111.),
                Tick(40),
                PageX("1", -161.),
                Tick(40),
                PageX("1", -200.),
                Tick(40),
                PageX("1", -226.),
                Tick(40),
                PageX("1", -242.),
                Tick(40),
                PageX("1", -251.),
                Tick(40),
                PageX("1", -257.),
                Tick(40),
                PageX("1", -261.),
                Tick(40),
                PageX("1", -263.),
                Tick(50),
                PageX("1", -265.),
                Tick(50),
                PageX("1", -266.),
                Tick(1),
                Pop(None),
                Tick(50),
                PageX("1", -197.),
                Tick(50),
                PageX("1", -129.),
                Tick(40),
                PageX("1", -83.),
                Tick(360),
                PageX("1", 0.),
            ],
        ),
        (
            "Dragged pop gesture is linear",
            vec![
                Push("2"),
                Tick(1000),
                PageX("2", 0.),
                Back(BackInput::DragStart),
                drag(100.),
                PageX("1", -233.),
                PageX("2", 100.),
                UserGesture(true),
                // Moving by the same distance each time produces linear movements on both routes.
                drag(100.),
                PageX("1", -200.),
                PageX("2", 200.),
                drag(100.),
                PageX("1", -166.),
                PageX("2", 300.),
            ],
        ),
        (
            "Pop gesture snapping is not linear",
            vec![
                Push("2"),
                Tick(1000),
                Back(BackInput::DragStart),
                drag(500.),
                Back(BackInput::DragEnd { velocity: 0. }),
                PageX("1", -100.),
                PageX("2", 500.),
                UserGesture(true),
                Tick(50),
                PageX("1", -61.),
                PageX("2", 614.),
                // Rate of change is slowing down.
                Tick(50),
                PageX("1", -26.),
                PageX("2", 721.),
                Tick(1000),
                UserGesture(false),
            ],
        ),
    ];
    for (row, ops) in rows {
        let mut harness = cupertino_harness(route("1"));
        for op in ops {
            harness.apply(row, op);
        }
    }
}

#[test]
fn routes_take_their_transitions_durations() {
    // page_transitions_theme_test.dart 'CupertinoPageTransitionsBuilder default duration is 500ms' and 'Animation
    // duration changes accordingly when page transition builder changes'; a route's own duration wins; an app
    // transition runs `PageRouteBuilder`'s 300 ms. (row, pushed route, its push in ms)
    let rows: Vec<(&str, Route, u64)> = vec![
        ("navigator default (Cupertino)", route("A"), 500),
        (
            "route's own transition (fade forwards)",
            route("A").page_transition(PageTransition::FadeForwards),
            450,
        ),
        (
            "route's own duration",
            route("A").transition_duration(Duration::from_millis(100), None),
            100,
        ),
        (
            "app transition",
            route("A").transitions(|_, page, _, _| page),
            300,
        ),
    ];
    for (row, pushed, ms) in rows {
        let mut harness = cupertino_harness(route("/"));
        harness.push("A", pushed);
        harness.apply(row, Op::Tick(ms - 10));
        assert!(harness.history.is_animating(), "{row}: still running");
        harness.apply(row, Op::Tick(20));
        harness.apply(row, Op::Values("A", 1., 0.));
        assert!(!harness.history.is_animating(), "{row}: done");
    }
}

#[test]
fn back_starts_the_navigator_takes() {
    // Which back starts the navigator claims; unclaimed, the platform handles them. pop_scope_test.dart: a vetoing
    // route hears a key press (`onPopInvokedWithResult(false)`). Cupertino's swipe stays off on a route that cannot be
    // swiped back (`popGestureEnabled`), so UIKit keeps it; a predictive swipe is taken as a press.
    // (row, the pushed route's style, or none pushed; its can_pop; source; taken)
    use BackGestureSource::{EdgeSwipe, Key};
    use BackGestureStyle::{Follow, Predictive};
    let rows = [
        ("key on the first route bubbles", None, true, Key, false),
        ("key on a poppable route", Some(Follow), true, Key, true),
        ("key on a vetoing route", Some(Follow), false, Key, true),
        ("swipe on the first route", None, true, EdgeSwipe, false),
        (
            "cupertino swipe on a poppable route",
            Some(Follow),
            true,
            EdgeSwipe,
            true,
        ),
        (
            "cupertino swipe on a vetoing route",
            Some(Follow),
            false,
            EdgeSwipe,
            false,
        ),
        (
            "predictive swipe on a vetoing route",
            Some(Predictive),
            false,
            EdgeSwipe,
            true,
        ),
    ];
    for (row, style, can_pop, source, taken) in rows {
        let mut harness = Harness::new(&["/"]);
        if let Some(style) = style {
            harness.push("A", route("A").back_gesture(style).can_pop(can_pop));
            harness.apply(row, Op::Tick(1000));
        }
        assert_eq!(harness.history.takes_back(true, source), taken, "{row}");
    }
}
