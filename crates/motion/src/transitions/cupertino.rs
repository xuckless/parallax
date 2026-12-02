// Ported from flutter/flutter packages/flutter/lib/src/cupertino/route.dart @ 3.50.1
// (ae9b586f34a8443573f82ef57c3bf914a908cbf7): `_kRightMiddleTween`, `_kMiddleLeftTween`,
// `_CupertinoPageTransitionState._setupAnimation` and `build`, `CupertinoPageTransition.delegatedTransition`, and
// `_CupertinoEdgeShadowDecoration.kTween`. Copyright 2014 The Flutter Authors. BSD-3-Clause, see
// third_party/flutter/LICENSE.
//
// Dropped: `CupertinoFullscreenDialogTransition` (no fullscreen dialogs yet), `transformHitTests` (the navigator
// blocks input to moving routes), the shadow painter's 1 px bands (a GPUI linear gradient paints the same ramp).

//! iOS's page transition: the page slides in from the end edge with a faint shadow on its start edge; the page below
//! slides a third of the way out the other side. A back gesture drives both linearly.

use gpui::{Pixels, Size, rgba};

use super::{PageFrame, fractional, translated};
use crate::{
    curves::{Curve, Curves},
    motion::curve_value,
    navigator::{RouteAnimation, RouteContext},
};

/// `_kRightMiddleTween`: offset from offscreen to the right to fully on screen (x only; y is 0).
const RIGHT_MIDDLE: (f32, f32) = (1.0, 0.0);
/// `_kMiddleLeftTween`: offset from fully on screen to 1/3 offscreen to the left.
const MIDDLE_LEFT: (f32, f32) = (0.0, -1.0 / 3.0);
/// `_CupertinoEdgeShadowDecoration.kTween`'s end: the eyeballed gradient's colour at the start edge (it fades to
/// transparent over 5% of the page's width).
const EDGE_SHADOW: u32 = 0x00000004;

/// `_primaryPositionAnimation` and `_primaryShadowAnimation`: curved unless a back gesture drives the route.
pub(super) fn primary(route: &RouteContext, size: Size<Pixels>) -> PageFrame {
    let animation = route.animation;
    let linear = route.user_gesture_in_progress;
    let position = match linear {
        true => animation.value,
        false => curved(
            &Curves::FAST_EASE_IN_TO_SLOW_EASE_OUT,
            Some(&Curves::FAST_EASE_IN_TO_SLOW_EASE_OUT.flipped()),
            animation,
        ),
    };
    let shadow = match linear {
        true => animation.value,
        false => curved(&Curves::LINEAR_TO_EASE_OUT, None, animation),
    };
    let (begin, end) = RIGHT_MIDDLE;
    let dx = route
        .text_direction
        .mirror(begin + (end - begin) * position);
    PageFrame {
        edge_shadow: Some(gpui::Hsla::from(rgba(EDGE_SHADOW)).opacity(shadow)),
        ..translated(fractional(size, dx, 0.), 1.)
    }
}

/// `_secondaryPositionAnimation`: the page below moves a third out as this one covers it.
pub(super) fn secondary(route: &RouteContext, size: Size<Pixels>) -> PageFrame {
    let animation = route.secondary_animation;
    let position = match route.user_gesture_in_progress {
        true => animation.value,
        false => curved(
            &Curves::LINEAR_TO_EASE_OUT,
            Some(&Curves::EASE_IN_TO_LINEAR),
            animation,
        ),
    };
    let (begin, end) = MIDDLE_LEFT;
    let dx = route
        .text_direction
        .mirror(begin + (end - begin) * position);
    translated(fractional(size, dx, 0.), 1.)
}

/// `CurvedAnimation(parent: animation, curve:, reverseCurve:)`'s value.
fn curved(curve: &dyn Curve, reverse_curve: Option<&dyn Curve>, animation: RouteAnimation) -> f32 {
    curve_value(curve, reverse_curve, animation.value, animation.direction)
}
