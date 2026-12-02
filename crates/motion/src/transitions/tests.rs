// Ported from flutter/flutter @ 3.50.1 (ae9b586f34a8443573f82ef57c3bf914a908cbf7): test cases of
// packages/flutter/test/material/page_transitions_theme_test.dart and
// packages/flutter/test/material/predictive_back_page_transitions_builder_test.dart, as table rows named after the
// Flutter test. The route-driven rows of packages/flutter/test/cupertino/route_test.dart run on the navigator's
// history (navigator/tests.rs). Copyright 2014 The Flutter Authors. BSD-3-Clause, see third_party/flutter/LICENSE.

use std::time::Duration;

use gpui::{Bounds, WeakEntity, point, px, size};

use super::{PageFrame, PageTransition, SPECS, TextDirection, frame};
use crate::{
    hero::HeroScope,
    motion::AnimationStatus::{self, Completed, Dismissed, Forward, Reverse},
    navigator::{
        BackGestureProgress, PopGesture, RouteAnimation, RouteContext, RouteId, SwipeEdge,
    },
};

/// An animation at `value` that has run in its status's direction.
fn at(value: f32, status: AnimationStatus) -> RouteAnimation {
    RouteAnimation {
        value,
        status,
        direction: status,
    }
}

/// A route with `animation` under a route with `secondary`, both of the same transition, no gesture, left to right.
fn route(animation: RouteAnimation, secondary: RouteAnimation) -> RouteContext {
    RouteContext {
        id: RouteId(1),
        name: None,
        animation,
        secondary_animation: secondary,
        secondary_transition: None,
        opaque: true,
        user_gesture_in_progress: false,
        back_gesture: PopGesture::None,
        text_direction: TextDirection::Ltr,
        navigator: WeakEntity::new_invalid(),
        heroes: HeroScope::detached(RouteId(1)),
    }
}

/// An 800 × 600 page, Flutter's test surface.
const PAGE: gpui::Size<gpui::Pixels> = size(px(800.), px(600.));

/// Where the page's top-left corner paints with `frame`.
fn top_left(frame: &PageFrame) -> gpui::Point<gpui::Pixels> {
    let bounds = Bounds::new(point(px(0.), px(0.)), PAGE);
    let scaled = bounds.center() - (bounds.center() - bounds.origin) * frame.transform.scale;
    scaled + frame.transform.translation
}

#[test]
fn every_transition_has_a_spec_in_variant_order() {
    for (transition, spec) in PageTransition::ALL.iter().zip(&SPECS) {
        assert_eq!(*transition, spec.transition);
    }
    assert_eq!(PageTransition::ALL.len(), SPECS.len());
}

#[test]
fn transition_durations() {
    // (Flutter test or source, transition, push and pop duration in ms)
    let rows = [
        (
            "CupertinoPageTransitionsBuilder default duration is 500ms",
            PageTransition::Cupertino,
            500,
        ),
        // The test's name says 800 ms; `kTransitionMilliseconds` is 450 since Flutter 3.32 (its pumps still pass).
        (
            "FadeForwardsPageTransitionBuilder default duration is 800ms",
            PageTransition::FadeForwards,
            450,
        ),
        (
            "PredictiveBackPageTransitionsBuilder.transitionDuration (fade forwards')",
            PageTransition::PredictiveBack,
            450,
        ),
        (
            "PageTransitionsBuilder.transitionDuration (zoom)",
            PageTransition::Zoom,
            300,
        ),
        (
            "PageTransitionsBuilder.transitionDuration (fade upwards)",
            PageTransition::FadeUpwards,
            300,
        ),
    ];
    for (name, transition, ms) in rows {
        let duration = Duration::from_millis(ms);
        assert_eq!(transition.durations(), (duration, duration), "{name}");
    }
}

#[test]
fn every_transition_rests_unmoved() {
    // A route on top at rest, and one fully covered at rest (offstage then, but its frame is still the identity for
    // the transitions whose painters stop when nothing runs): no frame needs a repaint once a transition ends.
    for transition in PageTransition::ALL {
        let top = frame(
            transition,
            &route(at(1., Completed), RouteAnimation::DISMISSED),
            PAGE,
        );
        assert_eq!(
            PageFrame {
                edge_shadow: None,
                ..top
            },
            PageFrame::IDENTITY,
            "{transition:?} on top"
        );
    }
}

