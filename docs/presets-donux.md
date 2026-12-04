# Donux look

`Look::Donux` ([donux.rs](../plugins/presets/src/donux.rs)) is GNOME's design language (libadwaita) as theme data over
[parallax-widgets](widgets.md); [presets.md](presets.md) says how looks plug in. Everything is solid: libadwaita draws
no glass, so the scrim is the only translucent surface. Corners are `CornerShape::Circular`, the default
([corner-shapes.md](corner-shapes.md)). Try it: `--look donux` in the widgets example.

## Where each value comes from

libadwaita is LGPL, so only its public docs are read, as facts ([ledger](../third_party/libadwaita/PORTED.md)).

| Piece | Source | Where |
|---|---|---|
| Colours | CSS Variables page: window, view, header bar, sidebar, card, dialog, popover, destructive; light and dark | `LIGHT`, `DARK` |
| Accent | the nine stylesheet accents with standalone colours; `Look::theme_dynamic` matches the portal's accent to a row, else uses it as is (ring = the accent) | `ACCENTS`, `accent` |
| Contrast | `--border-opacity` 15% / 50%, `--dim-opacity` 55% / 90% for `Contrast::More` | `BORDER_OPACITY`, `DIM_OPACITY` |
| Muted | the `@insensitive_bg_color` rule (window 60% over view) | `build` |
| Font | Adwaita Sans 11 pt (adwaita-fonts README), named with Cantarell, Inter, `sans-serif`; not bundled: a lead decision, ~0.9 MB per style is too much to ship, and GNOME desktops have it | `text` |
| Shapes | parity table: radius 6 controls, 12 menus, popovers, cards, boxed lists and expander rows, 15 (`--window-radius`) dialogs | [sheets.rs](../plugins/presets/src/donux/sheets.rs) |
| Parts | none of ripple, press morph, thumb growth or floating label; a 2 px focus ring that animates in | `parts` |
| Motion | `EASE_OUT_CUBIC` 250 ms (colours 200 ms), a critically damped spring for sheets and swipes | `motion` |

## Measure (end phase, from a GTK4 + libadwaita reference app)

Every hover and press step, the scrim and selection tints, the shadow colour, the dim-label tooltip and toast surface
(`dark-4`), the type ramp sizes (only body's is sourced), Small and Large control heights, entry and check box
details, the focus ring's offset, popover arrow size, scrollbar sizes, dialog width and radius, durations and the
spring. Each is a constant with a `// measure:` comment.

## Findings

White on the default blue accent (#3584e4) is 3.77:1 and dim text at 55% is 3.2:1 in light: the stylesheet's own values
are large-text grade, and the tests hold them to 3:1 (4.5:1 under high contrast).

## Tests

`donux::tests` ([tests.rs](../plugins/presets/src/donux/tests.rs)): WCAG ratios of text on its surface in both
appearances and both contrast levels, solid roles with only the scrim translucent, light and dark differing, the accent
table, every widget having a sheet row, the part and size rows.
