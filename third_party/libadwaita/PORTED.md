# Facts read from libadwaita's public documentation

libadwaita ([GNOME/libadwaita](https://gitlab.gnome.org/GNOME/libadwaita)) is LGPL-2.1+. Parallax reads only its published
documentation, as facts (colour values, variable names, opacity levels, style-class names). It copies no stylesheet,
SCSS or code, and ports nothing: no licence file ships. GNOME's HIG (CC-BY-SA) is reference only. `yaru.dart` and
`gtk-flutter` libadwaita (MPL-2.0) are reference only and were not read for values.

| Source (fetched 2026-12-04, Adw 1.11.alpha pages, `doc/main/`) | Parallax path | What was taken |
|---|---|---|
| `css-variables.html` | `plugins/presets/src/donux.rs` (`LIGHT`, `DARK`, `ACCENTS`, `BORDER_OPACITY`, `DIM_OPACITY`, `WINDOW_RADIUS`), `sheets.rs` | UI colours per appearance (window, view, header bar, sidebar, card, dialog, popover, destructive, active toggle), the nine accent colours with their standalone colours, the opacity helpers (regular and high contrast), `--window-radius` 15, the `@insensitive_bg_color` rule |
| `style-classes.html` | `donux.rs`, `sheets.rs` | class names (`suggested-action`, `destructive-action`, `flat`, `pill`, `boxed-list`, `card`, `osd`, `linked`), toolbar 6 px margins, `.frame` 1 px border |
| `class.Spinner.html` | `donux.rs` | spinner 16 to 64 px |
| `enum.Easing.html` | `donux.rs` | the `EASE_OUT_CUBIC` easing exists |
| adwaita-fonts `README.md` @ `301f8351` (GNOME/adwaita-fonts) | `donux.rs` (`BODY_PX`) | the default interface font is Adwaita Sans 11; the font is OFL-1.1 (Inter-derived) and ~0.9 MB per style, so it is named, not bundled |
| GTK 4.24 `class.LevelBar.html`, `method.LevelBar.add_offset_value.html` (docs.gtk.org, GTK is LGPL too) | `crates/widgets/src/level_bar.rs` (`DEFAULT_OFFSETS`, `level_of`, `blocks`) | default offsets low 0.25, high 0.75, full 1.0; the offset topping the value's interval names the fill (the last past it); discrete mode draws one block per unit of the range; the meter role |
| `class.Banner.html` | `crates/widgets/src/banner.rs` | title, `button-label`, a gray or suggested button style, `button-clicked`, hidden by default and shown by `revealed` |
| `class.ExpanderRow.html` | `crates/widgets/src/expander.rs` | title and subtitle, `expanded`, `enable-expansion` disabling what the row holds, `show-enable-switch`, the arrow image node |
| `class.Carousel.html`, `class.CarouselIndicatorDots.html` | `crates/widgets/src/carousel.rs` | pages swiped one at a time (`allow-long-swipes`), mouse drags (`allow-mouse-drag`), `spacing`, spring scroll (`scroll-params`), `position`, `page-changed`; dots whose active one is larger and more opaque, changing gradually with the position |
| `class.SplitButton.html` | `crates/widgets/src/split_button.rs` | a main button joined to a dropdown arrow opening a menu, `clicked`, `dropdown-tooltip` for the arrow, the group role, the `button`, `separator`, `menubutton` nodes, the style classes it takes |
| GTK 4.24 `class.SpinButton.html`, `class.SpinRow.html` | `crates/widgets/src/spin_button.rs` (`Range::next`'s wrap) | `wrap` goes to the opposite limit when a limit is exceeded, `digits` decimal places, a page increment, typed values checked against the range, the spin button role |

Sizes, heights, durations and state colours the docs do not give are `// measure:` constants in `donux.rs`.
