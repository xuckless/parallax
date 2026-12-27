# Theme files

Up: [widget theme](widgets-theme.md) · See also: [cargo parallax dev](cli-dev.md), [layout inspector](inspector.md)

`theme.toml` holds the theme tokens an app changes, as text ([theme_file.rs](../crates/widgets/src/theme_file.rs)). The app
reads it once and lays it over a preset:

```rust
let file = ThemeFile::parse(include_str!("../theme.toml"))?;      // Error::ThemeFile names the token that is wrong
let mut theme = Theme::neutral(appearance, &behaviour);
theme.apply_file(&file);
theme.set(cx);
```

Next to `parallax.toml`, it also changes the running app when it is saved, under [`cargo parallax dev`](cli-dev.md).

```toml
[colors]
primary = "#2563eb"             # "#rgb", "#rrggbb", with alpha "#rrggbbaa"

[radius]
md = 10                         # logical pixels

[size.controls.medium]          # small, medium, large
height = 40

[text.body]
size = 15
line_height = 1.5               # times the size

[motion]
tooltip_show_delay = 400        # milliseconds

[dark.colors]                   # light.… and dark.… hold in that appearance only, over the common ones
primary = "#60a5fa"
```

A name is the token's place in `Theme`; the control sizes have names for their index. Every one is a row of
`THEME_TOKENS`: `colors` (all), `radius`, `space`, `size` (controls, borders, the touch target, overlays, bars), `text` (each
role's `size` and `line_height`, `measure`, `paragraph_gap`) and the tooltip's times in `motion`. Another plain field
of `Theme` is one more row. Not in a file: materials, shadows, transitions and the theme sheet, which are code.

- **A token changes its own field and nothing derived from it**, as assigning the field does: `colors.primary` leaves
  `colors.primary_hover`, and a dialog's frosted ground is `material.surface`, made from the preset's colours.
- An unknown name, or a value of the wrong kind, is an error and none of the file applies.

---
*Last updated: 2026-12-26 · Audited for Parallax 0.10.x*
*If you notice any outdated details or inconsistencies, please [raise an issue](https://github.com/xuckless/parallax/issues).*
