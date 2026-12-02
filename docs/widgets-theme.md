# Widget theme

`parallax_widgets::Theme` ([theme.rs](../crates/widgets/src/theme.rs), tokens in
[theme_tokens.rs](../crates/widgets/src/theme_tokens.rs)) is one plain value: the app builds it, sets it as a GPUI
global with `theme.set(cx)` (which redraws every window), and every widget reads it with `cx.theme()`. Reading it before
`set` panics like any GPUI global; `Theme::try_global(cx)` returns `Error::NoTheme` instead. Overview:
[widgets.md](widgets.md).

| Group | Type | Holds |
|---|---|---|
| `appearance` | `Appearance` | `Light` or `Dark` |
| `colors` | `ColorTokens` | Roles: background/foreground, surface (popovers, menus, dialogs), primary, secondary, danger (each with foreground, hover, active), muted, accent, border, input, ring (focus), overlay (scrim), selection, shadow |
| `size` | `SizeTokens` | `controls` (small, medium, large: height, padding, gap, font size), `min_touch_target`, border and focus ring widths, overlay offset, margin and padding, `toggles` (check box and radio box, mark, switch track, slider track and thumb), a list's max height |
| `radius` | `RadiusTokens` | `sm`, `md`, `lg`, `full` |
| `shadow` | `ShadowTokens` | `sm`, `md`, `lg` elevations |
| `motion` | `MotionTokens` | `open`, `close`, `hover`, `toggle` (a switch's or slider's thumb) as `parallax_motion::Transition`s (timed or spring), `reduce_motion`; tooltip timing (`tooltip_show_delay`, `tooltip_grace_period`, `tooltip_touch_duration`) |
| `material` | `MaterialTokens` | `surface` and `scrim` as `Material::Solid(tint)`; Phase 10 adds OS materials as new variants |

## The neutral preset

`Theme::neutral(appearance, &behaviour)` is the one built-in preset: gpui-base's light and dark palettes
(`ColorTokens::NEUTRAL_LIGHT` / `NEUTRAL_DARK`), its radii and elevations, short timed fades. Nothing picks it for
the app: no `Default`, no platform guess. Its `min_touch_target` is the platform behaviour row's
([behaviour.md](behaviour.md)): Material's 48 on Android, Linux and Windows, Cupertino's 44 on iOS, 36 on macOS; the
web takes its host OS's row. Pass `parallax_platform::behaviour::current_behaviour()?` for this target, or any row to
preview another.

Change anything by editing the value:

```rust
let mut theme = Theme::neutral(Appearance::Dark, &row);
theme.colors.primary = gpui::rgb(0x2563eb).into();
theme.size.min_touch_target = gpui::px(40.);           // a dense desktop app
theme.motion.open = Spring::SNAPPY.into();
theme.set(cx);
```

## Reduce motion

Widgets animate with `parallax_motion::Motion` values made with `theme.motion.reduce_motion` (default `System`:
follow the OS through `App::reduce_motion`). Their kind is `MotionKind::Motion`, whose row in parallax-motion's
reduce-motion table is `Reduced::Jump` ([motion-values.md](motion-values.md#reduce-motion)): a popover opens and
closes, and a button's hover colour changes, in one frame. `Always` and `Never` override the OS for every widget.

## Adding a token

Add the field to its group in `theme_tokens.rs` with a doc comment saying who reads it, give it a value in the neutral
preset (both palettes for a colour), and read it in the widget. A new palette is a `ColorTokens` const and a row in
`Theme::neutral`'s appearance table. Tests: `cargo test -p parallax-widgets theme`.
