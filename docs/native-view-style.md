# Native views: shape, stacking, pointer input and scroll groups

Part of [native-view.md](native-view.md). `view.styled(NativeViewStyle { .. })` paints a native view with a shape, on a
side of GPUI's content, and says who gets its pointer input (patch [0180](../patches/0180-native-view-style.patch),
core's `window/native_view_style.rs`). The default, also a plain `NativeView`'s: square, below the content, the page's
input. An inlay takes both per kind and per element ([inlay-specs.md](inlay-specs.md)).

| Field | Values | Where it works |
|---|---|---|
| `corner_radii`, `corner_shape` | per corner, circular or continuous | every target cuts the hole to it ([native-view-hole.md](native-view-hole.md)); the mouse must be inside it too |
| `stacking` | `BelowGpuiContent` (showing through a hole), `AboveGpuiContent` (no hole) | above: macOS, iOS (`PlatformWindow::can_show_native_views_above_gpui_content`). Elsewhere it is painted below |
| `pointer_input` | `PageOnly`, `SharedWithPage { drags_kept_by_view }`, `ViewOnly` | [below](#pointer-input) |

## Pointer input

| `NativeViewPointerInput` | iOS, Android | macOS, web | Windows, Wayland |
|---|---|---|---|
| `PageOnly` (default) | the page's | the page's | the page's |
| `SharedWithPage` | [touches](#touches-a-view-shares-with-gpui) and [scrolls](#scrolls-over-a-shared-view) shared | clicks the view's; macOS: the same sharing; web: scrolls too are the view's | the app's element decides by `owns_current_scroll` |
| `ViewOnly` | the view's, never contested | the view's | the page's |

- **The page's**: the view takes nothing. Its element and the ones around it hear the pointer as over a solid element,
  so a page scrolls over a video and an `on_click` around it works.
- **Windows and Wayland** give a native view no input of its own (`NativeViewInputSupport::ForwardedByApp`): the view's
  element hears it whatever the style says, and the app passes it on, as inlays do. A style that asks for more is
  logged once per view.
- `DragAxes { horizontal, vertical }` names the drags the view keeps: a map both, a list `vertical`, a button none.

## Scrolls over a shared view

A wheel's or trackpad's scroll, and a drag past the slop, go to whoever can still scroll that way, the view first
(patch [0197](../patches/0197-native-view-scroll-to-who-can.patch), core's `window/native_view_scroll.rs`):

1. the view, along an axis it keeps (`drags_kept_by_view`) or towards an edge its content can still scroll to;
2. else the page around it;
3. else, where nothing in the page moves by a wheel either, the view after all: a web page's own map still zooms.

The first step that moves decides for the whole scroll, momentum included (`gpui::wheel_scroll_decision`), so a view that
reaches its edge keeps the scroll it has, and the page gets the next one. Whether the view can scroll is:

- `NativeView::set_can_scroll_towards(|towards| …)`, the app's answer, if set; inlays set it from
  `InlayImplementedInRust::can_scroll_towards`;
- else the platform's: the `NSScrollView`s or `UIScrollView`s under the pointer (patch
  [0198](../patches/0198-apple-native-view-scroll.patch)), or an Objective-C `- (BOOL)gpuiCanScrollTowards:(NSInteger)`
  (0 top, 1 bottom, 2 left, 3 right) on a view that scrolls another way; Android's `canScrollVertically` and
  `canScrollHorizontally`;
- without either, no.

On Windows and Wayland the element's `on_scroll` passes a scroll to the view and stops it when `view.owns_current_scroll(window)`,
and leaves it alone otherwise ([hear.rs](../plugins/inlay/src/hear.rs)).

Limits: an iPad trackpad's scroll is UIKit's to give before it moves, so a view with any room or a kept axis has it. A
web page's answer comes from a script ([ScrollableEdgesScript.swift](../plugins/inlay-web/apple/ScrollableEdgesScript.swift)):
frames of another site and pages with JavaScript off don't answer, and the page around has their scrolls. A page keeps
all of its scrolls with `overscroll-behavior: contain` on its root. Android's `WebView` answers for the document, not for
a scroller inside it.

## Above GPUI's content

The container goes above GPUI's view, clipped to the shape, and is placed in the same Core Animation transaction. With
only such views GPUI's layer stays opaque. Glass (`UIGlassEffect`) samples what is beneath the container, so the
container gets the least clip the shape needs (gpui_platform_apple's `native_view_layer.rs`): none for an unclipped
square, one `cornerRadius` for equal corners. Corners of several radii, or a content mask cutting a rounded view, need
a `mask` layer, and glass under a mask has nothing to sample: avoid both for glass. GPUI elements painted after a
view above do not cover it.

## Touches a view shares with GPUI

With `SharedWithPage`, iOS gives a touch to the view and to GPUI (`TouchEvent::also_given_to_native_view`), and core
decides (patch [0186](../patches/0186-native-view-touch-arena.patch), `gestures/native_view.rs`):

| The touch | Whose |
|---|---|
| a tap, a long press | the view's; nothing behind it clicks |
| a drag past the slop, mostly along an axis the view keeps, or [towards an edge it can scroll to](#scrolls-over-a-shared-view) | the view's, for good |
| another drag, with a scroll container or a competing touch drag there | GPUI's: the view's touch is cancelled |
| any drag, with nothing around it to move | the view's |
| it lands on a moving scroller, or an ancestor claims touches as they start | GPUI's at once |
| anything, with both axes kept | the view's, except on a moving scroller |

GPUI has won once the dispatch returns `default_prevented`; the platform then cancels the view's touch and goes on
reporting it to GPUI.

- **iOS** (patch [0187](../patches/0187-ios-native-view-touches.patch)):
  [native-view-apple.md](native-view-apple.md#touches-on-ios).
- **macOS 27** (patch [0199](../patches/0199-macos-touches-over-native-views.patch)):
  [desktop-touch-macos.md](desktop-touch-macos.md#the-glue).
- **Android**: a `View` may also keep the drag itself ([native-view-android.md](native-view-android.md)).
- A backend outside the fork reads the scene: `scene.native_views[i].style` is a public `PaintNativeViewStyle` in device
  pixels (`corner_radii`, `corner_shape`, `stacking`, `pointer_input`, `group`).

## Scroll groups

`Window::with_native_view_scroll_group(Some(NativeViewScrollGroup { id, viewport, offset }), f)`, called in paint, makes
the views painted in `f` move as one. A backend with groups keeps a clip view per group and places each view in its
content, so a scroll step is one change however many views it holds: macOS and iOS (patch
[0184](../patches/0184-apple-native-views-over-and-in-groups.patch)), Windows (patch
[0185](../patches/0185-d3d11-native-view-groups.patch)), Android. Elsewhere the views are placed one by one. The holes
are always cut per view, from the frame's bounds. What to place and what only to scroll is decided once:
[native-view-placement.md](native-view-placement.md).

- On macOS a group's clip view is placed again when the window's height changes, as AppKit counts from the bottom.
- Only changes of `offset` mean something, not its value.
- A view keeps its group while it shows: changing it moves the view to another parent.
- A group is stacked as a whole, where its frontmost view is.

---
*Last updated: 2026-12-11 · Audited for Parallax 0.8.x*
*If you notice any outdated details or inconsistencies, please [raise an issue](https://github.com/xuckless/parallax/issues).*
