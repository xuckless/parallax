# Scaffold

[scaffold.rs](../crates/widgets/src/scaffold.rs): the page shell every screen sits in. It paints the theme's ground
(`Theme::ground(SurfaceTier::Ground)`), sets the base text (`theme.text.body` times the OS text scale, the
foreground colour) and lays out the slots clear of the safe area, the keyboard and the window's own title bar. It sits
inside [`Root`](widgets-overlays.md), which hosts its drawer, dialogs and toasts. Ported from Flutter's `Scaffold`,
`SafeArea` and `DrawerController` and gpui-kit's `TitleBar` (ledgers: [flutter](../third_party/flutter/PORTED.md),
[gpui-kit](../third_party/gpui-kit/PORTED.md)). The ten-line app mounts one for you ([facade-app.md](facade-app.md)).

```rust
Scaffold::new("home")
    .app_bar(AppBar::new("bar").title("Inbox").flexible_title(FlexibleTitle::DEFAULT))
    .bottom_bar(TabBar::new("tabs").items(tabs).selected(tab).on_select(…))
    .drawer(|tier, _, cx| NavigationDrawer::new("nav").items(places).selected(page.read(cx).place).into_any_element())
    .child(Section::new("Today").child(…))    // the body: children, one VStack, Space::Section apart
```

## Slots

| Slot | What goes in | Notes |
|---|---|---|
| `app_bar` | an [`AppBar`](widgets-navigation.md) | linked to the body's scroll unless the app linked it (`AppBar::scroll`), so a flexible or large title collapses with it; with a drawer and no leading item or back, it shows a menu button |
| body (children) | anything | scrolls by default; `.fixed()` for full-height layouts (a `Split`, a navigation shell), which scroll their own parts |
| `bottom_bar` | a `TabBar` or `BottomAppBar` | they pad themselves by the safe area; left out while the keyboard covers it |
| `drawer` | a [`NavigationDrawer`](widgets-navigation-drawer.md), built each render | a `Dialog` start-edge sheet, edge to edge as Material's `Drawer` (no close button, no side or bottom padding): scrim, focus trap, Escape, back; read app state through an entity |
| `title_bar_child` | a title, a search field | in the desktop title bar's drag region, when the Scaffold draws one |
| toasts | `Toasts::show` | Root's toast host, unchanged |

## Insets and the keyboard

Each body edge no bar covers is padded by the window's safe area (`window.insets().safe_area`): top without an app
bar, bottom without a bottom bar, the sides always (Flutter's `removeTopPadding` / `removeBottomPadding` and
`SafeArea`). A scrolling body pads inside its scroll, so content scrolls under the home indicator. With
`resize_to_avoid_bottom_inset` (default true) the keyboard (`insets.ime.bottom`, every target, the web's from the
visual viewport) takes the bottom: the bottom bar is left out and the body ends above the keyboard (a fixed body is
resized; a scrolling one pads its scroll by the keyboard, which is what the text field's reveal, patch 0111, expects).
A focused field reveals itself above the keyboard. A finger tap on the inert background (nothing under it took focus)
blurs the focused input, so the keyboard goes away (the ROADMAP's tap outside to dismiss on touch; Flutter's
`EditableText` does so only in a mobile browser, not in a native mobile app).

## The body

The scrolling body is a [`ScrollView`](widgets-lists.md): elastic physics, the pointer's scrollbar (or the one
`.scrollbar(Scrollbars)` asks for, [widgets-scrollbar.md](widgets-scrollbar.md)), platform overscroll,
keys, and the iOS status-bar tap to the top. Its content is a `VStack` padded by `ScaffoldTokens::body_margin`
(`Space::Group`) and spaced by `body_gap` (`Space::Section`). `track_scroll(&handle)` hands the app its offset.

## The drawer's edge swipe

