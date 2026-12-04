# Values taken from macos_ui

[macosui/macos_ui](https://github.com/macosui/macos_ui) (Flutter, macOS) is MIT (see `LICENSE` here). Parallax takes
laptop-liquid27's widget values from it; `parallax-presets` declares `MIT` and ships `LICENSE-MACOS-UI`. Rows follow
AGENTS.md porting rules 4 and 10. Pinned commit: `dec19cf6960721f80165ead6c9c19594030b292f` (`main`, read 2026-12-04).

| Source path | Commit | Parallax path | Kind | Dropped parts |
|---|---|---|---|---|
| `lib/src/theme/typography.dart` (`MacosTypography`: sizes, weights) | `dec19cf` | `plugins/presets/src/laptop_liquid27.rs` (`text()`) | values | letter spacing, colours, the `.AppleSystemUIFont` name (GPUI's `.SystemUIFont` instead) |
| `lib/src/theme/macos_colors.dart` (`controlColor`, `keyboardFocusIndicatorColor`, `sliderThumbColor`, `sliderBackgroundColor`) | `dec19cf` | same (`PALETTES`) | values | the accent ramp, the Apple colour names |
| `lib/src/buttons/push_button.dart` (paddings, radii, label sizes) | `dec19cf` | same (`CONTROLS`, radii in `styles()`) | values | Flutter constraints, pressed opacity |
| `lib/src/buttons/switch.dart` (track and knob sizes, `_kToggleDuration` 300 ms) | `dec19cf` | same (`TOGGLES`, `theme()`) | values | the painter, reaction animation |
| `lib/src/buttons/checkbox.dart` (size 14, radius 3.5), `radio_button.dart` | `dec19cf` | same (`TOGGLES`, `styles()`) | values | painters |
| `lib/src/indicators/slider.dart` (track 4, thumb 20), `progress_indicators.dart` (bar 4.5) | `dec19cf` | same | values | ticks, capacity, rating |
| `lib/src/dialogs/macos_alert_dialog.dart` (width 260, radius 12) | `dec19cf` | same (`sizes()`, `styles()`) | values | transitions |
| `lib/src/theme/tooltip_theme.dart`, `lib/src/theme/macos_theme.dart` tooltip rows (1 s wait; radius 2, padding 6, height 20 from `lib/src/labels/tooltip.dart`) | `dec19cf` | same | values | decoration colours |
| `lib/src/fields/text_field.dart` (`kDefaultRoundedBorderDecoration` radius 7) | `dec19cf` | same (`FIELD_RADIUS`) | values | the text editing code |
