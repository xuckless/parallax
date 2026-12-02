# Examples: motion

Part of [examples.md](examples.md). [examples/motion](../examples/motion/) is the motion library's demo
([ROADMAP.md](../ROADMAP.md), Phase 7) and the app of Gate 7's "no frames while idle" check
([motion-idle-check.md](motion-idle-check.md)). One crate, every target, entry points as hello's
([examples.md](examples.md#hello)): `main.rs` on desktop and iOS, `android_main!` on Android, `start` on the web
(hello's Noto Sans, since a browser gives GPUI no fonts).

## Screens

A tab per row of `SCREENS` in [screens.rs](../examples/motion/src/screens.rs); a screen is one function that draws
from the demo's state. Batch 1 builds every screen on GPUI's own animation element and spring (`with_animation`,
`with_animations`, `with_spring`, [animation.rs](../upstream/gpui-pre/src/elements/animation.rs),
[spring.rs](../upstream/gpui-pre/src/spring.rs)), which parallax-motion builds on too. Each `// lane:` or
`// batch 2:` comment marks where a parallax-motion API takes over:

| Screen | What it shows now | Taken over by |
|---|---|---|
| Curves | a dot per curve (`CURVES`: GPUI's linear, quadratic, ease in out, ease out quint, bounce) crossing its track once; "Play" replays | lane curves: every `curves.dart` curve |
| Springs | a ball dragged along a track; let go, a spring takes it back to the middle from wherever it is | lane motion: the platform's spring, the drag's release velocity handed over, a decay ("fling") driver |
| Chains | fade in, slide, grow, one after another (`with_animations`) | batch 2 chains: flutter_animate's chains as data |
| Implicit | "Toggle width": the box springs to its new width, keeping its speed when toggled mid-flight | batch 2 implicit and layout transitions (lane layout's bounds) |
| Hero | a tile opens large, growing in place | batch 2 hero: the tile flies to its large place above the tree (lane layout's overlay) |
| Pages | "Push" slides a page in, "Back" drops it | lane navigator's page stack; batch 2 per-platform page transitions |

To add a screen: a row in `SCREENS`, its function, and its state in `Screens`.

## The idle meter

[lib.rs](../examples/motion/src/lib.rs) counts the frames GPUI paints with a zero-size canvas in the root (it paints
whenever the window draws, as [native-view's counter](examples-native-view.md#the-shared-side) does). The window
opens on Curves, so its first frames are an animation. Every pointer press or release restarts the meter: it waits
`SETTLE` (3 s, longer than any animation here runs), logs `motion: idle window starts, F frames so far`, counts over
`IDLE` (2 s) and logs `motion: idle frames N over 2000 ms`. Logging and reading the counter never notify, so the meter
itself draws nothing.

Why not an upstream counter: GPUI's own frame statistics (`Window::frame_duration_snapshot`, the debug frame
overlay's frame count) exist only with gpui's `profiler` feature, which would turn on for the whole workspace build.
The canvas counts draws; a frame presented without a draw (`needs_present`: scene animations, high-rate input) is
not counted, so the Wayland and web checks also count frames outside the app ([motion-idle-check.md](motion-idle-check.md)).

## Running it

As hello ([examples-run.md](examples-run.md)), from `examples/motion`: `cargo run -p motion` or `cargo parallax run
[linux|macos|windows|web|android|ios]`. Logs: stderr on desktop and iOS (`info` from motion), logcat tag `parallax`
on Android, the console on the web.
