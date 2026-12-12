# Native views: shape, layer, touches and scroll groups

Part of [native-view.md](native-view.md). `view.styled(NativeViewStyle { .. })` paints a native view with a shape, on a
side of GPUI's content, and says who hears its touches (patch [0180](../patches/0180-native-view-style.patch), core's
`window/native_view_style.rs`). The default is what a plain `NativeView` always was: square, beneath, the window's
touches. Inlays map their own `Shape` to it in [paint.rs](../plugins/inlay/src/paint.rs).

| Field | Values | Where it works |
|---|---|---|
| `corner_radii`, `corner_shape` | per corner, circular or continuous | every target cuts the hole to it ([native-view-hole.md](native-view-hole.md)); the mouse must be inside it too |
| `layer` | `Under` (the hole), `Over` (above GPUI's content, no hole) | `Over`: macOS, iOS (`PlatformWindow::shows_native_views_over`). Elsewhere it is painted as `Under` |
| `input` | `Window`, `PassThrough`, or `View { claims_horizontal, claims_vertical }` | [below](#input) |

## Input

| `input` | iOS, Android | macOS, web | Windows, Wayland |
|---|---|---|---|
| `Window` (default) | the window's | the view's | the window's |
| `PassThrough` | the window's | the window's | the window's |
| `View` | [shared](#touches-a-view-shares-with-gpui) | the view's | the window's |

`PassThrough` is for a view that only shows something, such as a video or a camera preview: it takes no pointer input
anywhere, so an `on_click` on its element or around it works on every target. Inlay kinds with `input = "app"` use it.

## Over

The container goes above GPUI's view, clipped to the shape, and is placed in the same Core Animation transaction. With
only `Over` views GPUI's layer stays opaque. Glass (`UIGlassEffect`) samples what is beneath the container, so the
container gets the least clip the shape needs (gpui_platform_apple's `native_view_layer.rs`): none for an unclipped
square, one `cornerRadius` for equal corners. Corners of several radii, or a content mask cutting a rounded view, need
a `mask` layer, and glass under a mask has nothing to sample: avoid both for glass. GPUI elements painted after an
`Over` view do not cover it.

## Touches a view shares with GPUI

With `input: View`, iOS gives a touch to the view and to GPUI (`TouchEvent::native_view`), and core decides
(patch [0186](../patches/0186-native-view-touch-arena.patch), `gestures/native_view.rs`):

| The touch | Whose |
|---|---|
| a tap, a long press | the view's; nothing behind it clicks |
| a drag past the slop, mostly along a claimed axis | the view's, for good |
| a drag along a free axis, with a scroll container or a competing touch drag there | GPUI's: the view's touch is cancelled |
| any drag, with nothing around it to move | the view's |
| it lands on a moving scroller, or an ancestor claims touches as they start | GPUI's at once |
| anything, with both axes claimed | the view's, except on a moving scroller |

GPUI has won once the dispatch returns `default_prevented`; the platform then cancels the view's touch and goes on
reporting it to GPUI.

- **iOS** (patch [0187](../patches/0187-ios-native-view-touches.patch)): [native-view-apple.md](native-view-apple.md#touches-on-ios).
- **Android** decides in its own touch dispatcher, by the claims alone ([native-view-android.md](native-view-android.md)).
- A backend outside the fork reads the scene: `scene.native_views[i].style` is a public `PaintNativeViewStyle` in device
  pixels (`corner_radii`, `corner_shape`, `layer`, `input`, `group`).

## Scroll groups

`Window::with_native_view_group(Some(NativeViewGroup { id, viewport, offset }), f)`, called in paint, makes the views
painted in `f` move as one. A backend with groups keeps a clip view per group and places each view in its content, so a
scroll step is one change however many views it holds: macOS and iOS (patch
[0184](../patches/0184-apple-native-views-over-and-in-groups.patch)), Windows (patch
[0185](../patches/0185-d3d11-native-view-groups.patch)), Android. Elsewhere the views are placed one by one. The
holes are always cut per view, from the frame's bounds. What to place and what only to scroll is decided once:
[native-view-placement.md](native-view-placement.md).

- On macOS a group's clip view is placed again when the window's height changes, as AppKit counts from the bottom.
- Only changes of `offset` mean something, not its value.
- A view keeps its group while it shows: changing it moves the view to another parent.
- A group is stacked as a whole, where its frontmost view is.

---
*Last updated: 2026-12-11 · Audited for Parallax 0.8.x*
*If you notice any outdated details or inconsistencies, please [raise an issue](https://github.com/xuckless/parallax/issues).*
