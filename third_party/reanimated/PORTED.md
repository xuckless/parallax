# Code ported from React Native Reanimated

React Native Reanimated (software-mansion/react-native-reanimated) is MIT (see `LICENSE` here, shipped as
`LICENSE-REANIMATED` by `parallax-motion`). Every file that ports or adapts Reanimated code gets one row, with what it
left out (AGENTS.md porting rules 3, 4, 10 and 11 apply as for Flutter). Pinned Reanimated release: `4.8.0`
(`9262dae6a2f9ac39aab74f31dc83ce1d4363292a`). Paths are under `packages/react-native-reanimated/`.

Sync rule: when a new Reanimated release ships, diff each source path between the old and new tag and port the fixes.

| Reanimated path | Tag | Parallax path | Kind (port / oracle) | Dropped parts |
|---|---|---|---|---|
| `src/animation/spring/spring.ts`, `springUtils.ts`, `springConfigs.ts` | `4.8.0` | `crates/motion/src/motion/spring.rs` | port (Rust translation) | its closed forms (each frame is GPUI's `SpringConfig::step`, so an overdamped spring runs overdamped, where Reanimated runs it as critically damped), `clamp` and `scaleZetaToMatchClamps`, the "triggered twice" continuation, the config `velocity` (the motion's own velocity, handed over with `Motion::release`), `checkIfConfigIsValid`'s warnings, `reduceMotion` (per motion). Changed: the start energy uses the velocity the spring starts with |
| `src/animation/decay/decay.ts`, `rigidDecay.ts`, `utilsCommon.ts`, `utils.ts` | `4.8.0` | `crates/motion/src/motion/decay.rs` | port (Rust translation) | the per-frame integration (patch 0012's `FrictionSimulation`, drag = `deceleration ^ 1000`), `rubberBandDecay.ts` and `rubberBandFactor` (Flutter's `BouncingScrollSimulation` springs back), `velocityFactor`, the config `velocity`, `validateConfig` (the bounds enum makes its errors unrepresentable) |
| `src/commonTypes.ts` (`ReduceMotion`), `src/animation/utilCommon.ts` (`getReduceMotionFromConfig`, the reduced `onStart`) | `4.8.0` | `crates/motion/src/motion/reduce.rs`, `value.rs` | port | `ReducedMotionManager` (GPUI's `App::reduce_motion`), the `undefined` setting a parent animation passes down |
| `src/layoutReanimation/defaultAnimations/{Fade.ts, Slide.ts, Zoom.ts, Bounce.ts}`, `animationBuilder/{BaseAnimationBuilder.ts, ComplexAnimationBuilder.ts}`, `src/Easing.ts` (`quad`, `inOut`) | `4.8.0` | `crates/motion/src/chain/presets.rs` | port (presets as table rows compiled to flutter_animate chains) | presets that rotate, skew or scale one axis (`ZoomInRotate`/`ZoomOutRotate`, `Flip.ts`, `Stretch.ts`, `Roll.ts`, `Pinwheel.ts`, `Lightspeed.ts`, `Rotate.ts`), `ZoomIn/OutEasyUp/Down` (need the element's height before layout), `Keyframe.ts`, `defaultTransitions/`, `SharedTransition.ts`, the web implementation, `withTargetValues`, `withCallback`, `reduceMotion` (on the `Animate`/`Presence`), `randomDelay`, `rotate`, `restDisplacementThreshold`/`restSpeedThreshold`. Changed: positions are offsets from the layout place, not absolute origins; `withInitialValues` takes opacity, translate x/y and scale |
