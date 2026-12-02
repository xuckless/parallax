// Ported from flutter/flutter packages/flutter/lib/src/animation/animations.dart (`CurvedAnimation`) @ 3.50.1
// (ae9b586f34a8443573f82ef57c3bf914a908cbf7), with its test "CurvedAnimation running with different forward and
// reverse durations." from packages/flutter/test/animation/animations_test.dart. Copyright 2014 The Flutter Authors.
// BSD-3-Clause, see third_party/flutter/LICENSE.
//
// Changed: the parent is passed to `value` (no stored parent, no status listener): `value` reads the parent's
// status before evaluating, with Flutter's `_updateCurveDirection` rule, so a status that comes and goes between two
// reads is not seen. Dropped: `dispose`, `toString`, the "Invalid curve endpoint" `FlutterError` (the curves lane's
// `Curve::transform` debug-asserts its endpoints).

use std::rc::Rc;

use super::controller::{AnimationController, AnimationStatus};
use crate::curves::Curve;

/// A controller's value through a curve, with an optional different curve while it runs in reverse (Flutter's
/// `CurvedAnimation`). The direction is latched when the parent starts running, so reversing mid-flight keeps the
/// forward curve until the parent stops, as in Flutter.
#[derive(Clone)]
pub struct CurvedAnimation {
    /// The curve going forward (and in reverse when there is no reverse curve).
    pub curve: Rc<dyn Curve>,
    /// The curve while running in reverse.
    pub reverse_curve: Option<Rc<dyn Curve>>,
    curve_direction: Option<AnimationStatus>,
}

impl CurvedAnimation {
    /// `curve` both ways, or `reverse_curve` in reverse.
    pub fn new(curve: Rc<dyn Curve>, reverse_curve: Option<Rc<dyn Curve>>) -> Self {
        CurvedAnimation {
            curve,
            reverse_curve,
            curve_direction: None,
        }
    }

    /// The parent's value through the active curve.
    pub fn value(&mut self, parent: &AnimationController) -> f64 {
        self.curve_direction = latch_direction(self.curve_direction, parent.status());
        let direction = self.curve_direction.unwrap_or(parent.status());
        f64::from(curve_value(
            self.curve.as_ref(),
            self.reverse_curve.as_deref(),
            parent.value() as f32,
            direction,
        ))
    }
}

/// `_updateCurveDirection`: the status a running animation started with, held until it stops (`None` while stopped).
/// `DualTransitionBuilder._calculateEffectiveAnimationStatus` is the same rule, so page transitions use it too.
pub(crate) fn latch_direction(
    latched: Option<AnimationStatus>,
    status: AnimationStatus,
) -> Option<AnimationStatus> {
    status.is_animating().then(|| latched.unwrap_or(status))
}

/// `CurvedAnimation.value`: `t` through `curve`, or `reverse_curve` while `direction` is reverse; exact at 0 and 1.
pub(crate) fn curve_value(
    curve: &dyn Curve,
    reverse_curve: Option<&dyn Curve>,
    t: f32,
    direction: AnimationStatus,
) -> f32 {
    let active_curve = match (reverse_curve, direction) {
        (Some(reverse_curve), AnimationStatus::Reverse) => reverse_curve,
        _ => curve,
    };
    if t == 0.0 || t == 1.0 {
        return t;
    }
    active_curve.transform(t)
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use web_time::Instant;

    use super::*;
    use crate::{Curves, Tween};

    #[test]
    fn curved_animation_running_with_different_forward_and_reverse_durations() {
        let mut controller = AnimationController::new()
            .with_duration(Duration::from_millis(100))
            .with_reverse_duration(Duration::from_millis(50));
        let mut curved =
            CurvedAnimation::new(Rc::new(Curves::LINEAR), Some(Rc::new(Curves::LINEAR)));
        let start = Instant::now();
        let tick = |controller: &mut AnimationController, ms: u64| {
            controller.tick(start + Duration::from_millis(ms), false);
        };
        assert_eq!(controller.forward(None), Ok(()));
        tick(&mut controller, 0);
        // (frame time, value) forward, then reverse from 100 ms on
        for (ms, value) in [
            (10, 0.1),
            (20, 0.2),
            (30, 0.3),
            (40, 0.4),
            (50, 0.5),
            (60, 0.6),
            (70, 0.7),
            (80, 0.8),
        ]
        .into_iter()
        .chain([(90, 0.9), (100, 1.0)])
        {
            tick(&mut controller, ms);
            assert!(
                (curved.value(&controller) - value).abs() < 1e-6,
                "forward at {ms} ms"
            );
        }
        assert_eq!(controller.reverse(None), Ok(()));
        for (ms, value) in [
            (110, 1.0),
            (120, 0.8),
            (130, 0.6),
            (140, 0.4),
            (150, 0.2),
            (160, 0.0),
        ] {
            tick(&mut controller, ms);
            assert!(
                (curved.value(&controller) - value).abs() < 1e-6,
                "reverse at {ms} ms"
            );
        }
    }

    /// tween_test.dart's "Can animate tweens" and "Can drive tweens": both are `drive` here.
    #[test]
    fn can_animate_and_drive_tweens() {
        let tween = Tween {
            begin: 0.30_f32,
            end: 0.50,
        };
        let mut controller = AnimationController::new();
        controller.set_value(0.50);
        assert!((controller.drive(&tween) - 0.40).abs() < 1e-6);
    }
}
