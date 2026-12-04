# HDR: colours brighter than white

Fork patch [0160](../patches/0160-hdr-core-apple.patch) adds high dynamic range to GPUI: a window can opt into a float
surface, and a fill can be brighter than SDR white. SDR stays the default, so existing windows draw exactly as
before. wgpu and Direct3D 11 surfaces come in patch 0161, HDR images in 0162 ([hdr-images.md](hdr-images.md)). The facts behind the routes are in the
Phase 10 audit (§8).

## Using it

```rust
use parallax::gpui::{DynamicRange, WindowOptions, solid_background, white};

let options = WindowOptions { dynamic_range: DynamicRange::High, ..Default::default() };
// In render: twice SDR white's light, shown up to what the display can give.
div().bg(solid_background(white()).brightness(2.0))
// How far past white this window can show now (1.0 = SDR window, display or renderer).
let headroom = window.hdr_headroom();
```

- **`Background::brightness(f32)`** scales the fill's *linear* light: 2.0 is twice white's luminance. It works on
  solids, gradients and patterns, in the quad and path passes. The default is 1.0, which changes nothing. Values
  below 1 dim the fill, and a negative value counts as 0. An SDR window clamps the fill at white.
- **`WindowOptions::dynamic_range`** is `Standard` (the default) or `High`. Where the renderer has no float surface
  (GL, WebGL2, a backend before 0161), a `High` window draws as `Standard` and reports headroom 1.0.
- **`Window::hdr_headroom()`** is `DynamicRange::headroom(display headroom)`: always 1.0 for a `Standard` window,
  and never below 1. It is read live, so read it while painting, for example to cap a glow at the headroom.

## How it draws

| Backend | `Standard` | `High` | Headroom from |
|---|---|---|---|
| Metal (macOS, iOS 16+) | `BGRA8Unorm` | `RGBA16Float`, extended sRGB (extended Display P3 with `use_display_p3`), `wantsExtendedDynamicRangeContent` | `NSScreen.maximumExtendedDynamicRangeColorComponentValue` / `UIScreen.currentEDRHeadroom` |
| wgpu, Direct3D 11 | as today | patch 0161 | patch 0161 |
| Test platform | — | — | `TestWindow::set_display_headroom` |

- **Blending is unchanged.** Extended sRGB is gamma encoded like the SDR surface, so GPUI keeps blending in gamma
  space. Metal's shaders scale the encoded colour by `brightness^(1/2.2)` (GPUI's 2.2 gamma). wgpu's shaders work in
  linear light and scale by `brightness`.
- **One surface format per renderer.** `metal_hdr.rs` in `gpui-pre-apple` (added by the patch) maps
  (range, Display P3) to the layer, one table row per pair. Every pipeline,
  the backdrop pyramid and custom-material pipelines take its pixel format. A capture is a blit, so the pyramid
  holds the target's format.
- **Backdrop materials stay SDR materials.** The glass shaders (Metal, WGSL, HLSL) clamp their output at white,
  as an 8-bit target does, so on a float surface the glass looks the same: it passes the shared goldens there.
  HDR content seen through glass shows at white. Custom material shaders are not clamped.

## Checks

- Core rows: `scripts/patch-test.sh hdr` (`brightness_rows`, `headroom_rows`, `a_window_reports_its_headroom`).
- Metal rows on a Mac, from `build/parallax-gpui/`, with `build/goldens` linked to `../goldens` as in
  [material-metal.md](material-metal.md):
  `cargo test -p parallax-gpui-apple --features test-support,objc2-core-video/CVBase --lib -- metal_hdr backdrop custom_material`.
  `metal_hdr::tests::brightness_rows` reads fills back from a float target (`render_scene_to_rgba_f32`) and from an
  SDR one: brightness 2 reads 2^(1/2.2) ≈ 1.37 on the float target and 1.0 on SDR. `golden_rows` and
  `custom_materials_read_the_backdrop` run on both surfaces.
- By eye (owner, on an EDR Mac or iPad): a `High` window with fills at brightness 1, 2 and 4 side by side shows
  them brighter step by step up to the headroom. The same window set to `Standard` shows all three as one white,
  and SDR content looks the same in both.
