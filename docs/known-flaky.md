# Known flaky CI jobs

CI failures that were runner, emulator or timing trouble rather than a product or check bug, kept so a rerun is a
decision with evidence, not a habit. A widget-check row that flakes goes in
[widgets-checks-results.md](widgets-checks-results.md#flakiness) instead. Owner rule (2026-12-03): an obviously flaky
test does not hold a release; it is fixed or taken out in a later pass. Add a row per new flake (job, symptom, the runs
it failed and passed in, follow-up); delete it once its follow-up lands.

| Job | Symptom | Failed in | Passed in (same code) | Follow-up |
|---|---|---|---|---|
| `gate5 ios` | cancelled by its own 18-minute job timeout while every check so far passed (`hello`'s build 9.6 min against 7.4 before, iPad boot 4 min) | 47054526547 (2587ab2) | 47048259285 (13.7 min), 47053521004 | timeout 30 min (essentials-ios 60), set from the slowest run plus margin: GitHub's macOS runners vary by about 50% |
| `android-smoke` | the emulator dropped off mid-run: `adb: device offline`, then `FAIL: tap the box again: command failed: tap_colour ef4444` | 47053521004 (018d461) | 47054526547 (2587ab2, contains 018d461) | retry the step once when adb reports the device offline |
| `essentials ios` | idb's companion never answered after a 9-minute first simulator boot: `Could not connect to localhost:10883` | 47053521004 (018d461, without the iOS lane's boot-first fix) | 47048259285 | none while the boot-first single-iPad design holds; reopen if it recurs on `wave-20-ios` or later |
| `essentials android`, `essentials ios` | `sheet/touch/detents: the close button closes`: `tap: sheet-details-close never stood still in 10 s: bounds None, then [923, 243, 126, 127]` (iOS: `[780, 769, 44, 44]`). The pointer-step stable check (018d461) needs two equal reads, and a uiautomator or idb read takes seconds, so 10 s fits about two reads while the sheet opens; the sheet's other touch and keyboard rows pass | 47054526547 (2587ab2), both targets | the same row before the stable check (iOS 47048259285; wave-19 g8-android, 2026-12-02) | a per-backend `FIND_SECONDS`, or one node read per poll on idb and uiautomator |
| `essentials ios` | `time-field/touch/tap AM/PM twice`: `time-field-period missing`; the runner's iPad sometimes shows the software keyboard after the first tap (it varies per run), which takes the second tap. The time field's keyboard row passes | 47054526547 | 47048259285 (skipped there; off the skip list since 9a940fe) | skip it on the iPad again, or port WebDriverAgent's keyboard dismiss |
| `essentials ios`, `essentials android` (any target) | the failed-row dump artifact is not uploaded: `The path for one of the files in artifact is not valid: …sheet-touch-detents: the close button closes.json. Contains the following character: Colon :` | 47054526547 | | filesystem-safe dump names (no `:`) |
| `tier <name>` | fails when any job in its tier failed or was cancelled, so it repeats one of the rows above | 47054526547, 47053521004 | | none: it is the summary |

## Known issues (product)

Rows that fail every run because of a product bug found by the check, released over by owner decision (2026-12-03).

| Target | Row | Evidence | Failed in | Follow-up |
|---|---|---|---|---|
| Windows (`essentials windows`) | `toast/mouse/click shows it, its close button closes it`: `toast-saved present` | after the mouse click on Show, the toast's close button sat at y 1007 (its slide-in start) on two UI Automation reads at least 0.5 s apart, so its enter motion had not started; after the row it rests at y 929. The tap and keyboard rows show the same toast and pass | 47038141723, 47049557022, 47053521004, 47054526547 | Windows frame scheduling after a mouse press (animation start stalls): fix in 0.4.1 |
