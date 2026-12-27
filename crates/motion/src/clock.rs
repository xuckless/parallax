// The idea is Flutter's `timeDilation` (packages/flutter/lib/src/scheduler/binding.dart @ 3.50.1): one factor on the clock
// every animation reads. Nothing is copied: the clock here is a value of the app's, not a process global.

//! The clock animations move by: GPUI's own, which the dev overlay can slow down in a debug build
//! (docs/inspector.md). A release build's is always GPUI's.

use gpui::App;
use web_time::Instant;

/// How fast animations play.
#[cfg(debug_assertions)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum MotionSpeed {
    /// As they will for people.
    #[default]
    Full,
    /// Four times as long, to look at how something moves.
    Quarter,
}

#[cfg(debug_assertions)]
impl MotionSpeed {
    /// How much animation time passes in `real` time.
    fn of(self, real: std::time::Duration) -> std::time::Duration {
        match self {
            Self::Full => real,
            Self::Quarter => real / 4,
        }
    }
}

/// The app's animation clock once its speed was changed: at the moment `real` it showed `shown`, and has gone at
/// `speed` since. Without it the clock is GPUI's.
#[cfg(debug_assertions)]
struct AnimationClock {
    speed: MotionSpeed,
    real: Instant,
    shown: Instant,
}

#[cfg(debug_assertions)]
impl gpui::Global for AnimationClock {}

/// The time an animation's frame is drawn at: what to hand [`Motion::tick`](crate::Motion::tick). An animation reads
/// this clock alone: a time from another one is ahead of it once it was slowed.
pub fn animation_now(cx: &App) -> Instant {
    animation_time(cx.background_executor().now(), cx)
}

/// What the animation clock shows at the moment `real` of the system's clock.
pub fn animation_time(real: Instant, cx: &App) -> Instant {
    #[cfg(debug_assertions)]
    if let Some(clock) = cx.try_global::<AnimationClock>() {
        return clock.shown + clock.speed.of(real.saturating_duration_since(clock.real));
    }
    let _ = cx;
    real
}

/// How fast animations play now.
#[cfg(debug_assertions)]
pub fn motion_speed(cx: &App) -> MotionSpeed {
    cx.try_global::<AnimationClock>()
        .map(|clock| clock.speed)
        .unwrap_or_default()
}

/// Plays every animation at `speed` from here on; what runs goes on from where it is. What GPUI or the system animates
/// itself (a spinner's paint animation, a native view) keeps its speed.
#[cfg(debug_assertions)]
pub fn set_motion_speed(speed: MotionSpeed, cx: &mut App) {
    let real = cx.background_executor().now();
    let shown = animation_time(real, cx);
    cx.set_global(AnimationClock { speed, real, shown });
}
