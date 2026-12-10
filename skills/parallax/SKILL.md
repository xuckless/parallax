---
name: parallax
description: Build, theme, animate and ship cross-platform GPUI apps with Parallax, which runs one GPUI app on Android, iOS, the web, macOS, Windows and Linux. Use when a task mentions Parallax, `parallax` or `cargo parallax`, GPUI apps on mobile or the web, `parallax-widgets`, `parallax-motion`, `parallax-presets`, `parallax-native-ui`, OS looks, glass or backdrop materials, HDR, or native OS dialogs and pickers from a GPUI app. Covers the facade crate, the widget library and theme, looks, motion, native UI, the CLI commands and where to look things up.
---

# Parallax

One GPUI app on Android, iOS, web, macOS, Windows and Linux. Version line 0.7 (latest 0.7.1). Guide: https://xuckless.github.io/parallax/docs/README.html

## Rules for building an app

1. **Depend on `parallax` only** (`parallax = "0.7"`). Never add `gpui`, `parallax-gpui*`, `parallax-widgets`,
   `parallax-motion` or `parallax-platform`. GPUI is `parallax::gpui`; most daily names are in `parallax::prelude`.
   `parallax-presets` (the OS looks) and the plugins (`parallax-native-ui`, `parallax-3d`) are separate dependencies
   on the same line. Icons are built in as `parallax::icons`.
2. **Use the CLI**: `cargo parallax run [android|ios|web|macos|windows|linux]`, `cargo parallax build <target>`,
   `--release`. No target means this machine's desktop. Config is `parallax.toml` next to `Cargo.toml`.
3. **Start-up, once**: the quickest app is `fn main() -> Result<(), parallax::Error> { parallax::app("Hello",
   Hello::new) }` (`parallax::android_app!("Hello", Hello::new);` on Android; on the web call it from
   `#[wasm_bindgen(start)]` after `parallax::platform::web_init()`): it inits widgets, picks the neutral look, loads a
   web fallback font and shows your view as the scrolling body of a `Scaffold` with an app bar
   ([facade-app.md](../../docs/facade-app.md)). A view whose root is a `NavigationShell` or `Split` (anything
   full-height that scrolls its own parts) starts with `parallax::app_fixed` / `android_app_fixed!` instead: a fixed
   body, no outer scroll. With `parallax::run` instead: `parallax::widgets::init(cx)`, then set
   a theme (none is chosen for you), and wrap the screen in `Scaffold::new("home").app_bar(..).bottom_bar(..)
   .drawer(..).child(..)` for ground, insets, keyboard avoidance and a scrolling body (`.fixed()` for full-height
   layouts) ([widgets-scaffold.md](../../docs/widgets-scaffold.md)). Opening a window yourself: `cx.open_window(..)`
   returns a task (from 0.7); `.detach_and_log_err(cx)` it, or await it for the handle
   ([migrations/0.7.md](../../docs/migrations/0.7.md)).
