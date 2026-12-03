# Known flaky CI jobs

CI failures that were runner, emulator or timing trouble rather than a product or check bug, kept so a rerun is a
decision with evidence, not a habit. A widget-check row that flakes goes in
[widgets-checks-results.md](widgets-checks-results.md#flakiness) instead. Owner rule (2026-12-03): an obviously flaky
test does not hold a release; it is fixed or taken out in a later pass. Add a row per new flake (job, symptom, the runs
it failed and passed in, follow-up); delete it once its follow-up lands.

| Job | Symptom | Failed in | Passed in (same code) | Follow-up |
|---|---|---|---|---|
| `gate5 ios` | cancelled by its own 18-minute job timeout while every check so far passed (`hello`'s build 9.6 min against 7.4 before, iPad boot 4 min) | 47054526547 (2587ab2) | 47048259285 (13.7 min), 47053521004 | timeout 30 min (essentials-ios 60), set from the slowest run plus margin: GitHub's macOS runners vary by about 50% |
| `essentials ios` | idb's companion never answered after a 9-minute first simulator boot: `Could not connect to localhost:10883` | 47053521004 (018d461, without the iOS lane's boot-first fix) | 47048259285 | none while the boot-first single-iPad design holds; reopen if it recurs on `wave-20-ios` or later |
| `native-ui ios` | `alert/os/UIAlertController: Delete answers 1`: `idb ui describe-all` timed out at 10 s, the first OS row's read right after the app opened ("The simulator's accessibility service did not answer within the query's 10.0s timeout"); the job's other four OS rows pass | 47124571529 (bf3f82de, and its rerun of the job) | 47148112571 (3130d4f6) | retry the read once on that idb timeout (later wave) |
| `tier <name>` | fails when any job in its tier failed or was cancelled, so it repeats one of the rows above | 47054526547, 47053521004 | | none: it is the summary |

## Known issues (product)

Rows that fail every run because of a product bug found by the check, released over by owner decision (2026-12-03).

| Target | Row | Evidence | Failed in | Follow-up |
|---|---|---|---|---|
