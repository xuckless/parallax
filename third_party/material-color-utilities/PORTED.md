# Code ported from material-color-utilities

material-color-utilities ([material-foundation/material-color-utilities](https://github.com/material-foundation/material-color-utilities))
is Apache-2.0 (see `LICENSE` here, the same text as the crate's own `LICENSE`). Every file that ports or adapts its code
gets one row, with what it left out (AGENTS.md porting rules 3, 4, 10 and 11 apply as for Flutter). Pinned commit:
`fac5217ed82f8e9674d4b23e590afd33862fcd2b`. When it moves, diff each row's file between the pinned commit and the new
one and port the changes.

| Path | Commit | Parallax path | Kind (port / oracle) | Dropped parts |
|---|---|---|---|---|
| `typescript/utils/color_utils.ts` (`yFromLstar`, `lstarFromY`, `labF`, `labInvf`) | `fac5217` | `crates/widgets/src/surface.rs` | port (TypeScript → Rust) | everything else (ARGB, XYZ, Lab conversions): tone is read from the WCAG luminance the crate already computes |
| `typescript/contrast/contrast.ts` (`ratioOfYs`, `lighter`, `darker`) | `fac5217` | `crates/widgets/src/surface.rs` | port (TypeScript → Rust) | `ratioOfTones`, the `*Unsafe` variants. Changed: `-1` for "cannot reach the ratio" is `None` |
| `typescript/dynamiccolor/color_spec_2021.ts` (`surface`, `surfaceContainerLow`…`High` tones) | `fac5217` | `crates/widgets/src/surface.rs` (`MATERIAL3_LIGHT`, `MATERIAL3_DARK`) | port (values) | `ContrastCurve` (the standard-contrast column only), `surfaceContainerLowest` and `Highest`, HCT (a role keeps its HSL hue and saturation while its tone moves), the 2025 and 2026 specs |
