# Motion values and the animation controller

`parallax_motion::motion` ([motion.rs](../crates/motion/src/motion.rs)); overview in [motion.md](motion.md).

## `Motion<T>`: a value that retargets and keeps its velocity

[value.rs](../crates/motion/src/motion/value.rs). A start always begins at the current value and velocity
(Reanimated's shared value), so a new target mid-flight carries on smoothly.

| Call | Driver | Source |
|---|---|---|
| `to(target, Timing::new(d, curve))` | timed, any `Curve` or `Fn(f32) -> f32`; velocity not carried | Flutter `_InterpolationSimulation`, Reanimated `withTiming` |
| `to(target, Spring::GENTLE)` | spring per component, keeps velocity toward the target | Reanimated `withSpring` on GPUI's `SpringConfig::step` |
| `decay(Decay::new().clamp(min, max))` | coast to a stop; `.rubber_band(min, max)` springs back | Reanimated `withDecay` on patch 0012's `FrictionSimulation` / `BouncingScrollSimulation` |
| `track(v, now)` per move, then `release(Release::To(..) / Release::Decay(..), now)` | a gesture moves it; on release the velocity GPUI's tracker measured goes to a spring or decay | Flutter `DragGestureRecognizer` (least-squares tracker, patch 0011) |
| `drive(Simulated(sim))` | any `gpui::physics::Simulation` on a one-component value | Flutter `animateWith` |
| `drive(my_driver)` | the app's `Driver` (`frame(elapsed) -> Frame`, `reduced(current)`) | |

`T: MotionValue`: a `Lerp` (curves) split into up to four `f32` components (`f32`, `Pixels`, `Point`, `Size`,
`Bounds`, `Edges`, `Corners`, `Hsla`, `Rgba`; add a type with one row in [components.rs](../crates/motion/src/motion/components.rs)).
Velocities are `T`s in units per second. `track` feeds each pair of components to a `gpui::VelocityTracker` (public
since [patch 0099](../patches/0099-public-velocity-tracker.patch)); a value held still 40 ms releases at rest. `set(v)`
jumps without tracking.

Reanimated's `withSpring` names: `stiffness`/`damping` or `duration`/`dampingRatio` → `SpringForm`, `mass`,
`overshootClamping`, `energyThreshold` (Reanimated 4 replaced `restDisplacementThreshold`/`restSpeedThreshold` with
it); presets `GENTLE` (default), `WIGGLY`, `SNAPPY`, `REANIMATED_3`, each also `_WITH_DURATION`; `From<SpringConfig>`.
`withDecay`: `deceleration` (velocity kept per ms; drag per second is its 1000th power), `clamp`, `rubberBandEffect`.
What each port changed or dropped is in its file header and the [Reanimated ledger](../third_party/reanimated/PORTED.md).

## `AnimationController`

[controller.rs](../crates/motion/src/motion/controller.rs): Flutter's controller as a state machine: `forward`,
`reverse`, `toggle`, `animate_to`, `animate_back`, `repeat(Repeat { min, max, reverse, period, count })`,
`fling(Fling)`, `animate_with`, `stop`, `reset`, `set_value`, bounds, `status()`, `velocity()`, `drive(&tween)`.
Listeners are queued `ControllerEvent`s (`Value`, `Status`); `CurvedAnimation`
([curved.rs](../crates/motion/src/motion/curved.rs)) adds a reverse curve. Flutter's
`animation_controller_test.dart` is the table in [controller_tests.rs](../crates/motion/src/motion/controller_tests.rs),
one row per Flutter test.

## Ticking

[element.rs](../crates/motion/src/motion/element.rs), upstream `AnimationElement`'s pull model: call
`motion.sample(window, cx)` (or, on an `Entity<AnimationController>`, `controller.sample(window, cx)`, which also emits
its events for `cx.subscribe`) while rendering; it ticks at `cx.background_executor().now()` and calls
`window.request_animation_frame()` only while moving. `div().with_motion(&entity, |el, v| el.opacity(v))` reads an
`Entity<Motion<T>>` at layout time. [ticker.rs](../crates/motion/src/motion/ticker.rs) is Flutter's `Ticker` clock:
time zero is the first frame after a start. Tests drive GPUI's fake clock (`advance_clock`, `simulate_next_frame`);
Flutter's `timeDilation` global is not ported.

## Reduce motion

`ReduceMotion` (`System` default, `Always`, `Never`) resolves against `App::reduce_motion`; reduced means, per kind:

| Kind | When reduced | Source |
|---|---|---|
| `Motion` with a target (timed, spring) | jumps to the target on its next frame | Reanimated |
| `Motion` decay | clamps into its bounds and stops | Reanimated `withDecay` |
| `Motion` app driver / simulation | `Driver::reduced(current)` (simulations stop in place) | Reanimated |
| `AnimationController` timed (`forward`, `animate_to`, …) | runs at 5% of the duration | Flutter `AnimationBehavior.normal` |
| `AnimationController::fling` | velocity × 200 | Flutter |
| `AnimationController::repeat`, `animate_with` | unchanged | Flutter |
| Hero flight ([motion-hero.md](motion-hero.md)) | no flight: heroes move with their pages | Parallax (Flutter flies at 5% speed) |

To change a row, change its file's code and this table together.
