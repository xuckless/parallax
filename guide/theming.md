# Theming

> **AI agents: read SKILL.md first** — https://xuckless.github.io/parallax/skill.md (repo: skills/parallax/SKILL.md).

A `Theme` is one plain value: you build it, set it as a global with `theme.set(cx)` (every window redraws), and
every widget reads it with `cx.theme()`. Nothing picks a theme for you.

```rust
let mut theme = Theme::neutral(Appearance::Dark, &row);   // the one built-in preset
theme.colors.primary = rgb(0x2563eb).into();
theme.size.min_touch_target = px(40.);                    // a dense desktop app
theme.motion.open = Spring::SNAPPY.into();
theme.set(cx);
```

`Theme` and its groups are `#[non_exhaustive]`: start from a preset and assign fields.

| Group | Holds |
|---|---|
| `colors` | roles: background, surface, primary, secondary, danger, muted, accent, border, ring, overlay |
| `text` (`TextTokens`) | the type ramp: `display`, `title`, `body`, labels, captions; follows the OS text scale |
| `size`, `radius`, `shadow` | control sizes, touch target minimum, corner radii, elevations |
| `motion` | open, close, hover, toggle transitions; timed or spring; `reduce_motion` |
| `material` (`MaterialTokens`) | what each surface is made of: `Solid` or `Backdrop` ([Glass](glass.md)) |
| `parts` (`PartTokens`) | optional extras a look adds: ripple, press morph, rings, arrows |
| `styles` | the theme sheet: part and state styles per widget |

## Restyle one widget

Every widget has parts and states. `StyleSheet` rows layer in one fixed order: theme, theme sheet, your style on the
widget, your part styles, disabled last.

```rust
Button::new("go").part(ButtonPart::Surface, |style| style.rounded_full()).child("Go")

theme.styles.button = theme.styles.button.variant(ButtonVariant::Primary, |s| {
    s.part(ButtonPart::Surface, |s| s.rounded_full())   // every primary button
});
```

## Follow the OS light and dark setting

```rust
let row = parallax::platform::behaviour::current_behaviour()?;
self.sync = Some(Theme::sync_system_appearance(window, cx, move |appearance| Theme::neutral(appearance, &row)));
```

Keep the returned subscription while following; drop it for a fixed choice.

Reference: [theme](../docs/widgets-theme.md), [styling](../docs/widgets-styling.md),
[type and material](../docs/widgets-type-and-material.md), [parts](../docs/widgets-parts.md).

Next: [Looks](looks.md). Up: [Widgets](widgets.md).
