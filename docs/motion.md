# parallax-motion

[`parallax-motion`](../crates/motion) is Parallax's motion library (plan: [ROADMAP.md](../ROADMAP.md) Phase 7),
re-exported by the `parallax` facade. It is built on GPUI's own animation pieces, never beside them: GPUI's
`SpringConfig` is its only spring, patch 0012's Flutter simulations its friction and bounce, `App::reduce_motion` (set
from the OS by patches 0039–0043) its reduce-motion switch, and `Window::request_animation_frame` its frame clock, as
upstream's `AnimationElement` uses them.

| Module | What it is | Doc |
|---|---|---|
| [`curves`](../crates/motion/src/curves.rs) | Every Flutter curve, `Lerp` for GPUI's types, tweens | [motion-curves.md](motion-curves.md) |
| [`motion`](../crates/motion/src/motion.rs) | `Motion<T>` (retargetable, keeps velocity), drivers (timed, spring, decay, gesture, any simulation, the app's own), Flutter's `AnimationController`, ticking, reduce motion | [motion-values.md](motion-values.md) |
| [`navigator`](../crates/motion/src/navigator.rs) | The page stack: Flutter's `Navigator` core, routes on `AnimationController`, back keys and gestures | [motion-navigator.md](motion-navigator.md) |
| [`transitions`](../crates/motion/src/transitions.rs) | Per-platform page transitions (Cupertino, Zoom, fade forwards and upwards, predictive back) from the behaviour table | [motion-page-transitions.md](motion-page-transitions.md) |

Rules every module keeps:

- **No idle frames.** Something animating asks for the next frame while it renders; once everything rests, the window
  gets no frames. [element.rs](../crates/motion/src/motion/element.rs)'s test checks it with GPUI's test platform.
- **Reduce motion is obeyed** through one table ([reduce.rs](../crates/motion/src/motion/reduce.rs)), default: follow
  the OS.
- **Ported, credited.** Sources: Flutter 3.50.1, React Native Reanimated 4.8.0 (and, in later lanes,
  flutter_animate). Ledgers: [Flutter](../third_party/flutter/PORTED.md), [Reanimated](../third_party/reanimated/PORTED.md).
- **One error enum**, `parallax_motion::Error`.