4. **Theme through data**: `Theme::neutral(appearance, &row).set(cx)` or a look,
   `Look::X.theme(appearance, &row).set(cx)`. Never hard-code a colour or size in a widget; change a token, or
   restyle a part with `.part(...)`.
   **Text and spacing by role**: `Heading::h1("…")`, `Text::body` / `muted` / `caption` / `mono`, `Prose::new([..])`
   set size, line height, colour and the OS text scale for you (no `text_size(px(..) * scale)`); gaps and padding
   come from `Space::{Inline, Tight, Related, Group, Section, Page}.px(window, cx)`, sized by the device's density (touch screen or fine pointer, probed once at start)
   ([widgets-typography.md](../../docs/widgets-typography.md), [widgets-space.md](../../docs/widgets-space.md)).
   **Containers own spacing**: widgets have no outer margin; lay them out with `VStack::new(Space::Related)`,
   `HStack`, `Cluster` (wraps), `Section::new("Title").description(…)`, `Spacer`, `Divider::horizontal()` and
   `Split::horizontal(id, a, b)`. A scroll view or list that should take the rest of a stack and scroll goes in with
   `.fill(…)`, not `.child(…)` ([widgets-layout.md](../../docs/widgets-layout.md)).
   **Controls size themselves**: no `.width(px(..))` needed. Buttons, badges and a bare switch hug; sliders, fields,
   selects, cards and a switch or checkbox with `.label(…)` fill the column (cap with `.max_w(320.)`). Long labels
   cut with an ellipsis. A label beside controls in an `HStack`: `Text::body("Email").cap_trimmed()` shares their
   baseline ([widgets-fluid.md](../../docs/widgets-fluid.md)).
   **Forms**: `Form::new(id).row(FormRow::field("Email", text_field).help(…).error(Option<…>).required(true))`:
   labels beside the controls on a wide form, above on a compact one, by the form's own width; never branch on width.
   `FormRow::field` takes a `FormControl` (the generic text field: the label names it, the error turns it red);
   `FormRow::new` takes any other control ([widgets-form.md](../../docs/widgets-form.md)).
   **Grids**: `AutoGrid::min_col("cards", px(240.)).children(cards)` fits as many equal columns as its own width
   holds (one at least); never compute columns from the window ([widgets-grid.md](../../docs/widgets-grid.md)).
   **App navigation**: `NavigationShell::new("app", self.place).destination(NavigationDestination::new("inbox",
   "Inbox", "mail", |_, _| inbox())).on_change(…)` shows a bottom tab bar, a rail or a sidebar by window size class;
   each destination's content scrolls itself. Mount it in `Root` from `parallax::run`, not inside `parallax::app`
   ([widgets-navigation-shell.md](../../docs/widgets-navigation-shell.md)).
   **Check a layout by eye**: in a debug build press Ctrl/Cmd+Shift+I (Alt+Shift+I on the web) in any `Root`
   window: padding, gaps, baselines, small tap targets, low contrast and overflowing children are painted live
   ([inspector.md](../../docs/inspector.md)).
   **Surface depth**: a container's `.content(|tier, window, cx| …)` hands you the tier inside it; pass it to the
   controls: `Card::new("c").content(|tier, _, _| Switch::new("s", on).tier(tier))` (a nested container takes
   `.tier(tier)`; Popover: `.content_on`). Controls with no tier are Ground
   ([widgets-surface.md](../../docs/widgets-surface.md)).
