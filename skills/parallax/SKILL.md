---
name: parallax
description: Build, theme, animate and ship cross-platform GPUI apps with Parallax, which runs one GPUI app on Android, iOS, the web, macOS, Windows and Linux. Use when a task mentions Parallax, `parallax` or `cargo parallax`, GPUI apps on mobile or the web, making or restyling a custom widget, animation, WGSL shaders, glass, HDR, themes or OS looks, putting an OS view (map, video, web page, camera, SwiftUI or Kotlin view) inside a GPUI app (inlays), putting a Parallax view inside a SwiftUI, UIKit, Compose or Android app (native islands) or a website (web islands), or native OS dialogs and pickers. Teaches how to make a widget and an inlay step by step, then covers the rules, the CLI and where to look things up.
---

# Parallax

One GPUI app on Android, iOS, web, macOS, Windows and Linux. Version line 0.9. Guide:
https://xuckless.github.io/parallax/docs/README.html

Parallax is a kit for *making* interface, not a box of finished widgets. The ready-made ones are built from the same
public parts you have. When a design asks for something we don't ship, build it; don't settle for the nearest match.

## Start here: which of the four

Ask in this order and stop at the first yes.

1. **Does a ready-made widget fit?** Use it ([index](#index-what-is-offered)).
2. **Does it fit but look wrong?** Restyle it: theme, `.metrics(..)`, `.part(..)` ([below](#restyle-ours)).
3. **Is it the product's own idea?** Make a widget ([below](#make-a-widget)).
4. **Must it be the operating system's own?** (map, web page, video, camera, pay button, SwiftUI or Kotlin view) Use an
   inlay, ready-made or your own ([below](#use-an-os-view-inlays)).

Never fork a widget to restyle it, never draw a fake OS control, never use an inlay only for its looks: on Windows,
Linux and the web our own widget stands in for controls anyway.

## Make a widget

**What it is:** a `#[derive(IntoElement)]` struct holding its data and a callback, with `impl RenderOnce`. The app
keeps the value; the widget shows it and reports changes.

| Step | Put here | Never here |
|---|---|---|
| 1. State | one `enum` per lifecycle, in the app's view, or `window.use_keyed_state(id, cx, init)` for what only the widget cares about | two `bool`s for one thing; state changed while rendering |
| 2. Shape | `div()` with flex, sizes from the theme | pixel positions copied from a mock-up |
| 3. Motion | style changes: `.transition(Props::.., Spring::..)` (`parallax-style`), last in the chain. One number: `window.animated(key, target, transition, cx)`. A finger: `Motion<T>` with `track` and `release` | a timer loop; an animation's end deciding what happens |
| 4. Theme | `cx.theme().colors`, `.radius`, `.size`; `Space::Group.px(window, cx)`; `Text::body(..)` | a hex colour or font size in the widget |
| 5. Surface | `.bg(..)`; glass `.backdrop(BackdropMaterial::glass())`; your WGSL `.backdrop(CustomMaterial::new(id, fallback))` | a shader without a fallback colour |
| 6. Input | `.on_click` (mouse, tap, Enter, Space). A hold or drag: `.on_mouse_down`, `_up`, `_up_out` **and** `.on_touch` (a tap reaches the mouse handlers only once the finger leaves) | hover as the only way in |
| 7. Access | `.role(..)`, `.aria_label(..)`, state (`.aria_toggled`, `.aria_selected`), `.tab_index(0)`, `.focus_visible(..)` | an icon button without a label |

```rust
use std::rc::Rc;
use parallax::{gpui::{Role, Toggled}, icons::icon, motion::*, prelude::*, widgets::space::Space};
use parallax_style::transition::{Props, TransitionExt};

/// One to five stars. The app keeps the value; this shows it and reports a new one.
#[derive(IntoElement)]
pub struct Rating { id: ElementId, value: usize, on_change: Rc<dyn Fn(usize, &mut Window, &mut App)> }

impl RenderOnce for Rating {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = cx.theme().clone();
        div().id(self.id).role(Role::RadioGroup).aria_label("Rating").flex().gap(Space::Tight.px(window, cx))
            .children((1..=5_usize).map(|star| {
                let (on, change) = (star <= self.value, self.on_change.clone());
                div().id(star).flex().items_center().justify_center()
                    .size(theme.size.min_touch_target).rounded(theme.radius.full)          // theme, not numbers
                    .text_color(if on { theme.colors.primary } else { theme.colors.muted_foreground })
                    .child(icon("star"))
                    .role(Role::RadioButton).aria_label(format!("{star} stars"))           // screen readers
                    .aria_toggled(if star == self.value { Toggled::True } else { Toggled::False })
                    .tab_index(0).focus_visible(|s| s.bg(theme.colors.muted))              // keyboard
                    .on_click(move |_, window, cx| change(star, window, cx))               // mouse, touch, Enter, Space
                    .scale(if on { 1. } else { 0.85 })                                     // where it should be…
                    .transition(Props::COLORS | Props::TRANSFORM, Spring::SNAPPY)          // …and how it gets there
            }))
    }
}
```

Used in a view, which stores the answer:

```rust
let this = cx.entity();
Rating { id: "stars".into(), value: self.stars, on_change: Rc::new(move |stars, _, cx|
    this.update(cx, |this, cx| { this.stars = stars; cx.notify() })) }
```

**Your own shader.** Register once, keep the id, animate it through its params:

```rust
let id = cx.register_material_shader("// material prelude 1
fn material(i: MaterialInput) -> vec4<f32> {
    let glow = exp(-abs(i.local.x - i.params[1].x) / 18.0);               // a light at params[1].x
    return vec4<f32>(mix(i.params[0].rgb, vec3<f32>(1.0), glow), 1.0);
}")?;
el.backdrop(CustomMaterial::new(id, fallback_colour).param(0, [r, g, b, 1.]).param(1, [x, 0., 0., 0.]))
```

The input has `local`, `size`, `sdf`, `normal`, `time`, `scale`, `params` (8 vec4s); `backdrop(pos, blur)` reads what is
behind (then set `.reach(px)`). Where shaders can't run the fallback colour draws
([material-shaders.md](../../docs/material-shaders.md)).

A complete one with its own state, a timer, a shader, touch, keys and a screen-reader action: the hold-to-delete button
in [make-a-widget](../../guide/make-a-widget.md). Read it before writing a widget that a finger holds or drags.

**Done when:** it works with a mouse, a finger, the keyboard and a screen reader; in light and dark; with reduce motion
on; with a long label; and it draws no frames at rest.

## Restyle ours

Every number of a generic widget is a named field with a derived default, so restyle by data:

- **Precedence:** instance (`.metrics(..)`, `.tuning(..)`) over theme (`theme.parts.elastic_switch`, …) over derived.
- **Change a base** (`SwitchBase { target: 48., ..SwitchBase::DEFAULT }`, then `SwitchMetrics::derive(base)`) to move
  everything, ends flush and on whole pixels; **set one field** to move one thing.
- Three structs per widget: base (grid unit, touch target, spring damping), metrics (sizes in px), tuning (springs,
  stretch, slop). Styled widgets the OS looks dress take `.part(ButtonPart::Surface, |s| ..)` instead.
- Fields: [hackable-widgets.md](../../docs/hackable-widgets.md); exact names: `api/parallax-widgets.txt`.

## Use an OS view: inlays

**What it is:** a real OS view shown as an element, through a hole cut in GPUI's surface. Props go in, events come out.

```rust
use parallax_inlay::Inlay;                                        // parallax-inlay = "0.9"
use parallax_inlay_controls::{Switch, SwitchInlayExt as _};       // each kind's `on_…` methods are in its trait

Inlay::new("wifi", Switch::new(self.wifi))
    .accessibility_label("Wi-Fi")                                 // always
    .background_color(cx.theme().colors.background)               // the default; set it where it sits on another colour
    .on_toggled(cx.listener(|this, on: &bool, _, cx| { this.wifi = *on; cx.notify() }))
```

| Crate | Kinds |
|---|---|
| `parallax-inlay-controls` | `Switch`, `Slider`, `Stepper`, `SegmentedControl`, `Button`, `MenuButton`, `DatePicker`, `ColorPickerButton` |
| `parallax-inlay-app-bars` | `TabBar`, `Toolbar`, `FloatingActionButton` |
| `parallax-inlay-web-view`, `-video`, `-camera` | `WebView` of a `WebSession`; `VideoView`, `VideoViewWithControls` of a `VideoPlayer`; `CameraPreview` of a `CameraSession` |
| `parallax-inlay-map`, `-pdf`, `-pay-button` | `MapView`; `PdfView`; `PayButton` |

- Session-like things are **objects** that outlive their view: `let player = NativeObject::new(VideoPlayer::new(url), window,
  cx)?` once, kept in your view; `Inlay::new("v", VideoView::new(player.clone()))` where it shows;
  `player.send_command(..)`, `.update_props(..)`.
- Maps, video, pages need a size and a `.placeholder(..)`; controls size themselves. A scrolling page with many inlays goes
  in `InlayScrollGroup::new(id, scroller)`.
- What each OS needs (keys, permissions, merchant ID): the crate's README. Full table per OS:
  [inlays](../../guide/inlays.md).

### Make your own inlay

An app crate can hold it; no plugin crate needed. Keep this structure ([worked example](../../examples/inlay-wheel/),
[page](../../guide/make-an-inlay.md)):

| # | File | What |
|---|---|---|
| 1 | `inlays/<kind>.toml` | you write: `kind`, `constructor_props`, `[props]` in, `[events]` out, `drags_kept_by_view` (axes), `sized_by_native_view`, `parallax_fallback = true`, `apple = "swiftui"` or `true`, `android = true` |
| 2 | `src/generated.rs`, `apple/Generated.swift`, `android/kotlin/<pkg>/Generated.kt` | `cargo parallax inlays` writes them; commit, never edit |
| 3 | `apple/<Kind>.swift` | you write: `final class WheelInlay: WheelInlayBase`, SwiftUI `body` or `view` plus `set<Prop>`; call `send<Event>Event` |
| 3 | `android/kotlin/<pkg>/<Kind>Inlay.kt` | you write: `class WheelInlay(context: Context) : WheelInlayBase(context)`, `override val view`, `set<Prop>`, `send<Event>Event` |
| 4 | `src/fallback.rs` | you write: `pub(crate) fn wheel(props, accessibility_label, send_event, window, cx) -> Option<AnyElement>`, a Parallax widget for everywhere else |
| 5 | `src/lib.rs` | `mod fallback; mod generated;`, then `Inlay::new("id", Wheel::new(..)).on_selected_index_changed(..)` |

Cargo.toml: `[package.metadata.parallax.apple] sources = "apple"`, `[package.metadata.parallax.android] kotlin =
"android/kotlin"`, `[package.metadata.parallax.inlays] android_package = "com.example.wheel"`. Run with `cargo parallax
run ios`: plain `cargo run` builds no Swift and shows the fallback. Never block or call GPUI from an OS callback; send an event.

## Which way round: native code and Parallax

Ask who owns the app. Don't mix these up:

| The app is | You want | Use |
|---|---|---|
| Parallax | an OS view in the page | **inlay** ([inlays](../../guide/inlays.md)) |
| Parallax | the OS to pop up an alert, menu, file picker, share sheet | **system UI**: `parallax_system::alert(..)` ([system](../../guide/system.md)) |
| Parallax | a native view object you already hold | `NativeView` ([native-views-guide.md](../../docs/native-views-guide.md)) |
| Swift, Kotlin | a Parallax view in one of its pages | **native island** ([native-islands](../../guide/native-islands.md)) |
| a website | a Parallax view in the page | **web island** ([islands](../../guide/islands.md)) |

A native island in three moves (iOS 17, Android API 28; not macOS yet):

1. In a `cdylib` crate: `parallax::native_islands!({ "counter" => Counter::new });` where
   `fn new(island: NativeIsland, window: &mut Window, cx: &mut Context<Self>) -> Self`. `island.arguments_json()`
   is the host's text, `island.on_message_from_host(cx, ..)` hears it, `island.send_message_to_host(name, json)` answers.
2. `cargo parallax build ios --native-islands-package` (a Swift package), or the same for `android` (a Maven repository).
3. In the app: `ParallaxNativeIsland("counter", argumentsJSON: "3", messageSender: sender, onMessageFromIsland: { name,
   json in … }) { ProgressView() }.frame(height: 160)`; in Compose the same names (`argumentsJson`). A map or list inside:
   `pointerInput: .islandOnly`.

## Rules for building an app

1. **Depend on `parallax` only** (`parallax = "0.9"`). Never add `gpui`, `parallax-gpui*`, `parallax-widgets`,
   `parallax-motion` or `parallax-platform`. GPUI is `parallax::gpui`; most daily names are in `parallax::prelude`.
   `parallax-looks` (the OS looks) and the plugins (`parallax-inlay*`, `parallax-system`, `parallax-passkeys`,
   `parallax-style`, `parallax-3d`) are separate dependencies on the same line. Icons are built in as `parallax::icons`.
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
   `ContextMenu` and `DropdownMenu` take theirs from the `MenuBuilder` trait: `parallax::prelude::*` brings it, or
   import it by name (`use parallax::widgets::MenuBuilder as _;`).
9. **Web** needs embedded fonts (`cx.text_system().add_fonts`).
10. **Do not invent API.** Check the exact public API in `api/*.txt` (repo) or on docs.rs before using a name.

## Icons

`parallax-icons` is built in as `parallax::icons`: the whole Lucide set (about 2,200 outline icons by Lucide's names
and aliases, SVG path data on a 24 grid) drawn by GPUI. `icon("search").size(px(20.)).color(c)`; with no colour it takes the text colour. Look numbers
(size, stroke, caps, colour) are fields of `IconStyle`: instance over `theme.parts.icons` over the default. Override or
add icons by data on the theme's set: `set.with("name", &["M11 4a7 7 0 1 0 0 14"])?` for path data, or
`set.with_svg("logo", svg_text)?` for a 24 x 24 SVG. `Icon::morph("plus", "x", t)` interpolates paired icons. An unknown
name draws nothing and logs a warning. Exact names: `api/parallax-icons.txt`.

## From the web: CSS, Tailwind and Framer Motion

GPUI's `Styled` builder is Tailwind's vocabulary (`.flex().gap_4().p_4().rounded_lg().shadow_md()`), and the
`parallax-style` plugin (own dependency, `parallax-style = "0.9"`) adds the motion half: write end states and they
animate. Imports: `use parallax_style::{aliases::*, choreo::*, layout_id::LayoutIdExt, scroll::*,
transition::{Props, TransitionExt}, variants::VariantsExt};`, plus `parallax::gpui::StyledTransform` (`.scale`,
`.translate_y`, …), `parallax::motion::{Spring, Timing}` and `parallax::motion::chain::{Effects, Presence}`. Docs: [plugin-style.md](../../docs/plugin-style.md),
[plugin-style-motion.md](../../docs/plugin-style-motion.md).

| Web | Parallax |
|---|---|
| `flex flex-col items-center justify-between gap-4 flex-1 min-w-0 flex-wrap` | `.flex().flex_col().items_center().justify_between().gap_4()`, `.flex_1().min_w_0()`, `.flex_wrap()` |
| `grid grid-cols-3 col-span-2` | `.grid().grid_cols(3)`, child `.col_span(2)`; responsive cards: `AutoGrid::min_col(..)` |
| `p-4 px-4 mt-2 mx-auto w-full h-8 size-6 max-w-[640px] w-[2rem]` | `.p_4().px_4().mt_2().mx_auto().w_full().h_8().size_6().max_w(px(640.)).w(rems(2.))` |
| `relative absolute inset-0 top-0 overflow-hidden overflow-y-scroll` | `.relative().absolute().inset_0().top_0().overflow_hidden()`; scroll: `.id(..).overflow_y_scroll().track_scroll(&handle)` |
| `bg-* text-* border border-* opacity-60 rounded-xl shadow-lg` | `.bg(c).text_color(c).border_1().border_color(c).opacity(0.6).rounded_xl().shadow_lg()` (colours from the theme) |
| `text-sm font-semibold truncate text-center whitespace-nowrap cursor-pointer` | `.text_sm().font_weight(FontWeight::SEMIBOLD).truncate().text_center().whitespace_nowrap().cursor_pointer()` |
| `transition-colors duration-150 ease-in-out` / `transition-all` | `.id(..)` … `.transition(Props::COLORS, Timing::new(DURATION_150, EASE_IN_OUT))` / `.transition_all(Spring::SNAPPY)` (last in the chain) |
| `scale-95`, `-translate-y-1` (animated) | before `.transition(..)` (its result is not `Styled`): `.scale(0.95)`, `.translate_y(px(-4.))` |
| `@starting-style` / Framer `initial` | `.starting_style(\|s\| s.opacity(0.).scale(0.95))` |
| `ease-in` `ease-out` `ease-in-out`, `duration-75…1000`, `delay-*` | `EASE_IN`, `EASE_OUT`, `EASE_IN_OUT`, `DURATION_75` … `DURATION_1000` (the same values as delays) |
| tailwindcss-animate `animate-in fade-in zoom-in-95 slide-in-from-top-2` | `.animate(id).animate_in(REST.fade(0).zoom(95).top(Shift::Spacing(2.)))`; `animate-out …-to-*`: `.animate_out(..)` |
| `animate-spin` `animate-ping` `animate-pulse` `animate-bounce` | `svg().animate_spin(id)`; `.animate(id).animate_loop(&PING)` / `&PULSE` / `&BOUNCE` |
| `@keyframes` / Framer `x: [0, 100, 50]` | `.animate(id).scale_keyframes(keyframes([(0., 1.), (0.4, 1.3), (1., 1.)]))` (`fade_`, `move_`, `tint_keyframes`) |
| Framer `variants` + `staggerChildren` | `rows.animate_list(id, Duration::ZERO).fade_in().stagger_children(stagger(ms(40)))` |
| Framer `AnimatePresence` + `exit` | `Presence::new(id, div()).entering(..).exiting(..)` with `Effects` or presets (`FadeInRight`) |
| Framer `layoutId` / `layout`, `view-transition-name` | `.layout_id("pill")` on both elements / `.morph_layout("panel")`; siblings: `.animated_layout(scope, Spring::GENTLE)` |
| `useScroll` + `useTransform`, `animation-timeline: scroll()` / `view()` | `scroll_value(&handle, [0., 300.], [px(0.), px(-100.)])`; chain `.scroll_timeline(&handle, view(i, ViewRange::Entry))` |
| `useSpring` / `animate(value)` on a number | `window.animated(key, target, Spring::GENTLE, cx)` (any `f32`, `Pixels`, `Hsla`, …) |
| `hover:` `active:` `focus-visible:` `group-hover:` | `.hover(\|s\| ..)` `.active(..)` `.focus_visible(..)` `.group("g")` + `.group_hover("g", ..)` (instant; animate from state: `.on_hover`) |
| `dark:` `md:` `data-[state=open]:` | `.dark(cx, \|s\| ..)`, `.at(SizeClass::Medium, window, \|s\| ..)`, `.data(State::Open, &states, \|s\| ..)` |
| `motion-safe:` / `motion-reduce:` / `prefers-reduced-motion` | `.motion_safe(cx, ..)` / `.motion_reduce(cx, ..)`; chains, transitions and morphs already jump under reduce motion |

`.rotate(degrees(12.))`, `.skew_x(..)`, `.scale_xy(..)`, `.transform_origin(..)` work on every element; clicks follow the
transform, layout doesn't move. Limits: no blur or filter animation, no gradient transitions.

### Recipes

Each is a fragment of `render(&mut self, window, cx)`; `accent`, `surface`, `muted` are your theme colours,
`ms(n)` is `Duration::from_millis(n)`.

```rust
// Button press: active:scale-95 with a spring
div().id("buy").px_4().py_2().rounded_lg().bg(accent)
    .on_mouse_down(MouseButton::Left, cx.listener(|this, _, _, cx| { this.pressed = true; cx.notify() }))
    .on_mouse_up(MouseButton::Left, cx.listener(|this, _, _, cx| { this.pressed = false; cx.notify() }))
    .scale(if self.pressed { 0.95 } else { 1. })
    .transition(Props::TRANSFORM, Spring::SNAPPY)

// Card hover lift: hover:-translate-y-1 hover:shadow-lg transition duration-200 ease-out
div().id("card").p_6().rounded_xl().bg(surface)
    .when(self.hovered, |s| s.shadow_lg()).when(!self.hovered, |s| s.shadow_sm())
    .on_hover(cx.listener(|this, h: &bool, _, cx| { this.hovered = *h; cx.notify() }))
    .translate_y(px(if self.hovered { -4. } else { 0. }))
    .transition(Props::SHADOW | Props::TRANSFORM, Timing::new(DURATION_200, EASE_OUT))

// Toggle colours: transition-colors
div().id("chip").bg(if on { accent } else { muted }).text_color(if on { surface } else { accent })
    .transition(Props::COLORS, Timing::new(DURATION_150, EASE_IN_OUT))

// Tab pill that slides between tabs (Framer layoutId)
div().flex().gap_1().children(tabs.iter().enumerate().map(|(i, label)| {
    div().id(("tab", i)).relative().px_3().py_1()
        .when(i == self.tab, |t| t.child(div().layout_id("tabs-pill").absolute().inset_0().rounded_full().bg(accent)))
        .child(div().relative().child(*label))   // relative: the label paints over the pill
        .on_click(cx.listener(move |this, _, _, cx| { this.tab = i; cx.notify() }))
}))

// List stagger in: staggerChildren 40 ms, from 20 % below
div().flex_col().children(rows.animate_list("rows", Duration::ZERO)
    .fade_in().slide_y(0.2, 0.0).duration(DURATION_300).curve(EASE_OUT)
    .stagger_children(stagger(ms(40))))
// a grid from the centre: .stagger_children(stagger(ms(30)).from(StaggerFrom::Center).grid(4, 3))

// Modal enter with @starting-style (render it only while open)
div().id("dialog").p_6().rounded_xl().bg(surface).shadow_xl().opacity(1.).scale(1.)
    .transition(Props::OPACITY | Props::TRANSFORM, Timing::new(DURATION_200, EASE_OUT))
    .starting_style(|s| s.opacity(0.).scale(0.95))

// Modal enter and exit (AnimatePresence; shadcn's fade-in-0 zoom-in-95 duration-200)
Presence::new("dialogs", div().absolute().inset_0().flex().items_center().justify_center())
    .entering(Effects::new().animate_in(REST.fade(0).zoom(95)).duration(DURATION_200))
    .exiting(Effects::new().animate_out(REST.fade(0).zoom(95)))
    .children(self.open.then(|| (ElementId::from("dialog"),
        Rc::new(|_: &mut Window, _: &mut App| dialog_body().into_any_element()) as Builder)))

// Dropdown: animate-in fade-in zoom-in-95 slide-in-from-top-2 (render while open)
div().id("menu").rounded_md().shadow_md().bg(surface).children(menu_items)
    .animate("menu").animate_in(REST.fade(0).zoom(95).top(Shift::Spacing(2.)))
    .duration(DURATION_200).curve(EASE_OUT)

// Toasts sliding in from the right, out to the right
Presence::new("toasts", div().absolute().bottom_4().right_4().flex().flex_col().gap_2())
    .entering(Effects::new().animate_in(REST.right(Shift::Fraction(1.))).duration(DURATION_300).curve(EASE_OUT))
    .exiting(Effects::new().animate_out(REST.fade(0).right(Shift::Fraction(1.))))
    .children(self.toasts.iter().map(|&id| (ElementId::from(("toast", id)),
        Rc::new(move |_: &mut Window, _: &mut App| toast(id).into_any_element()) as Builder)))

// Accordion: the body's height animates (Flutter's AnimatedSize; content centred while it grows)
div().flex_col()
    .child(div().id("q1").child("Shipping?").on_click(cx.listener(|this, _, _, cx| { this.expanded ^= true; cx.notify() })))
    .child(div().when(self.expanded, |d| d.child("We ship worldwide.")).animate_size("q1-body", Spring::GENTLE))
// known height instead: div().overflow_hidden().morph_layout("q1").h(px(if open { 120. } else { 0. }))

// Skeleton: animate-pulse
div().h_4().w_48().rounded_md().bg(muted).animate("skeleton").animate_loop(&PULSE)

// Spinner: animate-spin
svg().path("icons/loader.svg").size_5().text_color(accent).animate_spin("spinner")

// Live dot: animate-ping behind a solid dot
div().relative().size_3()
    .child(div().absolute().inset_0().rounded_full().bg(accent).animate("ping").animate_loop(&PING))
    .child(div().relative().size_3().rounded_full().bg(accent))

// Scroll hint: animate-bounce
div().size_6().child(icon("chevron-down")).animate("hint").animate_loop(&BOUNCE)

// Number counter: animate(count, target, { duration: 0.8, ease: "easeOut" })
let shown = window.animated("revenue", self.revenue, Timing::new(ms(800), EASE_OUT), cx);
div().text_3xl().font_weight(FontWeight::BOLD).child(format!("${shown:.0}"))

// Progress bar that springs to each new value (0..1)
let p = window.animated("upload", self.progress, Spring::GENTLE, cx);
div().h_2().w_full().rounded_full().bg(muted).child(div().h_full().rounded_full().bg(accent).w(relative(p)))

// Reading progress: animation-timeline: scroll()
div().absolute().top_0().left_0().h_1().bg(accent).w(relative(scroll().progress(&self.scroll)))

// Parallax header: useTransform(scrollY, [0, 300], [0, -100]) and a fade
let y = scroll_value(&self.scroll, [0., 300.], [px(0.), px(-100.)]);
let fade = scroll_value(&self.scroll, [0., 200.], [1.0_f32, 0.0]);
div().id("page").overflow_y_scroll().track_scroll(&self.scroll)
    .child(div().h(px(320.)).bg(accent).opacity(fade).child(div().mt(y).child("Hero")))
    .children(sections)

// Reveal on scroll: animation-timeline: view(); animation-range: entry
div().id("feed").overflow_y_scroll().track_scroll(&self.scroll).children((0..20).map(|i| {
    card(i).animate(("reveal", i)).fade_in().slide_y(0.3, 0.0)
        .scroll_timeline(&self.scroll, view(i, ViewRange::Entry))
}))

// Drawer sliding in from the left
div().id("drawer").absolute().top_0().bottom_0().left_0().w(px(280.)).bg(surface).shadow_xl()
    .transition(Props::TRANSFORM, Spring::GENTLE)
    .translate_x(px(if self.drawer_open { 0. } else { -280. }))

// Shared element: thumbnail → detail (the same layout id in consecutive frames)
match self.selected {
    None => div().grid().grid_cols(3).gap_2().children((0..9).map(|i| div().id(("thumb", i))
        .child(div().layout_id(("photo", i)).size_24().rounded_lg().bg(accent))
        .on_click(cx.listener(move |this, _, _, cx| { this.selected = Some(i); cx.notify() })))).into_any_element(),
    Some(i) => div().id("detail").child(div().layout_id(("photo", i)).w_full().h(px(360.)).bg(accent))
        .on_click(cx.listener(|this, _, _, cx| { this.selected = None; cx.notify() })).into_any_element(),
}

// Search box that grows on focus (Framer layout)
div().morph_layout("search").w(px(if self.searching { 320. } else { 120. })).with_transition(Spring::GENTLE)

// Reorder, insert, remove: siblings spring to their new places
div().flex_col().gap_2().animated_layout("todo", Spring::GENTLE).children(rows)

// Shake on error: a new id replays it
div().id("field").child(input).animate(("shake", self.errors)).shake_x(None, px(6.)).duration(ms(400))

// Like pop: @keyframes { 0% { scale: 1 } 40% { scale: 1.3 } 100% { scale: 1 } }
heart.animate(("like", self.likes)).scale_keyframes(keyframes([(0.0, 1.0), (0.4, 1.3), (1.0, 1.0)]).ease([EASE_OUT]))
    .duration(DURATION_300)

// Hover-revealed action: group-hover:opacity-100
div().id("row").group("row").flex().justify_between().child("Item")
    .child(div().opacity(0.).group_hover("row", |s| s.opacity(1.)).child("Edit"))

// Responsive, dark and motion-safe variants: md:flex-row md:p-8 dark:bg-* motion-safe:hover:shadow-lg
div().flex_col().p_4().bg(surface)
    .at(SizeClass::Medium, window, |s| s.flex_row().p_8())
    .dark(cx, |s| s.bg(dark_surface))
    .motion_safe(cx, |s| s.hover(|h| h.shadow_lg()))
```

Tips: an element needs `.id(..)` before `.transition(..)`, and `.transition(..)` goes after its other builder calls
(styles, `.scale`, `.translate_*`): what it returns takes only `.transition_delay` and `.starting_style`.
A chain replays when its id changes (`("shake", count)`). `Presence` needs keys and builders, not elements. Exact
names: the `pub` items in `plugins/style/src/` (repo).

## Web islands (websites)

For a website, write HTML and CSS, and use Parallax only where interaction or rendering matters: embed
`<parallax-island demo="id" data-look="matter" data-appearance="dark" style="display:block; height:160px">poster
</parallax-island>` with `islands.js`. Each island is its own GPUI window on its own canvas, mounted as it nears the
viewport and asleep out of view; the page keeps its native scroll, SEO and accessibility. Settings:
`<meta name="parallax-islands" content="margin=120px, live=8">` (most live windows; past it the oldest goes back to its
poster). `pointer-input` says who has the wheel and a finger's drags over the island: `shared-with-page` (default:
the view while something in it scrolls that way, else the page), `page-only`, `island-only`. Always give the element a height and a poster. A Parallax app
that is the whole page is the other case: [getting-started-web.md](../../docs/getting-started-web.md). Guide:
[web-islands-guide.md](../../docs/web-islands-guide.md).

## Checking a widget (contributors)

`cargo run -p widget-harness` (flags `--switch`, `--glass`) shows a generic widget on a blueprint canvas with rulers, a
loupe, part bounds, a scrubbable motion timeline and an alignment report that checks every number, overrides included.
Use it to judge a widget's pixels and motion, not a screenshot. [widget-harness.md](../../docs/widget-harness.md).

## Find things

- Exact public API: `api/parallax.txt`, `api/parallax-widgets.txt`, `api/parallax-motion.txt`,
  `api/parallax-platform.txt`, `api/parallax-icons.txt`, `api/parallax-looks.txt`, `api/parallax-system.txt`
  (one line per item).
- docs.rs: https://docs.rs/parallax, https://docs.rs/parallax-widgets, https://docs.rs/parallax-motion,
  https://docs.rs/parallax-platform, https://docs.rs/parallax-icons, https://docs.rs/parallax-looks,
  https://docs.rs/parallax-system, https://docs.rs/parallax-3d, https://docs.rs/cargo-parallax
- Working code: `examples/hello-app` (the ten-line `parallax::app`), `examples/hello` (app with `parallax::run`),
  `examples/widgets` (every widget), `examples/motion`, `examples/inlay-wheel` (an app's own inlay), `examples/native-islands`
  (Parallax in a SwiftUI and a Compose app), `examples/demo` (a whole product-like app), `plugins/3d/example`.
- Upgrading from 0.8, old and new names: [migrations/0.9.md](../../docs/migrations/0.9.md).
- Internals (contributors only): `docs/README.md`; rules: `AGENTS.md`.

## Index: what is offered

Guide pages are at `https://xuckless.github.io/parallax/docs/<page>.html`; in the repo they are `guide/<page>.md`.

| Topic | Page |
|---|---|
| Install, first app | [install](../../guide/install.md) |
| Facade, three tiers (Core, Essentials, Plugins) | [facade](../../guide/facade.md) |
| Platforms and CLI commands | [platforms](../../guide/platforms.md) |
| **Make your own widget** (recipe, a whole example with a shader) | [make-a-widget](../../guide/make-a-widget.md) |
| **Inlays**: OS views in your app; every ready-made one | [inlays](../../guide/inlays.md) |
| **Make your own inlay** (spec, Swift, Kotlin, fallback) | [make-an-inlay](../../guide/make-an-inlay.md) |
| **Which way round?** inlay, system call or island | [which-way-round](../../guide/which-way-round.md) |
| **Native islands**: Parallax in a Swift or Kotlin app | [native-islands](../../guide/native-islands.md) |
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
| Restyle ours: every number a field | [widgets-hackable](../../guide/widgets-hackable.md) |
| Icons (`parallax::icons`, Lucide) | [icons](../../guide/icons.md) |
| Web islands in your own HTML site | [islands](../../guide/islands.md) |
| Theme, tokens, StyleSheet, parts, per-window theme | [theming](../../guide/theming.md) |
| Looks: Neutral, Matter, Liquid27, LaptopLiquid27, Doors11, Donux | [looks](../../guide/looks.md) |
| Motion: springs, curves, chains, siblings that move (`animated_layout`), navigator, arrive | [motion](../../guide/motion.md) |
| Glass and backdrop materials, shape, shadow and light, custom WGSL | [glass](../../guide/glass.md) |
| HDR windows and images | [hdr](../../guide/hdr.md) |
| System UI: alerts, menus, pickers, share | [system](../../guide/system.md) |
| 3D plugin (`Viewport3d`) | [3d](../../guide/3d.md) |
| CSS, Tailwind and Framer Motion ideas (`parallax-style`: transitions, variants, morphs, stagger, keyframes, scroll timelines, Tailwind animations) | [plugin-style](../../docs/plugin-style.md) |
| Accessibility | [accessibility](../../guide/accessibility.md) |
| API stability, versions | [stability](../../guide/stability.md) |
| Brand | [brand](../../guide/brand.md) |

## Crates

| Crate | Tier | Is |
|---|---|---|
| `parallax` | Core | the facade; entry points `app`, `app_fixed`, `android_app!`, `android_app_fixed!`, `run`, `android_main!`; `parallax::{gpui, widgets, motion, platform, ext, icons, prelude}` |
| `parallax-gpui*` (our patched [GPUI](https://github.com/zed-industries/gpui)), `parallax-platform`, `parallax-android`, `parallax-ios`, `parallax-web`, `parallax-ext` | Core | the GPUI fork and backends, behind the facade |
| `cargo-parallax` | Core | the CLI |
| `parallax-inlay-code-generator` | Core | inlay TOML specs to Rust, Swift and Kotlin, behind `cargo parallax inlays` |
| `parallax-widgets`, `parallax-motion`, `parallax-icons` | Essentials | widgets, layout and theme; motion and navigator; Lucide icons (all via the facade) |
| `parallax-looks` (was `parallax-presets`) | Essentials | `Look` and `LOOKS`: themes as data (own dependency) |
| `parallax-inlay` | Plugin | `Inlay`, `NativeObject`, `InlayScrollGroup`: OS views as elements (own dependency) |
| `parallax-inlay-controls`, `-app-bars`, `-web-view`, `-video`, `-map`, `-camera`, `-pdf`, `-pay-button` | Plugin | the ready-made inlays (each its own dependency) |
| `parallax-system` (was `parallax-native-ui`) | Plugin | `alert`, `action_sheet`, `popup_menu`, `pick_date`, `share`, `pick_files`, `pick_images`, `save_file`, `pick_colour` (own dependency) |
| `parallax-passkeys` | Plugin | `create_passkey`, `sign_in_with_passkey`, `passkeys_are_supported`: the OS's own passkey sheet ([passkeys](../../docs/passkeys.md); own dependency) |
| `parallax-3d` | Plugin | `Viewport3d`: your wgpu renderer in a native-view hole, every target but X11 (own dependency) |
| `parallax-style` | Plugin | CSS `transition`, Tailwind variants and animations, Framer `layoutId`, stagger, keyframes, scroll timelines (own dependency) |

Each guide page that shows a widget has a runnable snippet: a block marked `rust demo=<id>` with the signature
`fn demo_<id>(window: &mut Window, cx: &mut App) -> impl IntoElement`.

---
*Last updated: 2026-12-12 · Audited for Parallax 0.9.x*
*If you notice any outdated details or inconsistencies, please [raise an issue](https://github.com/xuckless/parallax/issues).*
