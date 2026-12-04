# Widget check results (Gate 8 evidence)

[widgets-checks.sh](../scripts/widgets-checks.sh) per target ([widgets-checks.md](widgets-checks.md)), branch
`wave-19-fix2-targets`, 2026-12-02. The chromium column is the merged `wave-19` (review-fix round, all six fix2 lanes) run of 2026-12-02: 191
rows, 182 pass, 9 skip, 0 fail; the android column is `wave-19-g8-android`'s run of 2026-12-02 (API 35 emulator): 191 rows,
106 pass, 85 skip (mouse: `input mouse` sends no button; screen reader: TalkBack by ear), 0 fail; the x11 and wayland columns are `wave-19-g8-linux`'s local runs of 2026-12-03 (headless Weston in a container, five runs each, all alike: 179 pass, 12 skip, 0 fail); the chromium, firefox and firefox-touch columns are CI `gate5-web` on `wave-19-g8-linux` e3b65c4 (run 47006500686): chromium 182 pass, 9 skip; firefox 145 pass, 46 skip (no touch); firefox-touch 138 pass, 53 skip (no mouse); 0 fail. A cell sums the widget's rows on that target: `pass` (skips: steps the target
cannot drive), `FAIL failed/total`. Local runs: web in headless Chromium and Playwright Firefox, x11 in headless
Weston (in a container) with Xwayland, Android on an API 35 emulator. The Colour screen's rows (`nodes/tab-color`, `color picker`) are `wave-21-w`'s local runs of 2026-12-03 (Chromium headless, Playwright Firefox and Firefox with touch, x11 and wayland in headless Weston in a container); Android, iOS and Windows come from CI.
Windows and iOS come from CI (open items below). The merged Firefox run did not start without an X display (headless Firefox's WebGL needs GLX: `FEATURE_FAILURE_WEBGL_EXHAUSTED_DRIVERS`); CI's `gate5-web` runs it.

| Widget | chromium | firefox | firefox-touch | x11 | android | wayland |
|---|---|---|---|---|---|---|
| nodes/tab-buttons | pass | pass | pass | pass | pass | pass |
| nodes/tab-color | pass | pass | pass | pass | not run | pass |
| nodes/tab-controls | pass | pass | pass | pass | pass | pass |
| nodes/tab-dates | pass | pass | pass | pass | pass | pass |
| nodes/tab-feedback | pass | pass | pass | pass | pass | pass |
| nodes/tab-lists | pass | pass | pass | pass | pass | pass |
| nodes/tab-navigation | pass | pass | pass | pass | pass | pass |
| nodes/tab-overlays | pass | pass | pass | pass | pass | pass |
| nodes/tab-select | pass | pass | pass | pass | pass | pass |
| nodes/tab-text-field | pass | pass | pass | pass | pass | pass |
| app bar | pass | pass (1 skip) | pass (2 skip) | pass | pass (3 skip) | pass |
| badge | pass | pass (1 skip) | pass (1 skip) | pass | pass (2 skip) | pass |
| button | pass | pass (1 skip) | pass (1 skip) | pass | pass (2 skip) | pass |
| calendar | pass | pass (1 skip) | pass (2 skip) | pass | pass (3 skip) | pass |
| card | pass | pass (1 skip) | pass (1 skip) | pass | pass (2 skip) | pass |
| checkbox | pass | pass (1 skip) | pass (2 skip) | pass | pass (3 skip) | pass |
| color picker | pass (3 skip) | pass (5 skip) | pass (5 skip) | pass (4 skip) | not run | pass (4 skip) |
| combobox | pass | pass (2 skip) | pass (2 skip) | pass (1 skip) | pass (3 skip) | pass (1 skip) |
| date-picker | pass | pass (1 skip) | pass (2 skip) | pass | pass (3 skip) | pass |
| date-picker-typed | pass (1 skip) | pass (2 skip) | pass (2 skip) | pass (1 skip) | pass (2 skip) | pass (1 skip) |
| date-time-picker | pass (1 skip) | pass (2 skip) | pass (2 skip) | pass (1 skip) | pass (2 skip) | pass (1 skip) |
| dialog | pass | pass (1 skip) | pass (2 skip) | pass | pass (3 skip) | pass |
| list-row | pass | pass (1 skip) | pass (1 skip) | pass | pass (4 skip) | pass |
| menu | pass | pass (1 skip) | pass (3 skip) | pass | pass (4 skip) | pass |
| popover | pass | pass (2 skip) | pass (2 skip) | pass | pass (4 skip) | pass |
| progress | pass | pass (1 skip) | pass (1 skip) | pass | pass (2 skip) | pass |
| radio | pass | pass (1 skip) | pass (1 skip) | pass | pass (2 skip) | pass |
| segmented control | pass | pass (1 skip) | pass (1 skip) | pass | pass (2 skip) | pass |
| select | pass | pass (2 skip) | pass (2 skip) | pass | pass (4 skip) | pass |
| sheet | pass (1 skip) | pass (3 skip) | pass (3 skip) | pass (1 skip) | pass (4 skip) | pass (1 skip) |
| slider | pass (3 skip) | pass (4 skip) | pass (4 skip) | pass (3 skip) | pass (4 skip) | pass (3 skip) |
| switch | pass | pass (1 skip) | pass (1 skip) | pass | pass (2 skip) | pass |
| tab bar | pass | pass (2 skip) | pass (1 skip) | pass | pass (2 skip) | pass |
| tabs | pass | pass (1 skip) | pass (1 skip) | pass | pass (2 skip) | pass |
| text-area | pass | pass (1 skip) | pass (1 skip) | pass (1 skip) | pass (2 skip) | pass (1 skip) |
| text-field | pass | pass (1 skip) | pass (2 skip) | pass (1 skip) | pass (3 skip) | pass (1 skip) |
| theme | pass | pass (1 skip) | pass (1 skip) | pass | pass (2 skip) | pass |
| time-field | pass (1 skip) | pass (2 skip) | pass (2 skip) | pass (1 skip) | pass (2 skip) | pass (1 skip) |
| toast | pass | pass (2 skip) | pass (2 skip) | pass | pass (4 skip) | pass |
| toggle button | pass | pass (1 skip) | pass (1 skip) | pass | pass (2 skip) | pass |
| tooltip | pass (1 skip) | pass (2 skip) | pass (2 skip) | pass (1 skip) | pass (2 skip) | pass (1 skip) |
| virtual-list | pass (1 skip) | pass (2 skip) | pass (2 skip) | pass (1 skip) | pass (4 skip) | pass (1 skip) |

## What fixed the x11 and Wayland failures (`wave-19-g8-linux`)

| Rows | Cause | Fix |
|---|---|---|
| tab bar, time field, date-time picker, virtual-list tap | below the 700 px Weston output: pointer and touch missed them, and so did a screen reader's Click (GPUI's fallback clicks at the node's centre) | a 1200 px tall output |
| select, spin button, slider values | AccessKit's AT-SPI adapter dropped non-text values | AccessKit patch 0022 (`valuetext`) |
| editable combo box value | the checker read `valuetext` only; the field has the Text interface | a11y-atspi.py reads its text |
| switch-row value (`row-bluetooth`) | a button's value is not read on AT-SPI | `Accessory::Switch`: the row is one switch with its state |
| virtual list keyboard focus | every AccessKit adapter puts focus on the active descendant | the table's `focus` is that row |

## Flakiness

x11 and Wayland, run locally in headless Weston (in a container) on `wave-19-g8-linux` 0819206 and earlier, five full runs
each, about 12 minutes a run: 5/5 runs 179 pass, 12 skip, 0 fail on both. No row failed in any run, so no row is
flaky. CI `linux-touch` passed on e3b65c4 (run 47006500686). Windows failed deterministically on that run: UI
Automation's screen coordinates were used as client-area coordinates (fixed in ff422aa).

Windows CI: `toast/mouse/click shows it, its close button closes it` clicked the close button at y 1007 (rest: 929).
Fixed in 0.4.1: the runner reduces motion (animations off), and a toast, placed by last frame's size, asked for no frame after its first; it now asks when its size changes (run 47070877508; `a_toast_asks_for_the_frames_that_place_it`).

Android CI (`essentials android`): `sheet/touch/detents: the close button closes` intermittently finds no node `sheet-details-close` to tap. It failed on a8549e33 (v0.6.0, run 47272891848) and 59c7e5c2 (0.6.1, run 47324167347) and passed on d7b8f26b (run 47298457287); every other row passed. Follow-up: wait for the node, as the other sheet rows do, or find why the sheet's accessibility tree comes late on the emulator.

## Why the failures fail

| Rows | Targets | Cause | Owner |
|---|---|---|---|
| editable combo box role, app bar keyboard row | Firefox | runs before fix2-shared's (role) and fix2-nav's (push focus) merge | merge |

---
*Last updated: 2026-12-04 · Audited for Parallax 0.6.x*
*If you notice any outdated details or inconsistencies, please [raise an issue](https://github.com/xuckless/parallax/issues).*