5. **Overlays** (popover, menu, dialog, sheet, toast) need the window's view wrapped in `Root`.
6. **Keep state yourself**: widgets take the value and report changes. Use a view field or
   `window.use_keyed_state(key, cx, init)`. The generic widgets do it as builders in `parallax::widgets::generic`
   (import by name; the prelude's `Switch`/`Button` are the OS looks):
   `Switch::new("big", self.big).on_change(cx.listener(|this, on: &bool, _, cx| { this.big = *on; cx.notify() }))`,
   `Slider::new("vol", self.volume).range(0., 11.)`, `Checkbox`, `RadioGroup`, `Segmented`, `SpinButton`,
   `Button::new("wave", "Say hello").on_click(..)`, `TextField::new("name", self.name.clone())` (its closure gets
   `&SharedString`; `TextField::search`), `Select::new("theme", self.theme, ["Light", "Dark"])`, `Combobox`, `Tabs`,
   `TabBar`, `Menu`, `ButtonGroup`, `Carousel`, `DatePicker`. The widget shows your value; a change you don't store
   springs back (text waits for the IME to commit). Select, combobox and menu open in place, in a sheet or as the OS
   menu by `.presentation(..)`. See [widgets-generic.md](../../docs/widgets-generic.md).
7. **Errors are typed**: `parallax::Error`, one enum per crate. Do not `unwrap` or `panic!` in library code.
8. **Accessibility is on**: give widgets `.accessibility_label(..)`, your own elements an id and `.role(..)`.
9. **Web** needs embedded fonts (`cx.text_system().add_fonts`).
10. **Do not invent API.** Check the exact public API in `api/*.txt` (repo) or on docs.rs before using a name.

## Hackable generic widgets

The neutral looks are a brand baseline, not a fixed style. The generic slider (`ElasticSlider`) and switch
(`ElasticSwitch`) expose every number as a named field with a derived default, so restyle by data, never by forking:

- Three structs per widget: a base (grid unit `u`, touch target, golden ratio, spring damping and settle times), the
  metrics derived from it (sizes in px) and the tuning (springs, stretch, slop).
  `SwitchMetrics::derive(SwitchBase { target: 48., ..SwitchBase::DEFAULT })` re-derives every size, with ends flush,
  centred and on whole device pixels.
- Precedence: instance (`.metrics(..)`, `.tuning(..)`) over theme (`theme.parts.elastic_switch`,
  `theme.parts.elastic_slider`) over the derived default. Change a base to move everything; set one field to move one.
- Read [hackable-widgets.md](../../docs/hackable-widgets.md) for the field list; check the exact names in
  `api/parallax-widgets.txt` before using one.

## Icons

`parallax-icons` is built in as `parallax::icons`: the whole Lucide set (about 2,200 outline icons by Lucide's names
and aliases, SVG path data on a 24 grid) drawn by GPUI. `icon("search").size(px(20.)).color(c)`; with no colour it takes the text colour. Look numbers
(size, stroke, caps, colour) are fields of `IconStyle`: instance over `theme.parts.icons` over the default. Override or
add icons by data on the theme's set: `set.with("name", &["M11 4a7 7 0 1 0 0 14"])?` for path data, or
`set.with_svg("logo", svg_text)?` for a 24 x 24 SVG. `Icon::morph("plus", "x", t)` interpolates paired icons. An unknown
name draws nothing and logs a warning. Exact names: `api/parallax-icons.txt`.

## Web islands (websites)

For a website, write HTML and CSS, and use Parallax only where interaction or rendering matters: embed
`<parallax-island demo="id" data-look="matter" data-appearance="dark" style="display:block; height:160px">poster
</parallax-island>` with `islands.js`. Each island is its own GPUI window on its own canvas, mounted as it nears the
viewport and asleep out of view; the page keeps its native scroll, SEO and accessibility. Settings:
`<meta name="parallax-islands" content="margin=120px, live=8">` (most live windows; past it the oldest goes back to its
poster). `touch="demo"` lets the view keep every touch. Always give the element a height and a poster. A Parallax app
that is the whole page is the other case: [getting-started-web.md](../../docs/getting-started-web.md). Guide:
[web-islands-guide.md](../../docs/web-islands-guide.md).

## Checking a widget (contributors)

`cargo run -p widget-harness` (flags `--switch`, `--glass`) shows a generic widget on a blueprint canvas with rulers, a
loupe, part bounds, a scrubbable motion timeline and an alignment report that checks every number, overrides included.
Use it to judge a widget's pixels and motion, not a screenshot. [widget-harness.md](../../docs/widget-harness.md).

## Find things

- Exact public API: `api/parallax.txt`, `api/parallax-widgets.txt`, `api/parallax-motion.txt`,
  `api/parallax-platform.txt`, `api/parallax-icons.txt`, `api/parallax-presets.txt`, `api/parallax-native-ui.txt`
  (one line per item).
- docs.rs: https://docs.rs/parallax, https://docs.rs/parallax-widgets, https://docs.rs/parallax-motion,
  https://docs.rs/parallax-platform, https://docs.rs/parallax-icons, https://docs.rs/parallax-presets,
  https://docs.rs/parallax-native-ui, https://docs.rs/parallax-3d, https://docs.rs/cargo-parallax
- Working code: `examples/hello-app` (the ten-line `parallax::app`), `examples/hello` (app with `parallax::run`),
  `examples/widgets` (every widget), `examples/motion`, `examples/native-view`, `plugins/3d/example`.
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
| ContextMenu long-press preview (`.preview_on(PreviewOn::…)`, `.preview(…)`, `.preview_tokens(…)`) | [widgets-menu-preview](../../docs/widgets-menu-preview.md) |
| Size classes, adaptive overlays (`SizeClass`, `SizeClassLayout`, `.presentation(OverlayPresentation::…)`) | [widgets-adaptive](../../docs/widgets-adaptive.md) |
| Form, FormRow (labels beside or above, help, error, required) | [widgets-form](../../docs/widgets-form.md) |
| AutoGrid (`min_col`, auto-fit columns) | [widgets-grid](../../docs/widgets-grid.md) |
| NavigationShell (tab bar, rail or sidebar by size class) | [widgets-navigation-shell](../../docs/widgets-navigation-shell.md) |
| Popover, Tooltip, Dialog, sheet, Toast | [widgets-overlays](../../guide/widgets-overlays.md) |
| List (`animated_layout`), VirtualList, Card, Avatar, pinch to zoom (`ZoomView`) | [widgets-lists](../../guide/widgets-lists.md) |
| ScrollView: pull to refresh, iOS status-bar tap to the top (`.scrolls_to_top(false)` opts out) | [widgets-scroll-view](../../docs/widgets-scroll-view.md) |
| Tabs, SegmentedControl, TabBar, AppBar (`flexible_title`) | [widgets-navigation](../../guide/widgets-navigation.md) |
| Calendar, DatePicker, TimeField | [widgets-dates](../../guide/widgets-dates.md) |
| ColorPicker | [widgets-color](../../guide/widgets-color.md) |
| Hackable generic slider and switch | [widgets-hackable](../../guide/widgets-hackable.md) |
| Icons (`parallax::icons`, Lucide) | [icons](../../guide/icons.md) |
| Web islands in your own HTML site | [islands](../../guide/islands.md) |
| Theme, tokens, StyleSheet, parts, per-window theme | [theming](../../guide/theming.md) |
| Looks: Neutral, Matter, Liquid27, LaptopLiquid27, Doors11, Donux | [looks](../../guide/looks.md) |
| Motion: springs, curves, chains, siblings that move (`animated_layout`), navigator, arrive | [motion](../../guide/motion.md) |
| Glass and backdrop materials, shape, shadow and light, custom WGSL | [glass](../../guide/glass.md) |
| HDR windows and images | [hdr](../../guide/hdr.md) |
| Native OS UI plugin | [native-ui](../../guide/native-ui.md) |
| 3D plugin (`Viewport3d`) | [3d](../../guide/3d.md) |
| Accessibility | [accessibility](../../guide/accessibility.md) |
| API stability, versions | [stability](../../guide/stability.md) |
| Brand | [brand](../../guide/brand.md) |

## Crates

| Crate | Tier | Is |
|---|---|---|
| `parallax` | Core | the facade; entry points `app`, `app_fixed`, `android_app!`, `android_app_fixed!`, `run`, `android_main!`; `parallax::{gpui, widgets, motion, platform, ext, icons, prelude}` |
| `parallax-gpui*` (our patched [GPUI](https://github.com/zed-industries/gpui)), `parallax-platform`, `parallax-android`, `parallax-ios`, `parallax-web`, `parallax-ext` | Core | the GPUI fork and backends, behind the facade |
| `cargo-parallax` | Core | the CLI |
| `parallax-widgets`, `parallax-motion`, `parallax-icons` | Essentials | widgets, layout and theme; motion and navigator; Lucide icons (all via the facade) |
| `parallax-presets` | Essentials | `Look` and `LOOKS`: themes as data (own dependency) |
| `parallax-native-ui` | Plugin | `alert`, `action_sheet`, `popup_menu`, `pick_date`, `share`, `pick_files`, `pick_images`, `save_file`, `pick_colour` (own dependency) |
| `parallax-3d` | Plugin | `Viewport3d`: your wgpu renderer in a native-view hole, every target but X11 (own dependency) |

Each guide page that shows a widget has a runnable snippet: a block marked `rust demo=<id>` with the signature
`fn demo_<id>(window: &mut Window, cx: &mut App) -> impl IntoElement`.

---
*Last updated: 2026-12-09 · Audited for Parallax 0.7.x*
*If you notice any outdated details or inconsistencies, please [raise an issue](https://github.com/xuckless/parallax/issues).*
