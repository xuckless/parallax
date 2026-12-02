// Ported from flutter/flutter @ 3.50.1 (ae9b586f34a8443573f82ef57c3bf914a908cbf7):
// packages/flutter/lib/src/material/page_transitions_theme.dart (`_ZoomPageTransition`, `_ZoomEnterTransitionState`,
// `_ZoomExitTransitionState`, `_ZoomTransitionBase`, `_ZoomEnterTransitionPainter._drawScrim` and both painters'
// `paint`, `ZoomPageTransitionsBuilder._snapshotAwareDelegatedTransition`, `_FadeForwardsPageTransition`,
// `FadeForwardsPageTransitionsBuilder._delegatedTransition`) and
// packages/flutter/lib/src/widgets/page_transitions_builder.dart (`_FadeUpwardsPageTransition`). Copyright 2014 The
// Flutter Authors. BSD-3-Clause, see third_party/flutter/LICENSE.
//
// Dropped: snapshotting (`SnapshotWidget`, a raster cache: patch 0098 scales the live subtree), the
// `backgroundColor` options (no theme yet: `SURFACE` stands in for `ColorScheme.surface`), `IgnorePointer` in
// fade forwards' reverse half (the navigator blocks input to moving routes).

//! Material's page transitions: Android 10's zoom, Android 14's fade forwards, Android 8's fade upwards.

use gpui::{Hsla, PaintTransform, Pixels, Size, point, rgb};

use super::{PageFrame, dual, fractional, translated};
use crate::{
    curves::{Animatable, Cubic, Curves, Interval, Tween, TweenSequence, TweenSequenceItem},
    navigator::{RouteAnimation, RouteContext},
};

/// The colour Flutter's default theme paints behind zooming and fading pages (`ColorScheme.surface` of
/// `ThemeData()`: Material 3's baseline light surface). Parallax has no theme yet.
const SURFACE: u32 = 0xFEF7FF;

/// `_ZoomPageTransition.fastOutExtraSlowInTweenSequenceItems`: a curve sequence that is similar to the
/// 'fastOutExtraSlowIn' curve used in the native transition.
#[allow(clippy::expect_used, reason = "both weights are positive constants")]
fn scale_curve_sequence() -> TweenSequence<f32> {
    TweenSequence::new(vec![
        TweenSequenceItem::new(
            Tween::new(0.0_f32, 0.4).chain(Cubic::new(0.05, 0.0, 0.133333, 0.06)),
            0.166666,
        ),
        TweenSequenceItem::new(
            Tween::new(0.4_f32, 1.0).chain(Cubic::new(0.208333, 0.82, 0.25, 1.0)),
            1.0 - 0.166666,
        ),
    ])
    .expect("both weights are positive")
}

/// A tween of the page's scale through `_scaleCurveSequence`.
fn zoom_scale(begin: f32, end: f32, t: f32) -> f32 {
    Tween::new(begin, end)
        .chain(scale_curve_sequence())
        .evaluate(t)
}

/// Which way a zoom half runs: `reverse` is the `reverse:` flag Flutter passes the enter and exit transitions.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Zoom {
    Enter { reverse: bool },
    Exit { reverse: bool },
}

/// `_ZoomEnterTransitionState` / `_ZoomExitTransitionState` with their painters: nothing moves unless `animation`
/// runs (the painters paint the child untransformed otherwise); the scrim only on a forward enter that is not done.
fn zoom(half: Zoom, animation: RouteAnimation) -> PageFrame {
    if !animation.status.is_animating() {
        return PageFrame::IDENTITY;
    }
    let t = animation.value;
    let (fade, scale, scrim) = match half {
        // `_fadeInTransition`, `_scaleUpTransition` / `_scaleDownTransition`, `_scrimOpacityTween`.
        Zoom::Enter { reverse: false } => (
            Interval::new(0.125, 0.250).evaluate(t),
            zoom_scale(0.85, 1.00, t),
            (!animation.status.is_completed())
                .then(|| 0.60 * Interval::new(0.2075, 0.4175).evaluate(t)),
        ),
        Zoom::Enter { reverse: true } => (1.0, zoom_scale(1.10, 1.00, t), None),
        // `_fadeOutTransition`, `_scaleDownTransition` / `_scaleUpTransition`.
        Zoom::Exit { reverse: true } => (
            1.0 - Interval::new(0.0825, 0.2075).evaluate(t),
            zoom_scale(1.00, 0.90, t),
            None,
        ),
        Zoom::Exit { reverse: false } => (1.0, zoom_scale(1.00, 1.05, t), None),
    };
    PageFrame {
        transform: PaintTransform {
            scale,
            ..PaintTransform::IDENTITY
        },
        opacity: fade,
        backdrop: scrim
            .filter(|opacity| *opacity > 0.0)
            .map(|opacity| surface().opacity(opacity)),
        ..PageFrame::IDENTITY
    }
}

