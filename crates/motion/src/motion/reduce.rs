// Ported from software-mansion/react-native-reanimated packages/react-native-reanimated/src/commonTypes.ts
// (`ReduceMotion`) and src/animation/utilCommon.ts (`getReduceMotionFromConfig`) @ 4.8.0
// (9262dae6a2f9ac39aab74f31dc83ce1d4363292a). Copyright (c) 2016 Software Mansion. MIT, see
// third_party/reanimated/LICENSE.
//
// Dropped: `ReducedMotionManager` (GPUI's `App::reduce_motion`, set from the OS by patches 0039-0043, is the system
// value) and the `undefined` config that lets a parent animation pass its setting down (a motion has one setting).
// Added: `MotionKind::reduced`, one table of what each kind of animation does when reduced (Reanimated jumps, Flutter
// runs faster; Parallax picks per kind), and `AppReduceMotion`, the app's setting between the OS's and each motion's.

use gpui::{App, Global};

/// How an animation answers the OS reduce-motion setting (Reanimated's `ReduceMotion`). Default: follow the system.
///
/// What "reduced" does is the animation's [`MotionKind`] row: see [`MotionKind::reduced`].
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ReduceMotion {
    /// Reduce when the OS asks to (Reanimated's `System`, Flutter's `AnimationBehavior.normal`).
    #[default]
    System,
    /// Always reduce.
    Always,
    /// Never reduce, for motion that carries meaning (Reanimated's `Never`, Flutter's `AnimationBehavior.preserve`).
    Never,
}

impl ReduceMotion {
    /// Whether to reduce, given the OS setting (`App::reduce_motion`).
    pub fn resolve(self, os_reduce_motion: bool) -> bool {
        match self {
            ReduceMotion::System => os_reduce_motion,
            ReduceMotion::Always => true,
            ReduceMotion::Never => false,
        }
    }

    /// What an animation of `kind` does now: `None` runs it as is, `Some` is its row of [`MotionKind::reduced`].
    pub fn reaction(self, kind: MotionKind, os_reduce_motion: bool) -> Option<Reduced> {
        self.resolve(os_reduce_motion).then(|| kind.reduced())
    }
}

/// The app's reduce-motion setting, over the OS's: what every motion set to [`ReduceMotion::System`] follows. The
/// widgets theme sets it in `Theme::set` from `theme.motion.reduce_motion` (as it sets the icon theme), so the theme's
/// setting reaches `window.animated`, chains, presence, layout transitions and navigators as it reaches the widgets.
/// Unset (GPUI without the widgets theme), the OS decides. One value for the app: a window's own theme
/// (`Theme::set_for_window`) does not change it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct AppReduceMotion(pub ReduceMotion);

impl Global for AppReduceMotion {}

impl AppReduceMotion {
    /// Whether motion following the system reduces now: the app's setting against the OS's (`App::reduce_motion`).
    /// Every motion passes this where it would pass the OS's value.
    pub fn resolve(cx: &App) -> bool {
        let app = cx.try_global::<Self>().copied().unwrap_or_default();
        app.0.resolve(cx.reduce_motion())
    }
}

/// What a reduced animation does instead of running.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Reduced {
    /// Goes where it is heading at once and stops (Reanimated): a timed or spring animation to its target, a decay
    /// into its bounds, a repeat to its upper end; a simulation with no end stops where it is. A hero does not fly.
    Jump,
    /// Runs timed animations at 5% of their duration and flings 200 times harder (Flutter's
    /// `AnimationBehavior.normal`): still at least one frame, so an eternally repeating chain keeps yielding frames.
    /// A repeat or a simulation runs unchanged.
    Faster,
}

/// How fast timed animations run under [`Reduced::Faster`]: Flutter runs them "at 5% of the normal duration to limit
/// most animations to a single frame" rather than at zero, so an eternally repeating chain still yields a frame.
pub(crate) const REDUCED_DURATION_SCALE: f64 = 0.05;
/// How much harder a fling throws under [`Reduced::Faster`] ("arbitrary (it was chosen because it worked for the
/// drawer widget)").
pub(crate) const REDUCED_FLING_SCALE: f64 = 200.0;

/// The kinds of animation parallax-motion runs, each with one row in [`Self::reduced`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum MotionKind {
    /// A [`Motion`](super::Motion).
    Motion,
    /// An [`AnimationController`](super::AnimationController) the app drives.
    Controller,
    /// A navigator route's transition (its controller).
    Route,
    /// A flutter_animate chain ([`Animate`](crate::chain::Animate), `AnimateList`).
    Chain,
    /// A [`Presence`](crate::chain::Presence) child's entering or exiting chain.
    Presence,
    /// An [`Implicit`](crate::implicit::Implicit) value (and `window.animated`).
    Implicit,
    /// A layout transition (`LayoutExt::layout`).
    LayoutTransition,
    /// An `AnimatedSize` box.
    AnimatedSize,
    /// A hero flight between routes.
    Hero,
}

impl MotionKind {
    /// The reduce-motion table: what each kind does when motion is reduced. To add a kind or change a row: its
    /// variant, its row here and in docs/motion-values.md.
    pub const fn reduced(self) -> Reduced {
        match self {
            // Reanimated: a value goes straight to where it is heading.
            MotionKind::Motion
            | MotionKind::Implicit
            | MotionKind::LayoutTransition
            | MotionKind::AnimatedSize => Reduced::Jump,
            // flutter_animate runs on Flutter's controller, but Parallax follows Reanimated's presets it hosts.
            MotionKind::Chain | MotionKind::Presence => Reduced::Jump,
            // Flutter's `AnimationBehavior.normal`.
            MotionKind::Controller | MotionKind::Route => Reduced::Faster,
            // No flight: heroes show in their pages, whose transitions run faster (Flutter flies them at 5% speed).
            MotionKind::Hero => Reduced::Jump,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn resolve_table() {
        // (setting, OS reduces, reduced)
        let rows = [
            (ReduceMotion::System, false, false),
            (ReduceMotion::System, true, true),
            (ReduceMotion::Always, false, true),
            (ReduceMotion::Always, true, true),
            (ReduceMotion::Never, false, false),
            (ReduceMotion::Never, true, false),
        ];
        for (setting, os, reduced) in rows {
            assert_eq!(setting.resolve(os), reduced, "{setting:?} with OS {os}");
            let expected = reduced.then_some(Reduced::Faster);
            assert_eq!(
                setting.reaction(MotionKind::Controller, os),
                expected,
                "{setting:?} with OS {os}"
            );
        }
    }
}
