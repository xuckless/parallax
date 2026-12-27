# Speed numbers

Up: [docs index](README.md) · See also: [release size and speed](release-size.md), [CI](ci.md),
[the demo's frame rate](examples-demo-frame-rate.md)

[speed-numbers.sh](../scripts/speed-numbers.sh) builds [examples/widgets](examples-widgets.md) for release and runs its
speed screen (`--speed 50000`, [speed.rs](../examples/widgets/src/speed.rs)) twice on one target: a full window
`VirtualList` of 50,000 rows with a title and a second line each. The release profile is the one
[a new app gets](release-size.md#the-settings) (`lto = "fat"`, one codegen unit, stripped).

## Run it

```sh
scripts/speed-numbers.sh linux                       # also: web, macos
scripts/speed-numbers.sh android --device <serial>   # a running emulator; --device only if there are several
scripts/speed-numbers.sh ios --device <udid>         # a booted simulator
```

The table and the JSON go to `target/speed-numbers/<target>.{md,json}`, next to each run's log. All targets need
cargo-parallax on PATH (`cargo install --path crates/cli`) and that target's tools. Linux runs in a private headless
GNOME Shell ([linux-run-check.sh](../scripts/linux-run-check.sh)), the web in headless Chromium
([speed-web.mjs](../scripts/speed-web.mjs), `CHROMIUM` names it) and needs Node 22. macOS opens a window on the desktop.
Android builds a signed APK: without `[android.release]` the script makes a throwaway key and puts
`parallax.toml` back afterwards. The example builds x86_64 only, so it needs an x86_64 emulator.

## How each number is taken

| Number | How |
|---|---|
| Launch to first frame | From just before the process is started (web: the page load is asked for; Android: `am start`, on the device's clock) to the start of the frame after the first one was presented |
| Scroll: frame interval | One wheel event per frame at 2400 px/s for 10 s; the time from each frame to the next. Vsync sets its floor |
| Scroll: app work per frame | From the wheel event to the end of the app's paint, without the renderer's present |
| Memory at rest, after the scroll | 3 s after the first frame and 3 s after the scroll. Linux, macOS, iOS simulator: resident size (`ps`). Android: total PSS (`dumpsys meminfo`). Web: resident size of the page's renderer process |
| App size | Linux: the binary. macOS, iOS: the `.app`. Android: the APK. Web: the site's files. Also with each file gzipped (`-9`) |

MB is 10^6 bytes. Headless Chromium draws in software, and so does a runner's GNOME Shell: compare a number only with
one from the same machine. A simulator or emulator is not a phone.

## Results

| Measure | linux | web | android | ios | macos |
|---|---|---|---|---|---|
| Machine | not measured yet | not measured yet | not measured yet | not measured yet | not measured yet |
| Launch to first frame | not measured yet | not measured yet | not measured yet | not measured yet | not measured yet |
| Frame interval p50 / p95 / p99 | not measured yet | not measured yet | not measured yet | not measured yet | not measured yet |
| App work per frame p50 / p95 | not measured yet | not measured yet | not measured yet | not measured yet | not measured yet |
| Memory at rest / after the scroll | not measured yet | not measured yet | not measured yet | not measured yet | not measured yet |
| App size / gzipped | not measured yet | not measured yet | not measured yet | not measured yet | not measured yet |

## The CI warning

`essentials linux` ([ci.md](ci.md)) runs `speed-numbers.sh linux --machine ci` and compares the means of the two runs
with the `linux@ci` row of [speed-baseline.json](../scripts/speed-baseline.json). A measure over its baseline by more
than its margin is a warning on the run; the step never fails the build. The margins are chosen, not yet tried against
the runners' own spread:

| Measure | Margin | Why |
|---|---|---|
| Times | 25 % | A shared runner's CPU and its software renderer vary from run to run |
| Memory | 10 % | The allocator and the driver move it a little without a code change |
| Size | 5 % | The same sources build nearly the same bytes; a dependency update moves it |

Without a row nothing is compared. To record one, take the means from the job's `essentials-linux` artifact into the
file, or run with `--save-baseline` on the machine it stands for. Record it again after a change that is meant to cost
something. A new measure or target is a row in [speed-numbers.py](../scripts/speed-numbers.py).

---
*Last updated: 2026-12-27 · Audited for Parallax 0.10.x*
*If you notice any outdated details or inconsistencies, please [raise an issue](https://github.com/xuckless/parallax/issues).*
