// Ported from flutter/flutter packages/flutter/lib/src/material/predictive_back_page_transitions_builder.dart @ 3.50.1
// (ae9b586f34a8443573f82ef57c3bf914a908cbf7): `PredictiveBackPageTransitionsBuilder.buildTransitions` and
// `_PredictiveBackSharedElementPageTransitionState` (its constants, `_updateAnimations` and `build`). Copyright 2014
// The Flutter Authors. BSD-3-Clause, see third_party/flutter/LICENSE.
//
// Dropped: the vertical shift `_getYShiftPosition` (GPUI's `BackGestureEvent` carries the start position and progress,
// not the finger's current position: the page moves sideways only), the rounded clip `ClipRRect` (GPUI clips to
// rectangles), `PredictiveBackFullscreenPageTransitionsBuilder`. The gesture's phase comes from the navigator
// (`PopGesture`) instead of a `WidgetsBindingObserver`.

//! Android's predictive back: while a system back gesture runs, the page shrinks to 90% and shifts toward the edge
//! the swipe came from; on commit it slides away and fades out. Without a gesture it is fade forwards.

use gpui::{PaintTransform, Pixels, Size, point};

use super::{PageFrame, material};
use crate::{
    curves::{Animatable, Curves, Interval, ThreePointCubic, Tween},
    navigator::{PopGesture, RouteContext, SwipeEdge},
};

// Constants as per the motion specs
// https://developer.android.com/design/ui/mobile/guides/patterns/predictive-back#motion-specs
const K_MIN_SCALE: f32 = 0.90;
const K_DIVISION_FACTOR: f32 = 20.0;
const K_MARGIN: f32 = 8.0;
const K_Y_POSITION_FACTOR: f32 = 0.1;

/// The duration of the commit transition. This is not the same as the builder's duration, which is the duration of
/// the route animation, so an Interval is used. Eyeballed on a Pixel 9 running Android 16.
const K_COMMIT_MILLISECONDS: f32 = 400.;
/// `FadeForwardsPageTransitionsBuilder.kTransitionMilliseconds`.
const K_TRANSITION_MILLISECONDS: f32 = 450.;
const K_CURVE: ThreePointCubic = Curves::EASE_IN_OUT_CUBIC_EMPHASIZED;
const K_COMMIT_INTERVAL: Interval<ThreePointCubic> = Interval {
    begin: 0.0,
    end: K_COMMIT_MILLISECONDS / K_TRANSITION_MILLISECONDS,
    curve: K_CURVE,
};

/// Only do a predictive back transition when the user is performing a pop gesture. Otherwise, for things like button
/// presses or other programmatic navigation, fall back to fade forwards.
pub(super) fn primary(route: &RouteContext, size: Size<Pixels>) -> PageFrame {
    if !route.user_gesture_in_progress {
        return material::fade_forwards_primary(route, size);
    }
    let animation = route.animation.value;
    let x_shift = size.width / K_DIVISION_FACTOR - Pixels::from(K_MARGIN);
    let edge_shift = |swipe_edge: Option<SwipeEdge>| match swipe_edge {
        Some(SwipeEdge::Left) | None => x_shift,
        Some(SwipeEdge::Right) => -x_shift,
    };
    let scale = |bounce: f32| Tween::new(1.0, K_MIN_SCALE).evaluate(bounce);
    // The page follows the gesture: `_bounceAnimation` is `ReverseAnimation(animation)`, the position runs from the
    // edge's shift to 0 on the animation. After a cancel there is no back event any more: the left edge's shift.
    let before_commit = |swipe_edge| PageFrame {
        transform: PaintTransform {
            translation: point(
                Tween::new(edge_shift(swipe_edge), Pixels::ZERO).evaluate(animation),
                Pixels::ZERO,
            ),
            scale: scale(1.0 - animation),
        },
        ..PageFrame::IDENTITY
    };
    match route.back_gesture {
        PopGesture::Tracking(progress) => before_commit(Some(progress.swipe_edge)),
        PopGesture::None => before_commit(None),
        PopGesture::Committed(last) => {
            // `_curvedAnimationReversed` drives the position and, through `_commitAnimation`, the fade; the bounce
            // runs from its last value back to 0 on `_curvedAnimation`.
            let committed = K_COMMIT_INTERVAL.evaluate(1.0 - animation);
            let bounce =
                Tween::new(0.0, last.progress).evaluate(K_COMMIT_INTERVAL.evaluate(animation));
            let last_drag = edge_shift(Some(last.swipe_edge)) * last.progress;
            let x = Tween::new(last_drag, size.height * K_Y_POSITION_FACTOR).evaluate(committed);
            PageFrame {
                transform: PaintTransform {
                    translation: point(x, Pixels::ZERO),
                    scale: scale(bounce),
                },
                opacity: Tween::new(1.0, 0.0).evaluate(committed),
                ..PageFrame::IDENTITY
            }
        }
    }
}

/// The page below stays put during a gesture (its own shared-element transition is at rest); fade forwards' otherwise.
pub(super) fn secondary(route: &RouteContext, size: Size<Pixels>) -> PageFrame {
    match route.user_gesture_in_progress {
        true => PageFrame::IDENTITY,
        false => material::fade_forwards_secondary(route, size),
    }
}