#[test]
fn zoom_scrim() {
    // 'ZoomPageTransitionsBuilder uses theme color during transition effects': the scrim's opacity 75 ms and 125 ms
    // into a 300 ms push.
    let rows = [
        ("scaffolded page at 75 ms", 75., 0.122),
        ("non-scaffolded page at 125 ms", 125., 0.596),
    ];
    for (name, ms, opacity) in rows {
        let pushing = route(at(ms / 300., Forward), RouteAnimation::DISMISSED);
        let scrim = frame(PageTransition::Zoom, &pushing, PAGE)
            .backdrop
            .expect("a scrim while the push runs");
        // Flutter compares 8-bit colours (`withOpacity` rounds the alpha to 1/255).
        let alpha = |opacity: f32| (opacity * 255.).round();
        assert_eq!(alpha(scrim.a), alpha(opacity), "{name}: {}", scrim.a);
    }
}

#[test]
fn zoom_scales() {
    // `_ZoomEnterTransition` / `_ZoomExitTransition`: (row, transition's own animation, the route above's, scale,
    // opacity). The scale curve sequence ends exactly at its tweens' ends.
    let rows = [
        (
            "pushing page starts at 0.85, invisible",
            at(0.01, Forward),
            RouteAnimation::DISMISSED,
            0.85,
            0.,
        ),
        (
            "popping page ends at 0.9, faded out",
            at(0.01, Reverse),
            RouteAnimation::DISMISSED,
            0.9,
            0.,
        ),
        (
            "covered page grows to 1.05",
            at(1., Completed),
            at(0.999, Forward),
            1.05,
            1.,
        ),
        (
            "uncovered page shrinks from 1.1",
            at(1., Completed),
            at(0.999, Reverse),
            1.1,
            1.,
        ),
    ];
    for (name, animation, secondary, scale, opacity) in rows {
        let zoom = frame(PageTransition::Zoom, &route(animation, secondary), PAGE);
        assert!(
            (zoom.transform.scale - scale).abs() < 2e-3,
            "{name}: scale {}",
            zoom.transform.scale
        );
        assert!(
            (zoom.opacity - opacity).abs() < 1e-3,
            "{name}: opacity {}",
            zoom.opacity
        );
    }
}

#[test]
fn fade_forwards_secondary_opacity() {
    // FadeForwardsPageTransitionsBuilder delegatedTransition: (Flutter test, step, secondary animation, opacity). The
    // tests drive both animations from one controller, so the secondary's status is the controller's.
    let rows = [
        (
            "opacity fades out during forward secondary animation",
            "controller 0.0",
            at(0., Dismissed),
            1.,
        ),
        (
            "opacity fades out during forward secondary animation",
            "controller 0.25",
            at(0.25, Forward),
            0.,
        ),
        (
            "opacity fades in during reverse secondary animaation",
            "controller 0.75",
            at(0.25, Forward),
            0.,
        ),
        (
            "opacity fades in during reverse secondary animaation",
            "controller 1.0",
            at(0., Completed),
            1.,
        ),
    ];
    for (name, step, secondary, opacity) in rows {
        let below = route(at(1., Completed), secondary);
        let faded = frame(PageTransition::FadeForwards, &below, PAGE);
        assert!((faded.opacity - opacity).abs() < 1e-6, "{name}, {step}");
    }
}

#[test]
fn fade_forwards_background() {
    // 'FadeForwardsPageTransitionBuilder default duration is 800ms' (the background shows while the secondary
    // animation runs, transparent after) and 'FadeForwardsPageTransitionBuilder does not use ColoredBox for
    // non-opaque routes'. (row, opaque, secondary animation, background shown)
    let rows = [
        ("covered while the push runs", true, at(0.5, Forward), true),
        ("covered after the push", true, at(1., Completed), false),
        ("non-opaque route", false, at(0.5, Forward), false),
    ];
    for (name, opaque, secondary, shown) in rows {
        let below = RouteContext {
            opaque,
            ..route(at(1., Completed), secondary)
        };
        let backdrop = frame(PageTransition::FadeForwards, &below, PAGE).backdrop;
        assert_eq!(backdrop.is_some(), shown, "{name}");
    }
}

