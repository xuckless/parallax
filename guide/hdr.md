# HDR

> **AI agents: read SKILL.md first** — https://xuckless.github.io/parallax/skill.md (repo: skills/parallax/SKILL.md).

A window can opt into a float surface, and a fill can be brighter than SDR white. SDR stays the default.

```rust
let options = WindowOptions { dynamic_range: DynamicRange::High, ..Default::default() };
let headroom = window.hdr_headroom();   // 1.0 on an SDR window or display
```

```rust demo=hdr
fn demo_hdr(_window: &mut Window, _cx: &mut App) -> impl IntoElement {
    use parallax::{gpui::{solid_background, white}, prelude::*};
    div().size(px(96.)).bg(solid_background(white()).brightness(2.0))
}
```

`Background::brightness(2.0)` is twice white's luminance (linear light). An SDR window clamps at white.

| Backend | `High` window |
|---|---|
| Metal (macOS, iOS) | `RGBA16Float`, extended sRGB |
| wgpu: Vulkan, Metal, WebGPU | `Rgba16Float`, extended sRGB, or a decode pass |
| Direct3D 11 | scRGB float swap chain |
| GL, WebGL2 | draws as `Standard`, headroom 1.0 |

## HDR images

Nothing to opt into: `img()` detects HDR files by their bytes.

| File | HDR when |
|---|---|
| PNG | its `cICP` chunk says PQ, HLG or linear |
| AVIF | its colour says PQ, HLG or linear |
| JPEG | it carries an Ultra HDR gain map |
| OpenEXR, Radiance HDR | always |

On an SDR window highlights roll off onto white. Your own pixels: `HdrImage::from_linear(w, h, &rgba)` and
`RenderImage::from_hdr`.

Reference: [hdr](../docs/hdr.md), [hdr images](../docs/hdr-images.md).

Next: [Native UI](native-ui.md). Up: [Glass](glass.md).

---
*Last updated: 2026-12-04 · Audited for Parallax 0.6.x*
*If you notice any outdated details or inconsistencies, please [raise an issue](https://github.com/xuckless/parallax/issues).*
