# Gate 7 check

Gate 7 ([ROADMAP.md](../ROADMAP.md), Phase 7): the motion library. It opens the v0.3.x line (0.3.0). Checked
2026-12-02 on `wave-18` (`4c988dc`, fork `0.3.15-parallax.0.zed.20261128.5.gec7624f`, patches 0096–0101).

**Gate 7: automated part PASS.** The owner's runs by eye and by hand were part of the gate but never recorded (not run; the builds prepared on pixl-mac were deleted on 2026-12-09 and would be prepared fresh). CI: dispatch [46820216131](https://github.com/xuckless/parallax/actions/runs/46820216131) on
`4c988dc`, all 18 jobs green.

## Criteria

| Criterion | Evidence | Verdict |
|---|---|---|
| Ported curve and tween tables pass | `curves::tests` (18 tests: `curves_test.dart`, `tween_test.dart`, `TweenSequence` cases of `animations_test.dart`, plus endpoint, bounds and continuity rows over every curve), ledger rows in [PORTED.md](../third_party/flutter/PORTED.md) ([motion-curves.md](motion-curves.md)) | pass |
| Controller and simulation tables pass | `motion::controller_tests` (`animation_controller_test.dart` rows), `motion::curved` (`CurvedAnimation`), `motion::spring` (Reanimated `withSpring`), `motion::decay` (`withDecay` on Flutter's friction), `motion::value` (retarget keeps velocity); GPUI's spring, friction and velocity rows in [patch-test.sh](../scripts/patch-test.sh) (CI `patch tests`) ([motion-values.md](motion-values.md)) | pass |
| Navigator tables pass | `navigator::tests` (25 tests: `navigator_test.dart`, `routes_test.dart`, `pop_scope_test.dart`, `cupertino/route_test.dart` rows; back key, mouse back button, back action, edge drag, platform back flag) ([motion-navigator.md](motion-navigator.md)) | pass |
| Chains, implicit, hero tables pass | `chain::tests` (flutter_animate 4.5.2 effect tests, Reanimated 4.8 preset rows), `implicit::tests` (`implicit_animations_test.dart`, `animated_size_test.dart`), `hero::tests` and `hero::arc` (`heroes_test.dart`, `arc_test.dart`); ledgers in [flutter_animate](../third_party/flutter_animate/PORTED.md), [reanimated](../third_party/reanimated/PORTED.md). `cargo test -p parallax-motion`: 129 tests, all pass | pass |
| The motion demo runs on every target with no frames while idle | [motion-idle-check.sh](../scripts/motion-idle-check.sh) in run 46820216131, frames while idle (frames before): Wayland 0 (103) and 0 `wl_surface` commits, X11 0 (120), macOS 0 (4), Windows 0 (2), iOS simulator 0 (225), Android API 35 0 (3), web 0 GPUI frames and 0 rAF callbacks (136 before) ([motion-idle-check.md](motion-idle-check.md)) | pass |
| Page transitions and back work on every target | Per-platform rows: `transitions::tests` (`page_transitions_theme_test.dart`, `predictive_back_page_transitions_builder_test.dart`), `transition_rows` (Cupertino geometry, durations, claimed back starts), `transition_shell` (every transition ends with no frames, input blocking, RTL edge drag). Android: on an API 35 emulator (2026-12-02) a back swipe from the left edge popped the page, a swipe dragged back and released at the edge was cancelled (no pop), the back key popped, and back on the first page left to the launcher; `predictive_back` rows and `java-tests` (`ParallaxActivityTest`, `PlatformPluginTest`). Web: `web-back-check.mjs` in `gate5 web` (back pops, reload, exit then push: PASS) and `browser_history` rows (patch 0101). Desktop: back key, mouse back button and back action rows on GPUI's test platform. iOS: upstream's iOS platform's (`gpui_ios` then, `gpui_platform_ios` now) edge-pan recognizer sends `BackGestureEvent`s, which `navigator::tests::back_gesture_transitions` drives on the test platform; the swipe on the simulator or iPad by hand: dropped | pass |
| Reduce motion is obeyed | One table, `motion::reduce::tests::resolve_table`; jumps or runs faster per kind: `motion::value`, `motion::element` (no frames requested), `chain::tests::reduced_motion_jumps_to_the_end`, `implicit::tests::reduced_motion_*`, `hero::tests::reduce_motion_flies_no_hero`, `navigator::tests::reduce_motion_runs_transitions_at_five_percent`, `transition_shell::reduce_motion_ends_every_push_within_two_frames`. The OS setting reaches `App::reduce_motion` on every target since patches 0039–0043 | pass |
| CI green on six targets | 18/18 jobs green in run 46820216131 | pass |
| Owner's runs | the demo's screens by eye, back gestures on iOS, Android and Sidecar, the browser's back button, Escape | not run |

## Also checked locally

`cargo test -p parallax-motion`, apply-patches + fork-crates (26 crates at revision 5), the Android back run above.

## Known limit, not Phase 7

[android-native-view-checks.sh](../scripts/android-native-view-checks.sh)'s `control` moving-slot row fails on the
API 33 emulator (4 of 12 frames with a gap) on 0.2.0 as on `wave-18`, so it predates Phase 7
([native-view-android-checks.md](native-view-android-checks.md#results-2026-11-28)).

**Verdict:** every automated criterion passes. 0.3.0 shipped with the owner's runs recorded as owed; they were not run.

---
*Last updated: 2026-12-09 · Audited for Parallax 0.7.x*
*If you notice any outdated details or inconsistencies, please [raise an issue](https://github.com/xuckless/parallax/issues).*
