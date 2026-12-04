# 3D: `parallax-3d`

A plugin ([plugins/3d](../plugins/3d/src/lib.rs)) that shows 3D drawn with wgpu inside a GPUI layout. It is Option 2
of the 3D plan: the 3D draws into a surface of its own, a [native view](native-view.md) that GPUI shows through a
hole ([native-view-hole.md](native-view-hole.md)). No GPUI patch, no external-texture primitive (Option 3, later).
It keeps the plugin contract ([plugins.md](plugins.md)): it depends on `parallax` only.

```rust
let viewport = Viewport3d::new(LitCube::default(), window, cx);   // or the app's own Renderer
div().w(px(640.)).h(px(400.)).child(viewport.clone())             // it fills its parent
```

## The API

| Item | What it is |
|---|---|
| `Viewport3d::new(renderer, window, cx) -> Entity<Viewport3d>` | the view; `status()` (`Starting`, `Running(&AdapterInfo)`, `Failed(&Error)`), `frames()`, `view()` (the `NativeView`: label, background, input) |
| `trait Renderer` | `init(device, queue, format)`, `resize(SurfaceSize)`, `render(view, FrameTime) -> Next` (`Frame` animates, `Idle` waits for GPUI's next paint) |
| `LitCube` | the built-in renderer: wgpu's shadow example's cube and lights, its cube example's camera ([third_party/wgpu/PORTED.md](../third_party/wgpu/PORTED.md)) |
| `parallax_3d::wgpu` | GPUI's own wgpu (30), so a renderer and GPUI share one copy |
| `Error` | `View` (no native view here), `Surface`, `Adapter`, `Device` |

Any engine that takes a wgpu device can be the renderer: an app can drive Bevy (its `RenderCreation::Manual` with
the device and queue from `init`, at Bevy's wgpu version) from `render`.

## How it works

| Piece | What it does |
|---|---|
| [host.rs](../plugins/3d/src/host.rs) | per target, the platform view, attached with `NativeView::new`: `attach`, `poll` (can it draw now), `create_surface`, `BACKENDS` |
| [gpu.rs](../plugins/3d/src/gpu.rs) | one instance, adapter and device per viewport (async: the web's adapter is a promise); the surface follows `poll` (made, kept or dropped), is configured at the element's size, the renderer draws, the frame is presented |
| [frame.rs](../plugins/3d/src/frame.rs) | pure: the surface size (logical size × scale, rounded as GPUI rounds, shrunk to the device's largest texture keeping the aspect) and `FrameClock` (`Stopped` / `Running`: a frame's step is at most 100 ms, a pause resumes where it was) |
| [lib.rs](../plugins/3d/src/lib.rs) | `Stage` (`Starting`, `Running`, `Failed`); a canvas painted with the view draws the 3D in GPUI's paint, at this frame's bounds, so the 3D and the hole move in the same frame |

| Target | The view | wgpu |
|---|---|---|
| Wayland | a `wl_surface` on GPUI's connection (a subsurface of the window) | Vulkan |
| Windows | a DirectComposition visual on GPUI's device | DX12 (composition swap chain) |
| macOS, iOS | an `NSView` / `UIView` (wgpu adds its `CAMetalLayer`) | Metal |
| Android | a `SurfaceView` (API 28+); its `Surface` is valid only while shown, so the wgpu surface comes and goes | Vulkan, else GLES |
| Web | a `<canvas>` in the view's slot | WebGPU, else WebGL2 (wgpu's detection) |
| X11, XWayland | none: GPUI has no native views there, `status()` is `Failed(View)` | — |

The 3D presents in `Mailbox` where the surface offers it, else `Fifo` (`PRESENT_MODES`), never `Immediate`, which
tears on Metal; GPUI's frames set the pace. While the renderer returns
`Next::Frame`, GPUI draws a frame for each 3D frame (the window repaints); `Idle` stops both.

## Limits

- **Nothing GPUI draws blends over the 3D.** Opaque elements painted after the viewport cover it (the example's
  div); glass, a backdrop or a translucent element over it shows the hole's colour, not the 3D blurred or blended.
- **Clipping:** only the view's own rectangle. On Wayland a viewport cut by a scrolling container shows its whole
  frame squeezed into the visible part: a swap chain commits its own buffers, so GPUI's crop (set for buffers the app
  commits through `NativeViewBuffers`) does not apply. Keep viewports unclipped there.
- **One surface per viewport**, and one device per viewport: many small 3D views each cost a native view and a device.
- A resize rebuilds the swap chain each frame it changes size (Android's 3D frame rate halves while it resizes).
- Option 3 (an external texture in GPUI's scene) lifts the first three limits.

Checks and their results: [plugin-3d-checks.md](plugin-3d-checks.md).
