# Motion: the no-idle-frames check

Gate 7 ([ROADMAP.md](../ROADMAP.md), Phase 7): "the motion demo runs on every target with no frames while idle".
[motion-idle-check.sh](../scripts/motion-idle-check.sh) `<target> [args]` runs [examples/motion](examples-motion.md),
whose window opens playing an animation, and passes only when the demo's idle meter logs
`motion: idle frames 0 over 2000 ms` after it settled, and `motion: idle window starts, F frames so far` shows F > 1
(the animation itself was drawn, so the counter works). The last measurement counts.

| Target | How it runs | Also counted outside the app |
|---|---|---|
| `wayland` | [linux-run-check.sh](../scripts/linux-run-check.sh) in a private headless GNOME Shell | the app's `wl_surface` commits between the two lines (`WAYLAND_DEBUG=client`, in order with the app's log): 0 |
| `x11` | `linux-run-check.sh --x11`: the same Shell, the app on its Xwayland (`DISPLAY` and cookie from mutter) | — |
| `macos`, `windows` | [run-check.sh](../scripts/run-check.sh) `cargo parallax run <target>` | — |
| `ios <udid>` | run-check.sh `cargo parallax run ios --simulator <udid>` | — |
| `android [<serial>]` | `cargo parallax run android`, then logcat polled for 120 s | — |
| `web <url> <chromium>` | [motion-idle-check.mjs](../scripts/motion-idle-check.mjs) loads a served demo in a fresh headless Chromium (CDP) | the page's `requestAnimationFrame` callbacks between the two lines, marked when the app logs them: 0 |

gpui_web draws only in a rAF callback and asks for one only when it has work, so 0 callbacks means the page cost the
browser nothing while idle. Wayland's commits catch a frame presented without a draw, which the in-app counter
misses ([examples-motion.md](examples-motion.md#the-idle-meter)).

## CI

Gate 5's jobs, which already build and launch every example ([ci-gate5.md](ci-gate5.md)), run it after their
examples: `gate5-linux` (`wayland`, then `x11`, with apt's `xwayland`), `gate5-macos`, `gate5-windows`,
`gate5-ios` (the job's simulator), `gate5-android` (last step of [gate5-android.sh](../scripts/gate5-android.sh)) and
`gate5-web` (the demo served on port 8772 beside the others, then `web http://127.0.0.1:8772/ google-chrome`).
Logs: `target/motion-idle-check/` (Linux: `target/linux-run-check/motion*/`), in each job's artifact.

## Locally

Linux: `scripts/motion-idle-check.sh wayland` (or `x11`), with cargo-parallax on PATH. Web: serve it first, as
gate5-web does: `scripts/run-check.sh --detach examples/motion "at http://127.0.0.1:8772/ " -- cargo parallax run web
--port 8772`, then `scripts/motion-idle-check.sh web http://127.0.0.1:8772/ chromium-browser`, then stop the server.
Android: one emulator or device, `scripts/motion-idle-check.sh android [<serial>]`.

## Results

Measured on 2026-12-01 (batch 1, the demo on GPUI's own animation element and spring):

| Target | Idle frames | Frames before (the animation) | Outside the app |
|---|---|---|---|
| Wayland (headless GNOME Shell, NVIDIA) | 0 | 31 | 0 commits (31 in all: one per frame) |
| X11 (its Xwayland) | 0 | 32 | — |
| Web (headless Chromium) | 0 | 27 | 0 rAF callbacks (50 before) |
| Android (API 33 emulator) | 0 | 51 | SurfaceFlinger `--latency`: 50 buffers, none after the animation |

hello, before any of this (the reproduction): on Wayland it commits 3 times while opening and then nothing for 18 s;
on the web its page runs 2 rAF callbacks while loading and none over the next 3 s. Upstream GPUI already idles at 0
frames; the check keeps it so.
