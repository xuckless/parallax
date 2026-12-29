# Widget sizes

How big a control is depends on **what points at it** and **the screen it is on**, never on the window's shape. The
window's shape picks the layout: columns, a sidebar or a tab bar ([widgets-layout.md](widgets-layout.md)).

[`Sizing`](../crates/widgets/src/sizing.rs) is the one value every height, padding, radius, icon and text size in
[`Theme::neutral`](widgets-theme.md) derives from.

| Field | Touch | Mouse | What follows it |
|---|---|---|---|
| `target` | 44 | 32 | A control's height; paddings, radii and icons are shares of it, on even px |
| `hit` | the platform's (48 Android, 44 iOS) | 32 | The least box a control takes, `size.min_touch_target` |
| `font` | 14 | 14 | Labels, values, body text |
| `button_font` | 15 | 14 | A button's label |
| `small` | 12 | 12 | Helper text, tooltips, badges |

A mouse control is a line of text (20 px) with 6 px above and below. `VisualDensity::Comfortable` has 8, so 36. A field
with a floating label holds two lines, so it is 40 under a mouse.

## The screen

`Sizing::for_window` also fits a mouse-driven window to its screen (`SCREEN_STEPS`, by width in logical px):

| Screen | Times | Control | Text |
|---|---|---|---|
| under 1400 | 0.875 | 28 | 12 |
| 1400 to 2399 | 1 | 32 | 14 |
| 2400 and up | 1.125 | 36 | 16 |

A few steps, not a slope, so text stays on whole px and controls on even px. A phone or tablet is not fitted: its OS
already sizes a logical px for its screen. The monitor's scale and the OS text size apply on top, as before.

The width counts as no more than a 16:9 screen of the same short side has, so a monitor on its side keeps its sizes and
an X11 screen that spans two monitors counts as one. The fit follows the window to another monitor and a monitor to
another scale. A browser tells of neither until the page's size changes.

Every size takes the fit: controls and paddings as shares of `target`; a popup's widths, heights, gap and margin, a
toast, a badge and a spinner by `fit` alone, as they follow the text and not the pointer. Lines (borders, strokes, a
scrollbar) do not.

## The window

Resizing a window never changes a size, only the layout. A popup's width is a most: the window less
`size.overlay_margin` caps it, and what is taller than the room scrolls inside (a toast has no scroll: keep it short).
On a compact window (under 600) a toast and a bottom sheet take the width there is; on a wider one a toast hugs its
words, from `feedback.toast.min_width` to `width`. A side sheet leaves a touch target of the page beside it.

A control's hit area may be larger than what shows of it. In a dialog, sheet, toast and banner the rest lies over the
padding, so the visible distances are equal and a finger loses nothing. Round a themed field (text, search, select,
combobox, date, time, spin button) it lies over the gaps above and below, so a form at a finger's sizes is spaced by what
it shows; where two fields' hit areas would meet, each ends half way, so a tap goes to the nearer one
([hit_reach.rs](../crates/widgets/src/hit_reach.rs)).

## The OS text size

Every widget's text follows `App::text_scale_factor`. A themed control's box grows with its text. A generic widget
draws in fixed sizes, so its metrics say what grows, one row per widget in
[text_scale.rs](../crates/widgets/src/text_scale.rs): the letters, their lines, and the boxes that hold them. The
metrics you set are the sizes at a factor of 1. A tab, a menu or a
trigger is then as wide as its grown words need.

## Using it

`parallax::app` does this for you. With your own window:

```rust
let row = parallax::platform::behaviour::device_behaviour()?;
self.sync = Some(Theme::sync_neutral(window, cx, row));
// or, to change something:
self.sync = Some(Theme::sync_window_and_contrast(window, cx, row, move |appearance, sizing| {
    Theme::neutral_sized(appearance, &row, &sizing)
}));
```

It follows the OS's light or dark and contrast settings and the screen the window is on. A user's zoom is `sizing.fitted(1.25)`,
held between 0.6 and 1.5. For other sizes change `target` or a font on the value before you pass it on, or one widget's
numbers in `theme.parts` ([hackable-widgets.md](hackable-widgets.md)).

`Sizing::design(&row)` is the size the widgets were drawn at (44) on every device. The [OS looks](looks.md) use it.

---
*Last updated: 2026-12-29 · Audited for Parallax 0.11.x*
*If you notice any outdated details or inconsistencies, please [raise an issue](https://github.com/xuckless/parallax/issues).*
