# Code ported from Playwright

Playwright ([microsoft/playwright](https://github.com/microsoft/playwright)) is Apache-2.0 (`LICENSE` here); Copyright
(c) Microsoft Corporation. Pinned commit: `031ea3ec9c405e52849267055b08b612bc456483`. Appium's Windows driver (the
owner's source for the widget checks' drivers, [third_party/appium/PORTED.md](../appium/PORTED.md)) clicks without
waiting for an element to stop moving, so that one check comes from Playwright's actionability checks. Every file that
ports it gets one row, with what it left out (AGENTS.md porting rules 3, 4, 10 and 11). Nothing here ships in a
published crate.

Sync rule: when Playwright moves, diff each row's source between the pinned commit and the new one and port the fixes.

| Playwright path | Commit | Parallax path | Kind (port / oracle) | Dropped parts |
|---|---|---|---|---|
| `packages/injected/src/injectedScript.ts` (`_checkElementIsStable`) | `031ea3e` | `scripts/widgets-checks.py` (`Run.actionable`) | port (TypeScript → Python) | animation frames (a read is one screen-reader dump, every 0.5 s), `stableRafCount` (always one equal read), WebKit's short-frame skip, the other actionability checks (visible, enabled, receives events) |
| `packages/playwright-core/src/server/dom.ts` (`_retryAction`: retry until the action's timeout) | `031ea3e` | `scripts/widgets-checks.py` (`Run.actionable`, `FIND_SECONDS` per backend) | port (TypeScript → Python) | `waitTime`'s growing waits (reads stay 0.5 s apart, at least a frame), the scroll-alignment cycling, the other retried errors |
| `packages/playwright-core/src/server/page.ts` (`Page.expectScreenshot` step 2: screenshots until two consecutive ones match, `pollIntervals` then 1000 ms; a failed screenshot retried) | `031ea3e` | `crates/shot-diff/src/stable.rs` (`Capture`) | port (TypeScript → Rust, an explicit state enum) | the expectation (step 1) and `isNot` paths, `rafrafScreenshot`'s two animation frames (a capture is one OS screenshot), the overall timeout (a cap of five tries, the Gate 10 plan's rule), progress logs |
| `packages/utils/comparators.ts` (`compareImages`: pixelmatch at `threshold`, `maxDiffPixels` and `maxDiffPixelRatio`, the smaller limit winning) | `031ea3e` | `crates/shot-diff/src/stable.rs` (`Comparator`) | port (TypeScript → Rust) | the `ssim-cie94` comparator, padding images of different sizes (a size change is a mismatch), JPEG and WebP, the diff image (shot-diff's `compare --diff` draws it) |
| `packages/playwright-core/src/server/input.ts` (`Mouse.click`: move, down with the button, the delay, up) | `031ea3e` | `scripts/widgets-web.mjs` (`right-click`) | oracle (called through `page.mouse.click` with `button: "right"`) | `clickCount`, `steps`. Not available: a touch hold (Playwright's `Touchscreen` only taps), so `hold` is CDP's `Input.dispatchTouchEvent` held, Chromium only |
| `packages/playwright-core/src/server/frames.ts` (`rafrafTimeout`: a page evaluation that resolves after two animation frames) | `031ea3e` | `scripts/widgets-web.mjs` (`drawn`, after each `click` and `tap`) | port (TypeScript → JavaScript) | the `timeout` raced beside it (the wait is the frames alone), the utility world (it runs in the page's), `progress` |
