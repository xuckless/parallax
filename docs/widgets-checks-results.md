# Widget check results (Gate 8 evidence)

[widgets-checks.sh](../scripts/widgets-checks.sh) per target ([widgets-checks.md](widgets-checks.md)), branch
`wave-19-fix2-targets`, 2026-12-02. The chromium column is the merged `wave-19` (review-fix round, all six fix2 lanes) run of 2026-12-02: 191
rows, 182 pass, 9 skip, 0 fail; the android column is `wave-19-g8-android`'s run of 2026-12-02 (API 35 emulator): 191 rows,
106 pass, 85 skip (mouse: `input mouse` sends no button; screen reader: TalkBack by ear), 0 fail; the other columns are still `wave-19-fix2-targets`'s. A cell sums the widget's rows on that target: `pass` (skips: steps the target
cannot drive), `FAIL failed/total`. Local runs: web in headless Chromium and Playwright Firefox, x11 in headless
Weston (in a container) with Xwayland, Android on an API 35 emulator.
Wayland, Windows and iOS come from CI (open items below). x11 text-field/text-area rows ran before AT-SPI's
SetValue rows became skips. The merged Firefox run did not start without an X display (headless Firefox's WebGL
needs GLX: `FEATURE_FAILURE_WEBGL_EXHAUSTED_DRIVERS`); CI's `gate5-web` runs it.

| Widget | chromium | firefox | firefox-touch | x11 | android |
|---|---|---|---|---|---|
| nodes/tab-buttons | pass | pass | pass | pass | pass |
| nodes/tab-controls | pass | pass | pass | FAIL 1/1 | pass |
| nodes/tab-dates | pass | pass | pass | FAIL 1/1 | pass |
| nodes/tab-feedback | pass | pass | pass | pass | pass |
| nodes/tab-lists | pass | pass | pass | FAIL 1/1 | pass |
| nodes/tab-navigation | pass | pass | pass | pass | pass |
| nodes/tab-overlays | pass | pass | pass | pass | pass |
| nodes/tab-select | pass | FAIL 1/1 | FAIL 1/1 | FAIL 1/1 | pass |
| nodes/tab-text-field | pass | pass | pass | pass | pass |
| app bar | pass | FAIL 1/5 | FAIL 1/5 | FAIL 1/5 | pass (3 skip) |
| badge | pass | pass (1 skip) | pass (1 skip) | pass | pass (2 skip) |
| button | pass | pass (1 skip) | pass (1 skip) | pass | pass (2 skip) |
| calendar | pass | pass (1 skip) | pass (2 skip) | FAIL 1/8 | pass (3 skip) |
| card | pass | pass (1 skip) | pass (1 skip) | pass | pass (2 skip) |
| checkbox | pass | pass (1 skip) | pass (2 skip) | pass | pass (3 skip) |
| combobox | pass | pass (2 skip) | pass (2 skip) | FAIL 1/6 | pass (3 skip) |
| date-picker | pass | pass (1 skip) | pass (2 skip) | FAIL 1/6 | pass (3 skip) |
| date-picker-typed | pass (1 skip) | pass (2 skip) | pass (2 skip) | FAIL 3/4 | pass (2 skip) |
| date-time-picker | pass (1 skip) | pass (2 skip) | pass (2 skip) | FAIL 2/4 | pass (2 skip) |
| dialog | pass | pass (1 skip) | pass (2 skip) | pass | pass (3 skip) |
| list-row | pass | pass (1 skip) | pass (1 skip) | pass | pass (4 skip) |
| menu | pass | pass (1 skip) | pass (3 skip) | pass | pass (4 skip) |
| popover | pass | pass (2 skip) | pass (2 skip) | pass | pass (4 skip) |
| progress | pass | pass (1 skip) | pass (1 skip) | pass | pass (2 skip) |
| radio | pass | pass (1 skip) | pass (1 skip) | pass | pass (2 skip) |
| segmented control | pass | pass (1 skip) | pass (1 skip) | pass | pass (2 skip) |
| select | pass | pass (2 skip) | pass (2 skip) | FAIL 7/9 | pass (4 skip) |
| sheet | pass (1 skip) | pass (3 skip) | pass (3 skip) | pass (1 skip) | pass (4 skip) |
| slider | pass (3 skip) | pass (4 skip) | pass (4 skip) | pass (3 skip) | pass (4 skip) |
| switch | pass | pass (1 skip) | pass (1 skip) | pass | pass (2 skip) |
| tab bar | pass | pass (2 skip) | pass (1 skip) | FAIL 3/5 | pass (2 skip) |
| tabs | pass | pass (1 skip) | pass (1 skip) | pass | pass (2 skip) |
| text-area | pass | pass (1 skip) | pass (1 skip) | FAIL 1/4 | pass (2 skip) |
| text-field | pass | pass (1 skip) | pass (2 skip) | FAIL 2/8 | pass (3 skip) |
| theme | pass | pass (1 skip) | pass (1 skip) | pass | pass (2 skip) |
| time-field | pass (1 skip) | pass (2 skip) | pass (2 skip) | FAIL 3/4 | pass (2 skip) |
| toast | pass | pass (2 skip) | pass (2 skip) | pass | pass (4 skip) |
| toggle button | pass | pass (1 skip) | pass (1 skip) | pass | pass (2 skip) |
| tooltip | pass (1 skip) | pass (2 skip) | pass (2 skip) | pass (1 skip) | pass (2 skip) |
| virtual-list | pass (1 skip) | pass (2 skip) | pass (2 skip) | FAIL 4/10 | pass (4 skip) |

## Why the failures fail

| Rows | Targets | Cause | Owner |
|---|---|---|---|
| editable combo box role, app bar keyboard row | Firefox, x11 | runs before fix2-shared's (role) and fix2-nav's (push focus) merge | merge |
| slider, spin button, select and switch-row values | x11 | AccessKit's AT-SPI adapter exposes no string value for a node that is not text (no value text, no Text): Orca does not hear "Cherry" or "2 of 10" | AccessKit patch |
| virtual list keyboard focus | x11 | AT-SPI reports the active row as focused (AccessKit gives the platform focus to the active descendant), the table GPUI's focus (the list); the checker now accepts a focused node inside the focus row's (passes on Android), x11 not re-run | checker |
| date picker Enter-Right-Enter, date-time sheet, time field, typed date | x11 | not diagnosed | dates |
| tab bar touch, virtual-list tap | x11 | not diagnosed | nav, lists |
