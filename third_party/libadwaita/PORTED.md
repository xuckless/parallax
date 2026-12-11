# Facts read from libadwaita and GTK: docs, and sources at a release tag (values only)

libadwaita ([GNOME/libadwaita](https://gitlab.gnome.org/GNOME/libadwaita)) and GTK are LGPL-2.1+. Copyleft sources may
be read for facts (numbers, colours, timings, formulas), cited by file and tag; their code is never copied (owner
decision, 2026-12-04). What Parallax did with each, exactly:

- **Docs only** (first table): the published API docs were read; no source file.
- **Values only** (second table): source files were read at the release tag named, and facts taken from them (sizes,
  radii, colours, opacities, durations, curves, spring parameters), checked against measurements of the running
  widgets. No code copied: no stylesheet, SCSS, C or structure is reproduced, and nothing is ported, so no licence
  file ships.

GNOME's HIG (CC-BY-SA) is reference only. `yaru.dart` and `gtk-flutter` libadwaita (MPL-2.0) are reference only and
were not read for values.

## Docs only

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

## Values only, read from source at a tag (LGPL, no code copied)

| Source | Parallax path | What was taken |
|---|---|---|
| libadwaita @ `1.10.0` `src/stylesheet/` (`_colors.scss`, `_common.scss`, `widgets/_buttons.scss`, `_switch.scss`, `_checks.scss`, `_scale.scss`, `_level-bar.scss`, `_progress-bar.scss`, `_lists.scss`, `_header-bar.scss`, `_toolbars.scss`, `_view-switcher.scss`, `_toggle-group.scss`, `_tab-view.scss`, `_menus.scss`, `_popovers.scss`, `_dialogs.scss`, `_message-dialog.scss`, `_bottom-sheet.scss`, `_tooltip.scss`, `_scrolling.scss`, `_labels.scss`, `_window.scss`, `_misc.scss`) | `donux.rs`, `donux/sheets.rs` | values to check measurements against: radii, paddings, state opacities, focus ring alpha (50 %, 80 % high contrast), transition durations and curves |
| libadwaita @ `1.10.0` `src/stylesheet/` (`_common.scss`, `_colors.scss`, `widgets/_window.scss`, `widgets/_header-bar.scss`, `widgets/_buttons.scss`) | `crates/widgets/src/scaffold.rs` (`TITLE_BAR`, `window_radius`), `scaffold/window_frame.rs` (`SHADOW`, `BACKDROP_SHADOW`, `OUTLINE`, `TILED_BORDER_OPACITY`), `scaffold/title_bar.rs` (Linux window controls) | `--window-radius` 15 (0 tiled or maximized); `window.csd`'s box-shadow layers, focused and backdrop; `$window_outline_color` white 7 %; `--border-opacity` 15 %; `headerbar.titlebar` 46 high, 6 px 7 px padding; `windowcontrols` 3 px apart, 34 px buttons, 24 px circles of `$button_color` (10 %, 15 % hover, 30 % active) |
| libadwaita @ `1.10.0` `src/adw-floating-sheet.c`, `adw-bottom-sheet.c`, `adw-navigation-view.c`, `adw-carousel.c`, `adw-toast-overlay.c`, `adw-banner.c`, `adw-spring-params.c` | `donux.rs` (`motion`) | spring damping ratios and stiffnesses (0.62 / 500, 0.8 / 400, 1 / 1000), the toast's 300 ms hide |
| GTK @ `4.24.2` `gtk/gtkswitch.c`, `gtkrevealer.c`, `gtkprogresstracker.c`, `gtkpopover.c` | `donux.rs` (`motion`, `parts`) | switch 100 ms ease-out-cubic, revealer 250 ms ease-out-cubic, the popover tail size |

Every other size and colour in `donux.rs` is measured from GNOME 51's widgets ([presets-donux.md](../../docs/presets-donux.md)).
