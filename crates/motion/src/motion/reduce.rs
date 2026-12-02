// Ported from software-mansion/react-native-reanimated packages/react-native-reanimated/src/commonTypes.ts
// (`ReduceMotion`) and src/animation/utilCommon.ts (`getReduceMotionFromConfig`) @ 4.8.0
// (9262dae6a2f9ac39aab74f31dc83ce1d4363292a). Copyright (c) 2016 Software Mansion. MIT, see
// third_party/reanimated/LICENSE.
//
// Dropped: `ReducedMotionManager` (GPUI's `App::reduce_motion`, set from the OS by patches 0039-0043, is the system
// value) and the `undefined` config that lets a parent animation pass its setting down (a motion has one setting).

/// How an animation answers the OS reduce-motion setting (Reanimated's `ReduceMotion`). Default: follow the system.
///
/// What "reduced" does is each animation kind's row in docs/motion-values.md: a [`Motion`](super::Motion) jumps to
/// where its driver ends (Reanimated), an [`AnimationController`](super::AnimationController) runs its timed
/// animations at 5% of their duration and flings 200 times faster (Flutter's `AnimationBehavior.normal`).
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
        }
    }
}
