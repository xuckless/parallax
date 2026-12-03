# Code ported from pixelmatch

pixelmatch ([mapbox/pixelmatch](https://github.com/mapbox/pixelmatch)) is ISC (`LICENSE` here); crates/shot-diff
ships it as `LICENSE-PIXELMATCH`. Copyright (c) 2025, Mapbox. Pinned tag: `v8.0.0`
(`bddb61314b2db3ad7e6f1ec57b38bf2dbae81184`). Every file that ports it gets one row, with what it left out (AGENTS.md
porting rules 3, 4, 10 and 11). Nothing here ships in a published crate (shot-diff is dev-only).

Sync rule: when pixelmatch tags a release, diff each row's source between the pinned tag and the new one and port the
fixes; its test rows move with it.

| pixelmatch path | Commit | Parallax path | Kind (port / oracle) | Dropped parts |
|---|---|---|---|---|
| `index.js` (`pixelmatch`, `antialiased`, `hasManySiblings`, the OKLab HyAB `colorDelta`, `brightnessDelta`, `drawPixel`, `drawGrayPixel`) | `bddb613` | `crates/shot-diff/src/pixelmatch.rs` | port (JavaScript → Rust) | `windowSize` (the windowed count), the input type checks (Rust's types), the direct-mapped OKLab cache (a speed-up holding global mutable state); the lookup tables are built per call |
| `test/test.js` (`diffTest` rows 1a/1b, 1a/1b default threshold, 1a/1a, 3a/3b, 7a/7b `diffColorAlt`; the one-pixel OKLab, near-black, #127, checkerboard and threshold-0 rows; the size errors) and `test/fixtures/{1,3,7}{a,b}.png` | `bddb613` | `crates/shot-diff/tests/rows.rs`, `crates/shot-diff/tests/fixtures/` | oracle (test rows) | the diff-image fixtures (the counts are compared, not the drawn diffs), the `windowSize` and ignore-mask fixture rows, the non-`Uint8Array` input rows |
