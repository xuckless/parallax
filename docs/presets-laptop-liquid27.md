# The laptop-liquid27 look (macOS 27)

[laptop_liquid27.rs](../plugins/presets/src/laptop_liquid27.rs): `Look::LaptopLiquid27`, a [`Theme`](widgets.md) as data
(parity section 9.3). Values come from [macos_ui](https://github.com/macosui/macos_ui) (MIT, [ledger](../third_party/macos-ui/PORTED.md)),
the OS colour names already ported in [system-colors.md](system-colors.md), and the owner's glass row; anything with
no source is a `// measure:` constant for the end phase.

## What it sets

| Group | Value |
|---|---|
| Colours | `PALETTES`: one table per appearance. The accent fill, red and secondary text are the nearest values that pass WCAG AA (4.5:1) under their labels; the live accent is the app's (`SystemColors::accent`) |
| Font | the system UI font (`.SystemUIFont`), then Helvetica Neue, Helvetica, Arial. Sizes: macos_ui's ramp (13 body and label, 11 small, 15 large, 26 display) |
| Sizes | small 20, regular 22, large 28 (heights: measure); switch 32 × 18 / 38 × 22; checkbox 14; slider track 4, thumb 20; alert 260 wide |
| Corners | `CornerShape::Continuous` through `round()`; switches, thumbs and bars stay capsules |
| Materials | glass (the owner's macOS row: bezel 8, frost 22, milk 0.28, saturation 1.5) on bar, menu, popover, sheet and dialog; tooltip, scrim and control thumbs solid |
| Parts | focus ring 3 px outside, animated; popover arrow 10; stepper on date and time fields |
| Motion | 300 ms toggle, 1 s tooltip wait, menus fade |

## The sidebar and the window backdrop

The sidebar is the OS's blur, not our shader. Open the window with
`WindowBackgroundAppearance::Blurred` (`WindowOptions::window_background`); `material.sidebar` is a 72 % tint of the
background, so the OS blur shows through. An app that keeps an opaque window sets
`theme.material.sidebar = Material::Solid(theme.colors.background)`.

## Tests and checks

`cargo test -p parallax-presets laptop_liquid27`: text contrast per appearance, light against dark, the glass roles,
the sheet's rows. Gallery shots (`--look laptop-liquid27`, [presets-checks.md](presets-checks.md)) run in the end phase.
