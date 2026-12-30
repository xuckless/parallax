# Scaffold window chrome

The title bar and window frame a [`Scaffold`](widgets-scaffold.md) draws for a client-decorated window.

`WindowChrome::Native` (default) leaves the title bar to the OS; `Client` asks for a transparent title bar and client
decorations (`WindowChrome::options(window_options)`), and the Scaffold draws gpui-kit's bar: a
[`WindowDragArea`](#moving-the-window-by-your-own-area), the window controls on Windows and Linux, and on macOS room for the traffic lights. A Linux window the
compositor leaves client-decorated (GNOME refuses server decorations; KDE grants them, and keeps its own) gets the bar
whatever the chrome; `WindowChrome::draws_bar(window)` tells the app, so it can put its menus in the bar
(`title_bar_child`) or, without one, above its content.

On Linux the bar stands in for GNOME's header bar: libadwaita's 46 px `headerbar.titlebar`, 7 px at its sides, and its
window controls (a 24 px circle of the foreground at 10 %, 15 % hovered, 30 % pressed, 3 px apart, in the desktop's
button layout). Windows keeps full-height caption buttons.

The close button asks `Window::on_window_should_close` first on every desktop, so that is the place for "save your
changes?". A close button an app draws itself calls `Window::request_close(cx)` (patch 0237); `remove_window` does not ask.

A client-decorated window also gets its frame from the Scaffold ([window_frame.rs](../crates/widgets/src/scaffold/window_frame.rs),
gpui-kit's `window_border.rs`): the Scaffold's own box is the frame, rounded by `window_radius`, outlined by
libadwaita's 1 px `$window_outline_color` (white at 7 %) and casting libadwaita's `window.csd` shadow (fainter while
the window is in the background), inside `window_inset` of transparent room (`Window::set_client_inset`). A 4 px band
either side of the frame's edge resizes it, with the resize cursors. Tiled or maximized, the corners square up and the
shadow goes, as libadwaita's `.tiled` windows. The frame clips its content to its corners
([rounded-clipping.md](rounded-clipping.md)); a border or a shadow of your own that follows a window corner takes its
radius from `window_corner_radii(window, cx)`; nothing outside the Scaffold may paint
the whole window, or it covers the room the shadow is drawn in. Dialogs, sheets and their scrim stay inside the frame
and follow its corners; popups and toasts keep clear of it (the positioner's frame insets). Values: libadwaita `src/stylesheet` @ 1.10.0, read for
facts ([ledger](../third_party/libadwaita/PORTED.md)).

## Moving the window by your own area

[`WindowDragArea`](../crates/widgets/src/window_drag_area.rs) is a box that moves the window as a title bar does. Style it,
put anything in it, other areas included; the app checks no OS and keeps no state:

```rust
use parallax::prelude::*;
use parallax::widgets::WindowDragArea;

struct Player;

impl Render for Player {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        WindowDragArea::new("player-top")
            .flex()
            .items_center()
            .h(px(48.))
            .px_3()
            .child("Now playing") // text takes no press: it moves the window
            .child(Button::new("next").child("Next").on_click(|_, _, _| {})) // keeps its presses
    }
}
```

| On the bare area | It does |
|---|---|
| press and move (mouse, pen, finger) | moves the window once the pointer has moved 2 px (a finger: Flutter's pan slop, and a scroll view around the area wins a drag it can scroll) |
| double click | what the system's title bar does |
| right click | opens the window menu on Windows and Linux |

An element that listens for clicks, presses or drags keeps its presses, and a double click on it zooms nothing. An element
with mouse listeners of its own (`window.on_mouse_event`) that takes no focus calls `Window::take_press` in them; patch
[0304](../patches/0304-press-taken.patch) is how the area knows. When the system takes the drag it keeps the release too, so
GPUI gets one far outside the window ([0305](../patches/0305-press-given-to-system.patch)): pressed looks and a started
selection end, nothing is clicked.

The Scaffold's title bar is such an area. `Scaffold::background_moves_window(true)` makes its bare background one too, off by
default.

| System | Moves by | Double click |
|---|---|---|
| macOS | AppKit's `performWindowDrag`, or our own move when the window server drops it (0298, [0310](../patches/0310-macos-window-move-guards.patch)). Needs `app_owns_titlebar_drag` where the area lies under a transparent title bar; `WindowChrome::options` sets it | the person's setting: fill, zoom, minimize or nothing |
| Windows | the system's move loop (Snap, restoring a maximized window); a finger by our own move, without Snap ([0309](../patches/0309-windows-touch-window-move.patch)) | maximize, restore |
| Linux, Wayland | the compositor's move, for mouse and touch; one that ignores it moves nothing | GNOME's `action-double-click-titlebar` ([0306](../patches/0306-titlebar-double-click-everywhere.patch)), else maximize, restore |
| Linux, X11 | `_NET_WM_MOVERESIZE`; our own move for a finger, or without a window manager that has it ([0307](../patches/0307-x11-window-move.patch)) | as on Wayland |
| full screen, phones, web | nothing | nothing |

---
*Last updated: 2026-12-30 · Audited for Parallax 0.11.x*
*If you notice any outdated details or inconsistencies, please [raise an issue](https://github.com/xuckless/parallax/issues).*
