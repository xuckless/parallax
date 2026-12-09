# Code ported from Capsize

Capsize ([seek-oss/capsize](https://github.com/seek-oss/capsize)) is MIT (see `LICENSE` here); `parallax-widgets`
ships it as `LICENSE-CAPSIZE`. Every file that ports its code or values gets one row, with what it left out (AGENTS.md
porting rules 3, 4, 10 and 11 apply as for Flutter). Pinned: `master` @ `beb400beab5296353da32c4676466355184ab22b`
(the last commit touching `precomputeValues.ts`). When it moves, diff the row's file and port the changes.

| Capsize path | Commit | Parallax path | Kind (port / oracle) | Dropped parts |
|---|---|---|---|---|
| `packages/core/src/precomputeValues.ts` (`capHeightTrim`, `baselineTrim`, `allowForLineHeight`) | `beb400be` | `crates/widgets/src/capsize.rs` (`cap_trim`), used by `Text::cap_trimmed` (`typography.rs`); the shared first baseline (`first_baseline`) it feeds is Parallax's, used by the elastic field and select (`text_field/elastic.rs` `value_shift`) | port (maths) | `normaliseOptions` (the cap-height and x-height sizing modes: Parallax sizes by font size), the CSS output (em strings, `::before` / `::after` pseudo-elements: GPUI takes negative margins), `round`. Changed: px instead of em, the trims unsigned, `lineGap` fixed at 0 because GPUI's line box centres ascent + descent with no line gap |
