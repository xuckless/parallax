# Widget theme

`parallax::widgets::Theme` ([theme.rs](../crates/widgets/src/theme.rs), [theme_tokens.rs](../crates/widgets/src/theme_tokens.rs))
is one plain value: the app sets it as a GPUI global with `theme.set(cx)` (redrawing every window), every widget reads
`cx.theme()`; before `set` that panics, `Theme::try_global(cx)` returns `Error::NoTheme`. Overview: [widgets.md](widgets.md).

| Group | Type | Holds |
|---|---|---|
| `appearance` | `Appearance` | `Light` or `Dark` |
| `colors` | `ColorTokens` | Roles: background/foreground, surface (popovers, menus, dialogs), primary, secondary, danger (each with foreground, hover, active), muted, accent, border, input (field edges, a switch that is off), slider_track, thumb (the raised thumb on a control), ring (focus), overlay (scrim), selection, shadow |
| `text` | `TextTokens` | The type ramp: font family and fallbacks (set on the window's `Root`), `display`, `title`, `body`, `body_small`, `label_large`/`label`/`label_small` (controls by size, `control(size)`), `caption`, `caption_small`, each a size, weight and line height that follows the OS text scale ([widgets-type-and-material.md](widgets-type-and-material.md)) |
| `size` | `SizeTokens` | `controls` (small, medium, large: height, padding, gap, icon size), `min_touch_target`, border and focus ring widths, overlay offset, margin and padding, a popover's, dialog's and toast's own padding, `toggles` (one row per control size, read with `toggle(size)`: check box and radio box, mark, switch track, slider track and thumb), a list's max height, a tooltip's max width, `nav` (`NavMetrics`: app bar, large title, tab bar and rail, tab and indicator, segmented control sizes; `center_title`) |
| `radius` | `RadiusTokens` | From the control height, as the generic widgets: `sm` (check boxes, tabs), `md` (controls), `lg` (menus, popovers, lists, toasts), `dialog`, `card`, `full` |
| `space` | `SpaceTokens` | The spacing steps (`Space::Inline` … `Page`) by density ([widgets-space.md](widgets-space.md)) |
| `layout` | `LayoutTokens` | `Section` gaps, `Divider` insets, `Split` handle band, minimum pane and key step ([widgets-layout.md](widgets-layout.md)), `form` ([widgets-form.md](widgets-form.md)), `scaffold`, `grid_gap` ([widgets-grid.md](widgets-grid.md)) |
| `surfaces` | `SurfaceTokens` | Tone step per surface tier and muted text's contrast ([widgets-surface.md](widgets-surface.md)) |
| `shadow` | `ShadowTokens` | `sm`, `md`, `lg` elevations, from a [`ShadowRecipe`](../crates/widgets/src/theme_tokens.rs): a ring one device pixel wide, a contact shadow under floating surfaces, a taper whose length is the height; `outline`: the ring is the edge, so raised surfaces draw no border. `theme.raised(&theme.shadow.md, border)` is the edge every raised widget draws, for an app's own popup |
| `motion` | `MotionTokens` | `open`, `close`, `dialog` (a dialog's or sheet's open and close where a look springs them apart from popups; `None` follows `open`, `close`), `hover`, `toggle` (a switch's thumb), `glide` (a slider's thumb and fill after a press, a key or `set_value`), `fast_spatial` (a press or toggle's shape change: a button group's pressed item, a floating toolbar's collapse, an icon becoming another), `sheet`, `sheet_close`, `tab_bar` (the tab bar's own; `None`: it follows the others), `dial` (a time dial's hand: Flutter's 200 ms `standardEasing`), `indicator` (a tab's underline, a segmented thumb, a tab bar pill), `bar` (an app bar's tint and title fade) as `parallax::motion::Transition`s (timed or spring), `reduce_motion`; tooltip timing (`tooltip_show_delay`, `tooltip_grace_period`, `tooltip_touch_duration`); `swipe` (a swiped row settling), `refresh_snap`, `refresh_dismiss` (the refresh indicator). Numbers: [widgets-motion.md](widgets-motion.md) |
| `feedback` | `FeedbackTokens` | Status colours (neutral, info, success, warning, danger: fill and text), toast (width, stack gap and peek, max visible, duration), progress (height, endless period), spinner (look, size, stroke, periods), skeleton (effect, period, colours, line size), badge sizes and cap, their default transitions ([widgets-feedback.md](widgets-feedback.md)) |
| `material` | `MaterialTokens` | What each surface role is made of (`Material::Solid` or `Backdrop`; the neutral preset frosts raised surfaces and bars, solid where the renderer or tier draws none): `surface`, `scrim`, `bar`, `sheet`, `menu`, `popover`, `tooltip`, `toast`, `sidebar`, `control` ([widgets-type-and-material.md](widgets-type-and-material.md)) |
| `styles` | `ThemeStyles` | The theme sheet: part × state styles per widget, by variant where it has them ([widgets-styling.md](widgets-styling.md#the-theme-sheet)) |
| `lists` | `ListTokens` ([theme_lists.rs](../crates/widgets/src/theme_lists.rs)) | row height, padding and gap, leading size, separators, section spacing, swipe action width and full-swipe rule, the pull-to-refresh style (`RefreshStyle::of(target)`: Material or Cupertino, [widgets-scroll-view.md](widgets-scroll-view.md)), spinner, avatar and card sizes |
| `color_picker` | `ColorPickerTokens` | the colour picker's area height, area thumb and swatch sizes ([widgets-color-picker.md](widgets-color-picker.md)) |
| `parts` | `PartTokens` | The generic (elastic) widgets' metrics and tuning ([hackable-widgets.md](hackable-widgets.md)); `ring`: the focus outline, which the neutral look draws round no widget, by mouse, touch or keyboard (a focused field keeps its edge and shows its caret). `theme.parts.ring.visible = true` turns it on for all of them, themed and generic, `size.focus_ring_width` wide in `colors.ring`; Tab, the arrow keys and screen readers work the same either way. Without it, the item inside a widget that the keyboard is on (a row, a day, a tab, a swatch, a group's or toolbar's button) takes its hover fill |

## The neutral preset

`Theme::neutral(appearance, &behaviour)` is the one built-in preset: gpui-base's light and dark palettes
(`ColorTokens::NEUTRAL_LIGHT` / `NEUTRAL_DARK`), radii, elevations, short timed fades; no `Default`, no platform guess.
Its sizes follow the row's input: touch or mouse ([widgets-sizing.md](widgets-sizing.md)). Pass `parallax::platform::behaviour::device_behaviour()?`, or any row to
preview another. Change anything by editing the value, or as text in a [theme file](theme-file.md):

```rust
let mut theme = Theme::neutral(Appearance::Dark, &row);
theme.colors.primary = parallax::gpui::rgb(0x2563eb).into();
theme.size.min_touch_target = parallax::gpui::px(40.);           // a dense desktop app
theme.motion.open = Spring::SNAPPY.into();
theme.set(cx);
```

`Theme` and every token group are `#[non_exhaustive]` (new tokens are additions, not breaks), so an app starts
from a preset and assigns fields instead of writing a struct literal: one control size is a copy of
`theme.size.control(size)` with its fields changed, stored back in `theme.size.controls`. A new token is a field in its
group with a doc comment saying who reads it and a neutral value (both palettes for a colour); a new palette is a
`ColorTokens` const and a row in `Theme::neutral`'s appearance table.

## Following the OS light/dark setting

A theme set with `theme.set(cx)` stays as it is. To follow the OS, the app opts in once per window:

```rust
let row = parallax::platform::behaviour::device_behaviour()?;
self.sync = Some(Theme::sync_neutral(window, cx, row));
self.sync = Some(Theme::sync_window_and_contrast(window, cx, row, |appearance, sizing| my_theme(appearance, sizing)));
```

The first is the neutral look, as `parallax::app` has it; the second a theme of your own. Both follow light and dark, the
window's screen ([widgets-sizing.md](widgets-sizing.md)) and the contrast setting. `Theme::sync_window` leaves out the
contrast, `Theme::sync_system_appearance` the screen too.

**More contrast** ([theme_contrast.rs](../crates/widgets/src/theme_contrast.rs)): `theme.with_contrast(Contrast::More)` gives fields,
quiet buttons and raised surfaces an edge, makes every surface solid, rings the control the keyboard is on and strengthens
muted text, from the theme's own colours; `Contrast::Standard` changes nothing. An [OS look](looks.md) has contrast colours of its
own: `Look::theme_dynamic`. With **less transparency** every surface is solid by itself, in any theme ([os-settings.md](os-settings.md)).

Each sets the theme for the window's appearance now (`Appearance::of_window`: vibrant variants count as light
or dark) and on every OS switch (`observe_window_appearance`) while the subscription lives. A "Light / Dark / System"
setting keeps it for System and drops it for a fixed choice.

## Reduce motion

Widgets animate with `Motion` values made with `theme.motion.reduce_motion` (default `System`: follow the OS through
`App::reduce_motion`). Their kind's row in parallax-motion's reduce-motion table is `Reduced::Jump`
([motion-values.md](motion-reduce.md)): a popover opens and closes in one frame. `Always`/`Never` override the OS.
`Theme::set` hands the setting to parallax-motion (`AppReduceMotion`), so the app's own `window.animated`, chains,
navigators and parallax-style transitions follow it too ([motion-reduce.md](motion-reduce.md)).

## Parity

| Feature | gpui-kit | Flutter | React Aria / RN | Parallax |
|---|---|---|---|---|
| Light and dark palettes | yes | `theme` / `darkTheme` | CSS / `useColorScheme` | present |
| A theme per window | — | nested `Theme` | CSS scopes | present: `Theme::set_for_window(window_id, cx)` over the app's, `clear_for_window` drops it (patch 0168; the islands use it, [site-islands.md](site-islands.md)) |
| Follow the OS setting | `sync_system_appearance` | `ThemeMode.system` | `prefers-color-scheme` / `Appearance` | present (opt-in) |
| Per-widget theme styles | component theme | component themes (`ElevatedButtonTheme`, …) | MUI `styleOverrides` | present: `theme.styles` |
| Status roles (success, warning, info) | yes | `ColorScheme` | CSS | present: `theme.feedback.status` (toasts, badges) |
| Live switch of a `reduce_motion` override | — | `MediaQuery` | — | deferred: `System` follows the OS live; `Always`/`Never` apply to widgets created after the change |

---
*Last updated: 2026-12-29 · Audited for Parallax 0.11.x*
*If you notice any outdated details or inconsistencies, please [raise an issue](https://github.com/xuckless/parallax/issues).*