A finger that goes down in the leading strip (`edge_drag_width`, Flutter's 20, plus the safe area on that side)
competes for the touch drag as `Horizontal` ([touch-drag-axis.md](touch-drag-axis.md)); the strip is frontmost, so it
wins over a carousel under it, as Flutter's drag area does. Once it wins it opens the drawer held by the finger
(`Modals::open_held`) and drags it by `travel / width`. On release Flutter's `_settle` decides: faster than
`min_fling_velocity` (365 px/s) opens or closes by direction, slower opens at half or more. It runs on any touch screen,
desktops too (behaviour by pointer type, never by OS); a mouse opens the drawer with the menu button. Right to left
mirrors the edge. Not yet: dragging an open drawer closed (the scrim, Escape and back close it).

## Window chrome

`WindowChrome::Native` (default) leaves the title bar to the OS; `Client` asks for a transparent title bar and client
decorations (`WindowChrome::options(window_options)`), and the Scaffold draws gpui-kit's bar: a drag region, double
click to zoom, the window controls on Windows and Linux, and on macOS room for the traffic lights. A Linux window the
compositor leaves client-decorated (GNOME refuses server decorations; KDE grants them, and keeps its own) gets the bar
whatever the chrome; `WindowChrome::draws_bar(window)` tells the app, so it can put its menus in the bar
(`title_bar_child`) or, without one, above its content.

On Linux the bar stands in for GNOME's header bar: libadwaita's 46 px `headerbar.titlebar`, 7 px at its sides, and its
window controls (a 24 px circle of the foreground at 10 %, 15 % hovered, 30 % pressed, 3 px apart, in the desktop's
button layout). Windows keeps full-height caption buttons.

A client-decorated window also gets its frame from the Scaffold ([window_frame.rs](../crates/widgets/src/scaffold/window_frame.rs),
gpui-kit's `window_border.rs`): the Scaffold's own box is the frame, rounded by `window_radius`, outlined by
libadwaita's 1 px `$window_outline_color` (white at 7 %) and casting libadwaita's `window.csd` shadow (fainter while
the window is in the background), inside `window_inset` of transparent room (`Window::set_client_inset`). A 4 px band
either side of the frame's edge resizes it, with the resize cursors. Tiled or maximized, the corners square up and the
shadow goes, as libadwaita's `.tiled` windows. GPUI clips to rectangles, so content that paints its own background into
a window corner (a bottom bar) rounds it by `window_corner_radii(window, cx)`; nothing outside the Scaffold may paint
the whole window, or it covers the room the shadow is drawn in. Dialogs, sheets and their scrim stay inside the frame
and follow its corners; popups and toasts keep clear of it (the positioner's frame insets). Values: libadwaita `src/stylesheet` @ 1.10.0, read for
facts ([ledger](../third_party/libadwaita/PORTED.md)).

## Tokens (`theme.layout.scaffold`)

| Field | Default | Why |
|---|---|---|
| `body_margin`, `body_gap` | `Group`, `Section` | container padding; a page's children are sections |
| `drawer_width`, `drawer_scrim_min` | 304, T = 44 | Flutter's `_kWidth`; the scrim beside an open drawer stays a touch target |
| `edge_drag_width`, `min_fling_velocity` | 20, 365 | Flutter's `_kEdgeDragWidth`, `_kMinFlingVelocity` |
| `title_bar_height`, `title_bar_padding` | 46, 7 on Linux; 34, 12 elsewhere | libadwaita's header bar; gpui-kit's `TITLE_BAR_HEIGHT`, `TITLE_BAR_LEFT_PADDING` (the `TITLE_BAR` row per desktop) |
| `traffic_light_inset` | 80 | gpui-kit's, clear of macOS's traffic lights |
| `window_radius`, `window_inset` | 15, 20 | libadwaita's `--window-radius`; gpui-kit's `SHADOW_SIZE`, room for libadwaita's shadow |
| `title_bar_fill` | `Ground` | what the drawn title bar paints: the ground, or `Bar` (`theme.material.bar`; Donux: libadwaita's header bar colour) |

Instance setters (`drawer_width`, `body_margin`) win over the theme, the theme over `ScaffoldTokens::derive`.
See it: `cargo run -p widgets -- --page scaffold` ([examples-widgets.md](examples-widgets.md)).

---
*Last updated: 2026-12-11 · Audited for Parallax 0.8.x*
*If you notice any outdated details or inconsistencies, please [raise an issue](https://github.com/xuckless/parallax/issues).*
