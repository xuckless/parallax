---
name: parallax
description: Build, theme, animate and ship cross-platform GPUI apps with Parallax, which runs one GPUI app on Android, iOS, the web, macOS, Windows and Linux. Use when a task mentions Parallax, `parallax` or `cargo parallax`, GPUI apps on mobile or the web, `parallax-widgets`, `parallax-motion`, `parallax-presets`, `parallax-native-ui`, OS looks, glass or backdrop materials, HDR, or native OS dialogs and pickers from a GPUI app. Covers the facade crate, the widget library and theme, looks, motion, native UI, the CLI commands and where to look things up.
---

# Parallax

One GPUI app on Android, iOS, web, macOS, Windows and Linux. Version line 0.6. Guide: https://xuckless.github.io/parallax/docs/README.html

## Rules for building an app

1. **Depend on `parallax` only** (`parallax = "0.6"`). Never add `gpui`, `parallax-gpui*`, `parallax-widgets`,
   `parallax-motion` or `parallax-platform`. GPUI is `parallax::gpui`; most daily names are in `parallax::prelude`.
   Plugins (`parallax-native-ui`, `parallax-presets`) are separate dependencies on the same line.
2. **Use the CLI**: `cargo parallax run [android|ios|web|macos|windows|linux]`, `cargo parallax build <target>`,
   `--release`. No target means this machine's desktop. Config is `parallax.toml` next to `Cargo.toml`.
3. **Start-up, once**: `parallax::widgets::init(cx)`, then set a theme. No theme is chosen for you.
4. **Theme through data**: `Theme::neutral(appearance, &row).set(cx)` or a look,
   `Look::X.theme(appearance, &row).set(cx)`. Never hard-code a colour or size in a widget; change a token, or
   restyle a part with `.part(...)`.
5. **Overlays** (popover, menu, dialog, sheet, toast) need the window's view wrapped in `Root`.
6. **Keep state yourself**: widgets take the value and report changes. Use a view field or
   `window.use_keyed_state(key, cx, init)`.
7. **Errors are typed**: `parallax::Error`, one enum per crate. Do not `unwrap` or `panic!` in library code.
8. **Accessibility is on**: give widgets `.accessibility_label(..)`, your own elements an id and `.role(..)`.
9. **Web** needs embedded fonts (`cx.text_system().add_fonts`).
10. **Do not invent API.** Check the exact public API in `api/*.txt` (repo) or on docs.rs before using a name.

## Find things

- Exact public API: `api/parallax.txt`, `api/parallax-widgets.txt`, `api/parallax-motion.txt`,
  `api/parallax-platform.txt`, `api/parallax-presets.txt`, `api/parallax-native-ui.txt` (one line per item).
- docs.rs: https://docs.rs/parallax, https://docs.rs/parallax-widgets, https://docs.rs/parallax-motion,
  https://docs.rs/parallax-platform, https://docs.rs/parallax-presets, https://docs.rs/parallax-native-ui,
  https://docs.rs/cargo-parallax
- Working code: `examples/hello` (app), `examples/widgets` (every widget), `examples/motion`, `examples/native-view`.
- Internals (contributors only): `docs/README.md`; rules: `AGENTS.md`.

## Index: what is offered

Guide pages are at `https://xuckless.github.io/parallax/docs/<page>.html`; in the repo they are `guide/<page>.md`.

| Topic | Page |
|---|---|
| Install, first app | [install](../../guide/install.md) |
| Facade, three tiers (Core, Essentials, Plugins) | [facade](../../guide/facade.md) |
| Platforms and CLI commands | [platforms](../../guide/platforms.md) |
| Widgets index | [widgets](../../guide/widgets.md) |
| Buttons | [widgets-buttons](../../guide/widgets-buttons.md) |
| Switch, Checkbox, Radio | [widgets-toggles](../../guide/widgets-toggles.md) |
| Slider, ProgressBar, Spinner | [widgets-sliders](../../guide/widgets-sliders.md) |
| TextField | [widgets-text](../../guide/widgets-text.md) |
| Select, Combobox, DropdownMenu | [widgets-select](../../guide/widgets-select.md) |
| Popover, Tooltip, Dialog, sheet, Toast | [widgets-overlays](../../guide/widgets-overlays.md) |
| List, VirtualList, Card, Avatar | [widgets-lists](../../guide/widgets-lists.md) |
| Tabs, SegmentedControl, TabBar, AppBar | [widgets-navigation](../../guide/widgets-navigation.md) |
| Calendar, DatePicker, TimeField | [widgets-dates](../../guide/widgets-dates.md) |
| ColorPicker | [widgets-color](../../guide/widgets-color.md) |
| Theme, tokens, StyleSheet, parts | [theming](../../guide/theming.md) |
| Looks: Neutral, Matter, Liquid27, LaptopLiquid27, Doors11, Donux | [looks](../../guide/looks.md) |
| Motion: springs, curves, chains, navigator, arrive | [motion](../../guide/motion.md) |
| Glass and backdrop materials, custom WGSL | [glass](../../guide/glass.md) |
| HDR windows and images | [hdr](../../guide/hdr.md) |
| Native OS UI plugin | [native-ui](../../guide/native-ui.md) |
| Accessibility | [accessibility](../../guide/accessibility.md) |
| API stability, versions | [stability](../../guide/stability.md) |
| Brand | [brand](../../guide/brand.md) |

## Crates

| Crate | Tier | Is |
|---|---|---|
| `parallax` | Core | the facade; entry points `run`, `android_main!`; `parallax::{gpui, widgets, motion, platform, ext, prelude}` |
| `parallax-gpui*`, `parallax-platform`, `parallax-android`, `parallax-ios`, `parallax-web`, `parallax-ext` | Core | the GPUI fork and backends, behind the facade |
| `cargo-parallax` | Core | the CLI |
| `parallax-widgets`, `parallax-motion` | Essentials | widgets and theme; motion and navigator (both via the facade) |
| `parallax-presets` | Essentials | `Look` and `LOOKS`: themes as data (own dependency) |
| `parallax-native-ui` | Plugin | `alert`, `action_sheet`, `popup_menu`, `pick_date`, `share`, `pick_files`, `pick_images`, `save_file`, `pick_colour` (own dependency) |

Each guide page that shows a widget has a runnable snippet: a block marked `rust demo=<id>` with the signature
`fn demo_<id>(window: &mut Window, cx: &mut App) -> impl IntoElement`.

---
*Last updated: 2026-12-04 · Audited for Parallax 0.6.x*
*If you notice any outdated details or inconsistencies, please [raise an issue](https://github.com/xuckless/parallax/issues).*