#[test]
fn predictive_back() {
    let gesture = |back_gesture, animation| RouteContext {
        user_gesture_in_progress: true,
        back_gesture,
        ..route(animation, RouteAnimation::DISMISSED)
    };
    let tracking = |progress, swipe_edge| {
        PopGesture::Tracking(BackGestureProgress {
            progress,
            swipe_edge,
        })
    };
    // 'predictive back falls back to FadeForwardsPageTransition': without a gesture it is fade forwards.
    for animation in [at(0.3, Forward), at(0.6, Reverse)] {
        let plain = route(animation, RouteAnimation::DISMISSED);
        assert_eq!(
            frame(PageTransition::PredictiveBack, &plain, PAGE),
            frame(PageTransition::FadeForwards, &plain, PAGE),
        );
    }
    // 'PredictiveBackPageTransitionsBuilder supports predictive back on Android': page b starts at x 0 and moves right
    // as the gesture progresses.
    let start = frame(
        PageTransition::PredictiveBack,
        &gesture(tracking(0., SwipeEdge::Left), at(1., Completed)),
        PAGE,
    );
    assert_eq!(top_left(&start).x, px(0.));
    let update = frame(
        PageTransition::PredictiveBack,
        &gesture(tracking(0.35, SwipeEdge::Left), at(0.65, Forward)),
        PAGE,
    );
    assert!(top_left(&update).x > px(0.));
    // The motion spec's constants at full progress: 90% scale, shifted width / 20 - 8 toward the swipe's edge.
    // (row, gesture, scale, translation x)
    let rows = [
        ("full progress from the left", SwipeEdge::Left, 0.9, 32.),
        ("full progress from the right", SwipeEdge::Right, 0.9, -32.),
    ];
    for (name, edge, scale, x) in rows {
        let full = frame(
            PageTransition::PredictiveBack,
            &gesture(tracking(1., edge), at(0., Forward)),
            PAGE,
        );
        assert!((full.transform.scale - scale).abs() < 1e-6, "{name}");
        assert_eq!(full.transform.translation, point(px(x), px(0.)), "{name}");
    }
    // Commit: the pop animation reverses from 1; the page starts where the gesture left it and slides toward 10% of
    // the height while fading out. (row, animation, opacity, translation x)
    let committed = PopGesture::Committed(BackGestureProgress {
        progress: 0.5,
        swipe_edge: SwipeEdge::Left,
    });
    let rows = [
        (
            "commit starts where the gesture left it",
            at(1., Reverse),
            1.,
            16.,
        ),
        (
            "commit ends faded, at 10% of the height",
            at(0., Dismissed),
            0.,
            60.,
        ),
    ];
    for (name, animation, opacity, x) in rows {
        let commit = frame(
            PageTransition::PredictiveBack,
            &gesture(committed, animation),
            PAGE,
        );
        assert!((commit.opacity - opacity).abs() < 1e-6, "{name}");
        assert!(
            (f32::from(commit.transform.translation.x) - x).abs() < 1e-3,
            "{name}"
        );
    }
    // The page below stays put while a gesture runs.
    let below = RouteContext {
        user_gesture_in_progress: true,
        ..route(at(1., Completed), at(0.5, Forward))
    };
    assert_eq!(
        frame(PageTransition::PredictiveBack, &below, PAGE),
        PageFrame::IDENTITY
    );
}

#[test]
fn cupertino_right_to_left() {
    // `SlideTransition` with `textDirection: rtl`: the page comes in from the left, the page below leaves right.
    let rows = [
        (
            "pushing page half way",
            at(0.5, Forward),
            RouteAnimation::DISMISSED,
        ),
        ("covered page", at(1., Completed), at(0.5, Forward)),
    ];
    for (name, animation, secondary) in rows {
        let ltr = frame(
            PageTransition::Cupertino,
            &route(animation, secondary),
            PAGE,
        );
        let rtl = RouteContext {
            text_direction: TextDirection::Rtl,
            ..route(animation, secondary)
        };
        let rtl = frame(PageTransition::Cupertino, &rtl, PAGE);
        assert_eq!(
            rtl.transform.translation.x, -ltr.transform.translation.x,
            "{name}"
        );
    }
}
