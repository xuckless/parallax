# Gate 6 check

Gate 6 ([ROADMAP.md](../ROADMAP.md), Phase 6): GPUI's accessibility tree reaches screen readers on every target. It
opens the v0.2.x line (0.2.0). Checked 2026-11-29 on `wave-17` (`16269d8`, fork
`0.3.15-parallax.0.zed.20261128.3.gec7624f`, patches 0073–0095, AccessKit fork patches 0001–0016).

**Gate 6: automated part PASS.** The owner's screen-reader runs were part of the gate but never recorded (not run; the builds prepared on pixl-mac were deleted on 2026-12-09 and would be prepared fresh). CI: dispatch [46243879625](https://github.com/xuckless/parallax/actions/runs/46243879625) on `16269d8`, all 18 jobs green.

## Criteria

| Criterion | Evidence | Verdict |
|---|---|---|
| Tree dumps match the expected tables on every target | Android: `hello.tsv`, `hello-a11y.tsv`, `native-view-graft.tsv` match on `parallax_talkback_35` with TalkBack on; CI's `android-smoke` matches `hello-a11y.tsv` without it ([android-a11y-checks.md](android-a11y-checks.md)). iOS: [ios-a11y-checks.sh](../scripts/ios-a11y-checks.sh), every node of [expected.json](../examples/hello/a11y/expected.json) and the list's rows (`gate5 ios`). Web: [web-a11y-checks.mjs](../scripts/web-a11y-checks.mjs) on hello at DPR 1 and 2 (`gate5 web`). Linux: `a11y-checks.sh wayland` and `x11`, every `atspi/` table (`linux-touch`). Windows: `a11y-checks.sh windows`, every `uia/` table (`windows-touch`). macOS: no `ax/` table yet: the AX dump needs Accessibility access ssh lacks ([desktop-a11y.md](desktop-a11y.md#macos-owner-check)) | pass; macOS owed |
| Actions change state | Android: `activate Accessibility`, `Sign in` (next dump reads "Signed in"), `Tap me` in the stitched WebView; iOS: taps on increment, check box, switch read back; web: Click, check box, slider, text field typing reach GPUI; AT-SPI and UIA: toggle, reset, counter by click and by `set-value` (patch 0092), focus; host: `simulate_a11y_action` rows in core and `text_field_a11y::tests` | pass |
| Live regions raise events | `heard "Count: 1"` (AT-SPI `object:announcement`) on Wayland and X11; `announce::tests` (patch 0074); Android's "AccessKit #795: live region text changed" row; web live-region rows in `tests/semantics.rs`. Windows' UIA listener hears no `LiveRegionChanged` on CI yet ([a11y-checks.md](a11y-checks.md#limits)), iOS's and macOS's announcements have no automated listener: Narrator and VoiceOver hearing them is the owner's | pass; Windows, Apple owed |
| Native views reachable in reading order or by graft | Android: the WebView read in its placeholder's place and the surface's graft (`native-view-graft.tsv`), touch exploration into the View; a stitch under the adapter's borrow (uiautomator dumps without TalkBack, three in a row) logs no panic. Web: `web-a11y-checks.mjs native-view` at DPR 1 and 2 (`aria-owns`). Wayland: `native-view-graft` and `-signed-in` tables. Host: `native_view::a11y::tests` (through `accesskit_consumer`), `a_grafted_password_reaches_the_adapter_masked`. macOS `NSView` in place and Windows providers: host and fork-crate rows; their screen-reader runs are the owner's | pass; desktop readers owed |
| Flutter oracle rows pass | Android: `a11y::oracle` (`AccessibilityBridgeTest` rows, [android-a11y-oracle.md](android-a11y-oracle.md)), `cargo test --workspace`. iOS: 35 `SemanticsObjectTest` rows in `flutter_oracle.rs`, 111 parallax-ios tests on the simulator ([ios-a11y-oracle.md](ios-a11y-oracle.md)). Web: semantics and text-field rows in headless Chrome (`tests/semantics.rs`). Core: [patch-test.sh](../scripts/patch-test.sh), 590 GPUI lib tests | pass |
| CI green on six targets | `linux`, `windows`, `macos`, `ios`, `android`, `wasm` build rows plus the gate5, touch, patch and Java jobs: 18/18 green in run 46243879625 | pass |
| Owner's screen-reader runs | VoiceOver iPad/Mac, TalkBack, Orca, Narrator/NVDA, Safari/Chrome readers | not run |

## Also checked locally

`cargo fmt`, clippy (host, `aarch64-linux-android`, wasm), `cargo test --workspace`, `scripts/patch-test.sh`,
apply-patches + fork-crates (26 crates), `publish-fork.sh --dry-run`, `sync-fork.sh --no-push` (91 patches onto Zed
`ec7624f`), `android-smoke.sh` (all 11 steps), and on pixl-mac clippy, the iOS checks and parallax-ios's tests.

## Known flake, fixed

`ios-a11y-checks.sh`'s first read right after launch could find no frontmost application (idb: "retry the read") or
only the application element: once on pixl-mac, twice in `gate5 ios` on `ce4f5b2` (run 46241350497) and once on
`wave-17-fix-apple`. The script now retries each read for up to 20 s ([ios-a11y-checks.md](ios-a11y-checks.md)).

**Verdict:** every automated criterion passes; 0.2.0 shipped with the owner's runs recorded as owed; they were not run.

---
*Last updated: 2026-12-09 · Audited for Parallax 0.7.x*
*If you notice any outdated details or inconsistencies, please [raise an issue](https://github.com/xuckless/parallax/issues).*