fn surface() -> Hsla {
    rgb(SURFACE).into()
}

/// `_ZoomPageTransition.build`: zooms and fades the page in, zooms it out as it pops.
pub(super) fn zoom_primary(route: &RouteContext, _: Size<Pixels>) -> PageFrame {
    dual(
        route.animation,
        |animation| zoom(Zoom::Enter { reverse: false }, animation),
        |animation| zoom(Zoom::Exit { reverse: true }, animation),
    )
}

/// `_snapshotAwareDelegatedTransition`: the page below zooms out a little as one covers it, and back in from 1.1
/// as that one pops.
pub(super) fn zoom_secondary(route: &RouteContext, _: Size<Pixels>) -> PageFrame {
    dual(
        route.secondary_animation.reversed(),
        |animation| zoom(Zoom::Enter { reverse: true }, animation),
        |animation| zoom(Zoom::Exit { reverse: false }, animation),
    )
}

/// `FadeForwardsPageTransitionsBuilder._transitionCurve`, used by all of the sliding transition animations.
fn fade_forwards_slide(begin: f32, end: f32, t: f32) -> f32 {
    Tween::new(begin, end)
        .chain(Curves::EASE_IN_OUT_CUBIC_EMPHASIZED)
        .evaluate(t)
}

/// `_fadeInTransition` and `_fadeOutTransition`.
fn fade_in(t: f32) -> f32 {
    Interval::new(0.0, 0.75).evaluate(t)
}

fn fade_out(t: f32) -> f32 {
    1.0 - Interval::new(0.0, 0.25).evaluate(t)
}

/// `_FadeForwardsPageTransition.build`: the new page slides in from right to left while fading in; on pop it slides
/// back while fading out.
pub(super) fn fade_forwards_primary(route: &RouteContext, size: Size<Pixels>) -> PageFrame {
    dual(
        route.animation,
        |animation| {
            let dx = fade_forwards_slide(0.25, 0.0, animation.value);
            translated(fractional(size, dx, 0.), fade_in(animation.value))
        },
        |animation| {
            let dx = fade_forwards_slide(0.0, 0.25, animation.value);
            translated(fractional(size, dx, 0.), fade_out(animation.value))
        },
    )
}

/// `_delegatedTransition`: the previous page slides from right to left (fading out) as the new one appears, and back
/// (fading in) as it leaves; an opaque route paints the surface behind it while that runs.
pub(super) fn fade_forwards_secondary(route: &RouteContext, size: Size<Pixels>) -> PageFrame {
    let moved = dual(
        route.secondary_animation.reversed(),
        |animation| {
            let dx = fade_forwards_slide(-0.25, 0.0, animation.value);
            translated(fractional(size, dx, 0.), fade_in(animation.value))
        },
        |animation| {
            let dx = fade_forwards_slide(0.0, -0.25, animation.value);
            translated(fractional(size, dx, 0.), fade_out(animation.value))
        },
    );
    let animating = route.secondary_animation.status.is_animating();
    PageFrame {
        backdrop: (route.opaque && animating).then(surface),
        ..moved
    }
}

/// `_FadeUpwardsPageTransition`: slides the page upwards and fades it in, starting from 1/4 screen below the top.
pub(super) fn fade_upwards_primary(route: &RouteContext, size: Size<Pixels>) -> PageFrame {
    let t = route.animation.value;
    let dy = Tween::new(0.25_f32, 0.0)
        .chain(Curves::FAST_OUT_SLOW_IN)
        .evaluate(t);
    translated(
        point(Pixels::ZERO, size.height * dy),
        Curves::EASE_IN.evaluate(t),
    )
}

/// Fade upwards leaves the page below where it is.
pub(super) fn fade_upwards_secondary(_: &RouteContext, _: Size<Pixels>) -> PageFrame {
    PageFrame::IDENTITY
}
