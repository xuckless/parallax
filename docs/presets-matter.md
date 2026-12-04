# Matter look

`Look::Matter` ([matter.rs](../plugins/presets/src/matter.rs)) is the look of the newest shipping Android design
language, Material 3 Expressive, as theme data over [parallax-widgets](widgets.md); [presets.md](presets.md) says how
looks plug in. Everything is solid (M3 has no glass); the code, enum and `--look matter` keep the short name.

## Where each value comes from

| Piece | Source | Where |
|---|---|---|
| Colour scheme | HCT tonal palettes from a seed: `material-colors` 0.5 (material-color-utilities' Rust port, MIT OR Apache-2.0), TonalSpot, spec 2021 | [colors.rs](../plugins/presets/src/matter/colors.rs) |
| Seed | baseline `#6750A4`; with live colours (`Look::theme_dynamic`) the OS accent (`system_accent1`, API 31+) and its contrast level | `build` in matter.rs |
| Role map | one table: scheme role → `ColorTokens` (surface, container, outline, inverse); hover .08 and press .10 as state layers blended into solid colours | `colors::tokens` |
| Type ramp | Compose `TypeScaleTokens` (sizes, line heights, weights) | `text` |
| Font | Roboto, then Roboto Flex, then `sans-serif`. Roboto Flex (OFL) is a ~1.7 MB variable font, so it is named, not bundled | `text` |
| Sizes, shapes | Compose `SwitchTokens` (52 x 32, thumb 16 / 24 / 28), `SliderTokens` (track 16, handle 4 x 44, stop 4), `ShapeTokens` (4, 12, 28, full), Expressive button heights 32 / 40 / 56 | `sizes`, [sheets.rs](../plugins/presets/src/matter/sheets.rs) |
| Parts | S6's `PartTokens`: ripple, state layers, press morph, switch thumb sizes and icon, check draw-in, track gap, stops and value label, floating label with notch, menus opening from their anchor, 3 px focus ring offset 2 | `parts` |
| Motion | Compose `MotionScheme.expressive()`: spatial fast 0.6 / 800, default 0.8 / 380; effects 1.0 / 3800, 1.0 / 1600 (damping ratio / stiffness, `Spring::from_ratio_stiffness`) | `motion` |

Ledger rows: [third_party/androidx/PORTED.md](../third_party/androidx/PORTED.md). Sources fetched and read at that commit: Compose's token files only. Flutter `_TokenDefaultsM3`, material-web and
React Native Paper were not read in this pass (their state values stay unported); every size no fetched token gives is
listed under "Measure".

## Measure (end phase, from the reference Compose app)

Button heights, paddings and gaps, text field height, menu item height, app bar heights, the indicator pill, dialog width, pressed corner radius per button size, the check mark's size, the switch thumb's inset, menu start scale, the
slider gap versus the progress bar's (one `track.gap` today), the scrolled-under app-bar tint, and the dialog and
menu paddings. Each is a constant with a `// measure:` comment.

## Needs from widgets

A separate progress-bar gap token; a non-square slider thumb size in `ToggleMetrics` (a sheet row sets 4 x 44 now); a
"Large"-size button label role; wavy progress (LATER).

## Tests

`matter::tests` ([tests.rs](../plugins/presets/src/matter/tests.rs)): WCAG AA ratios of text on its surface in both
appearances, high contrast raising the pairs, light and dark differing, the seed's hue kept and an accent reseeding,
every widget having a sheet row, the part and size rows.
