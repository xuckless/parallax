# Following the OS's settings

How a theme ([widgets-theme.md](widgets-theme.md)) follows light and dark, more contrast and the window's screen. Text size and
reduced motion are followed by the widgets themselves ([os-settings.md](os-settings.md)).

## Light, dark and the screen

A theme set with `theme.set(cx)` stays as it is. To follow the OS, the app opts in once per window:

```rust
let row = parallax::platform::behaviour::device_behaviour()?;
self.sync = Some(Theme::sync_neutral(window, cx, row));
self.sync = Some(Theme::sync_window_and_contrast(window, cx, row, |appearance, sizing| my_theme(appearance, sizing)));
```

The first is the neutral look, as `parallax::app` has it; the second a theme of your own. Both follow light and dark, the
window's screen ([widgets-sizing.md](widgets-sizing.md)) and the contrast setting. `Theme::sync_window` leaves out the
contrast, `Theme::sync_system_appearance` the screen too.

Each sets the theme for the window's appearance now (`Appearance::of_window`: vibrant variants count as light
or dark) and on every OS switch (`observe_window_appearance`) while the subscription or the window lives. A "Light / Dark /
System" setting keeps it for System and drops it for a fixed choice.

## More contrast

`theme.with_contrast(Contrast::More)` ([theme_contrast.rs](../crates/widgets/src/theme_contrast.rs)), all from the theme's own colours;
`Contrast::Standard` changes nothing:

| Part | What it gets |
|---|---|
| fields, selects, secondary buttons, groups | an edge in `colors.input`, now the full ink (`theme.parts.edges` for the generic ones) |
| popups, cards, dialogs, the tab bar | an edge in `colors.border`, now as strong as muted text was |
| every surface | solid (`MaterialTokens::solid`) |
| the control the keyboard is on | a ring (`theme.parts.ring.visible`) |
| muted text | a third of the way to the full ink, past 7 : 1 |

An [OS look](looks.md) has contrast colours of its own: `Look::theme_dynamic`. Android tells contrast from its own setting, Windows from its
contrast themes, macOS and iOS from "Increase contrast", Linux from the desktop portal, the web from `prefers-contrast`
([system-colors.md](system-colors.md)).

## Less transparency

Every surface is solid by itself, in any theme: the window's material tier is lowered ([material.md](material.md)).

---
*Last updated: 2026-12-29 · Audited for Parallax 0.11.x*
*If you notice any outdated details or inconsistencies, please [raise an issue](https://github.com/xuckless/parallax/issues).*
