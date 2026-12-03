# Type ramp and material roles

Two theme groups every widget reads by role, never by value: `theme.text` (the type ramp,
[theme_text.rs](../crates/widgets/src/theme_text.rs)) and `theme.material` (what each surface is made of,
[theme_tokens.rs](../crates/widgets/src/theme_tokens.rs)). A look (a preset) fills the roles once for every widget.
Overview: [widgets-theme.md](widgets-theme.md).

## Typography

`TextTokens` is a font family with fallbacks and one `TypeStyle` (size, weight, line height as a multiple of the
size) per role, the shape of Flutter's `TextTheme`. Widgets set a role with the crate's `typeset(role, scale)`, which
multiplies the size by the OS text scale (`App::text_scale_factor`), so every widget follows it. The family and
fallbacks go on the window's [`Root`](../crates/widgets/src/root.rs) and are inherited; `None` keeps GPUI's.

| Role | Neutral | Read by |
|---|---|---|
| `display` | 34 bold, 1.2 | app bar large title |
| `title` | 17 semibold, 1.2 | app bar toolbar title, dialog title |
| `body` | 14, GPUI's 1.618 | dialog body, list row title and value, menu, toast, calendar header, select help text |
| `body_small` | 13, 1.618 | list subtitle and section header, select option description, text field helper text |
| `label_large`, `label`, `label_small` | 16, 14, 13, 1.0 | controls by `ControlSize` (`text.control(size)`): buttons, fields, select triggers, tabs, segments, toggles' labels, tooltips (small), calendar days |
| `caption` | 12, 1.2 | tab bar item labels |
| `caption_small` | 11, 1.0 | badge counts, tab bar badges |

Control labels keep a line exactly their size so the control's height places them. To add a role: a field, a neutral
value, the widgets that read it in this table.

## Material roles

`MaterialTokens` holds one `Material` per surface role; widgets paint their role with the crate's `material(m)`.

| Role | Painted by | Neutral (`MaterialTokens::solid`) |
|---|---|---|
| `surface` | centred dialog | `colors.surface` |
| `scrim` | the dimmed layer behind a modal | `colors.overlay` |
| `bar` | app bar at rest (it tints over it while content scrolls under), tab bar | `colors.background` |
| `sheet` | a dialog presented from an edge | `colors.surface` |
| `menu` | menus, select and combobox lists | `colors.surface` |
| `popover` | popovers (and the date picker's popup) | `colors.surface` |
| `tooltip` | tooltips | `colors.surface` |
| `toast` | a neutral toast (a status toast paints its status colour) | `colors.foreground` |
| `sidebar` | apps and looks (no widget draws a sidebar yet) | `colors.background` |
| `control` | slider thumb, segmented control thumb | `colors.background` |

`Material::Solid(colour)` is one colour; `fill()` returns the colour a surface falls back to. To add a role: a field,
its neutral row, the widgets that paint it here.
