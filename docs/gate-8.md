# Gate 8 check

Gate 8 ([ROADMAP.md](../ROADMAP.md), Phase 8): every widget works by keyboard, touch, mouse and screen reader on
every target ([widgets-checks.md](widgets-checks.md)). Written for a 0.3.1 that never shipped, it closes with 0.4.0,
the first line under the API rule. Checked 2026-12-03 on the release candidate `wave-20-ios` `2587ab2` (all of
`wave-20` plus the Windows and iOS lanes; fork `0.3.16-parallax.0.zed.20261203.1.g0ad6d70`, Zed `0ad6d70`).

**Gate 8: automated part PASS but for three rows, released over by the owner (2026-12-03): a Windows product issue
(toast after a mouse click), one check-harness timeout on Android and iOS, and one iOS row on its first run.** The
owner's runs by ear and by hand were not run; the builds prepared on pixl-mac were deleted on 2026-12-09 and would be prepared fresh. CI: dispatch
[47054526547](https://github.com/xuckless/parallax/actions/runs/47054526547).

## Widget checks per target (191 rows each)

| Target | Job (run 47054526547) | Result |
|---|---|---|
| Host (GPUI test platform) | `linux`, `windows`, `macos` (`cargo test -p widgets`) | every row, all four inputs: pass |
| Wayland, X11 (headless Weston) | `essentials linux` | 179 pass, 12 skip, 0 fail each |
| Windows (UI Automation, touch-inject) | `essentials windows` | 179 pass, 11 skip, 1 fail: the toast mouse-close row ([known-flaky.md](known-flaky.md#known-issues-product)) |
| macOS | `essentials macos` | the demo opens, motion idle 0 frames; the per-row run needs Accessibility access: an owner check |
| Android API 35 emulator | `essentials android` | 105 pass, 85 skip, 1 fail: the sheet detents close row, a check-harness timeout ([known-flaky.md](known-flaky.md)); it passed before the stable check |
| iOS (tallest iPad simulator, idb) | `essentials ios` | 99 pass, 90 skip, 2 fail: the same sheet row, and AM/PM tapped twice, run for the first time since it left the iPad skip list ([known-flaky.md](known-flaky.md)); every row passed in [47048259285](https://github.com/xuckless/parallax/actions/runs/47048259285) with AM/PM skipped |
| Web: Chromium, Firefox, Firefox touch | `essentials web` | all pass: Chromium 182 pass, 9 skip; Firefox 145, 46 skip (no touch); Firefox touch 138, 53 skip (no mouse) |

Skips are steps a target cannot drive (Android's `input` sends no mouse button; TalkBack and VoiceOver by ear are
owner checks). Per-widget columns and what fixed the Linux rows: [widgets-checks-results.md](widgets-checks-results.md).

## What Wave 20 fixed to get here

| Target | Fix |
|---|---|
| Windows | The checks read UI Automation bounds on screen (they were treated as frame-relative and clicked outside the window), a 1000 px client area, Narrator's default action, typing and UIA patterns as Appium's Windows driver, Playwright's stable check before a pointer step |
| Windows (product) | Narrator opens and closes popup triggers: an unhandled `Expand`/`Collapse` is a `Click` (patch 0127); a popup button without an open state has Invoke (AccessKit patch 0023) |
| iOS | One iPad simulator booted and ready before anything builds; the driver reads only the nodes a row asks for (72 → 26 min); date and time segments accept typing (a real bug: no document length); dialogs and toasts are VoiceOver containers (Flutter's `SemanticsObjectContainer`) |
| Every target | A screen reader's Click on a control scrolled out of view scrolls it in, then presses it (patch 0124) |

## API gate

The API gate (0.4.0, [api-stability.md](api-stability.md)): semver checks in CI, every example and the plugin
template on `parallax` alone, a break fails CI unless it opens the next line. Evidence in run 47054526547: `api`
(cargo-public-api snapshots in [api/](../api/) and cargo-semver-checks, [api-checks.md](api-checks.md)), `check-facade-deps.sh` in `api`
(every example, and `examples/plugin-hello` made by `cargo parallax new --plugin`, [plugins.md](plugins.md)), the
workspace build and tests in `linux`, `windows`, `macos`, `android`, `wasm` (plugin-hello is a member), `gate5 *` (every example through `cargo parallax`). Verdict: pass. Fresh install
from crates.io: [Release](#release).

## Flaky in the release candidate

`gate5 ios` (its 18-minute timeout), `android-smoke` and `essentials ios` on the Windows lane's run (emulator offline,
idb not answering), and the Android sheet row above: [known-flaky.md](known-flaky.md), with runs and follow-ups.

## Owner's runs

Screen readers by ear (TalkBack, VoiceOver, Narrator, Orca) and macOS notarization with the owner's Developer ID:
not run. Real devices: added once the owner has them ([test rules](rules/code-style.md#tests)). The Windows
toast after a mouse click was fixed in 0.4.1 ([widgets-checks-results.md](widgets-checks-results.md)).

## Release

0.4.0 published 2026-12-03 from `main` (tag `v0.4.0`, branch `release/0.4`): the 26 fork crates (`parallax-gpui*`
0.3.16-parallax.0.zed.20261203.1.g0ad6d70, `parallax-accesskit-*`), then `parallax-web`, `-ios`, `-android`,
`-motion`, `-platform`, `-ext`, `-widgets`, `parallax` and `cargo-parallax` 0.4.0. Fresh install, headless:
`cargo install cargo-parallax --version 0.4.0`, `cargo parallax new --plugin` (its lock: `parallax` 0.4.0 and the
fork from crates.io, no path dependency), `cargo build` and `cargo test` of the plugin and its example app on Linux,
`cargo check --target wasm32-unknown-unknown`: all pass.

---
*Last updated: 2026-12-09 · Audited for Parallax 0.9.x*
*If you notice any outdated details or inconsistencies, please [raise an issue](https://github.com/xuckless/parallax/issues).*
