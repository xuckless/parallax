# Backdrop materials on Metal

How the Metal renderer (macOS, iOS) draws the backdrop materials of [material.md](material.md). Fork patch
[0152](../patches/0152-metal-backdrop-material.patch): `material.metal` (the shader) and `metal_backdrop.rs` (capture,
pyramid, plan) in `gpui-pre-apple`, ported from the owner's glass shader (private) @ 8bba8d9
([ledger](../third_party/owner-glass/PORTED.md)).

## A batch, step by step

1. **What it reads:** each backdrop's bounds clipped by its content mask, grown by its reach (`frost + depth +
   gap`), joined over the batch and clipped to the target, the origin on the deepest level's grid (as wgpu, so a
   pane moving over a still backdrop builds the same pyramid). Never the whole frame.
2. **Plan** (`plan()`, one row per case): off screen → skip; nothing under it changed since the last frame → reuse the
   kept pyramid (no capture, no blur, no pass split); otherwise → capture.
3. **Capture:** end the render pass, blit the rect out of the render target into the batch's pyramid, downsample
   (the owner's Dual Kawase step) only as deep as the batch's widest frost reads, resume with `MTLLoadAction::Load`.
4. **Draw:** one instanced draw of the batch's materials over their bounds, at the batch's depth.

"Nothing changed" is a key (`under_key`): the bytes of every primitive drawn before the batch that overlaps its
rect, chained after the earlier batches' keys (glass over glass). A video surface under it, or any path in the scene
(paths keep their bounds private), makes it capture every frame.

## Rules it keeps

- **No per-frame allocations:** one pyramid per batch (`n`-th batch of a frame reuses the `n`-th of the last), grown
  in 128 px steps only when a capture outgrows it. Level views are made with it.
- **Depth across a split:** the depth texture is memoryless on Apple GPUs, so it isn't stored. Each pass segment
  clears it and runs the opaque-quad prepass for its own quads (`quads_below`). This also keeps an opaque quad
  painted over a backdrop out of the colour it captures (render row "does not bleed").
- **Same picture as wgpu:** `material.metal` follows `shaders_material.wgsl` (patch 0151) line for line and passes
  the shared golden set ([material-goldens.md](material-goldens.md)) on macOS and the iOS simulator: mean CIE76 ΔE
  0.15–0.23 per row, worst pixel 1.6.
- **Units:** the shader works in device pixels (`uDpr` is 1); the rim's fixed widths (hairline, dark edge) are
  device pixels, so they stay hairlines at any scale.
- **Any reading batch:** `backdrop::reads` names what splits the pass: backdrops, and custom materials whose shader
  calls `backdrop` (patch 0154, [material-shaders.md](material-shaders.md)). Both take the same capture rect,
  pyramid slot, reuse key and opaque-prepass cut; a custom material is given the pyramid and its `PreludeCapture`.
- **Tiers:** `MetalRenderer::gpu_tier()`: Apple7 / Mac2 GPU families → High (Full), older → Low (Blur: frost and
  colour, no bend or rim).

## Route: capture from the drawable

Two routes were measured on pixl-mac (M2 Pro, `gpu_time`, 1170 × 2532 px, house glass at scale 3, median GPU ms per
frame). *Moving*: the stripes under the glass move every frame, so every frame captures. *Still*: the kept pyramid.

| Panes (1 batch) | drawable, moving | drawable, still | indirect, moving | indirect, still |
|---|---|---|---|---|
| 0 | 0.196 | — | 0.391 | — |
| 1 | 0.549 | 0.359 | 0.662 | 0.472 |
| 10 | 1.813 | 1.193 | 1.905 | 1.305 |

The drawable route (`framebufferOnly` off once a window shows a backdrop) wins at every row, so it is the only one
kept. The indirect frame pays a full-screen copy every frame. Per pane (510 × 360 px at scale 3): ≈ 0.35 ms for the
first (capture and blur), ≈ 0.14 ms each after it in the same batch (the material pass), ≈ 0.09 ms with the kept
pyramid. The iOS simulator numbers are in the patch's report only: the simulator runs on the Mac's GPU through a
translation layer and says nothing about phones.

## Running the checks

On a Mac, from `build/parallax-gpui/`:

```sh
cargo test -p parallax-gpui-apple --features test-support,objc2-core-video/CVBase --lib backdrop
cargo test -p parallax-gpui-apple --features test-support,objc2-core-video/CVBase,objc2-metal/objc2-core-foundation \
    --lib gpu_time -- --ignored --nocapture
```

The extra features fill gaps in the crate's own test build (upstream's tests need them too). `golden_rows` reads
`../../goldens/material` of the crate: link `build/goldens` to `../goldens` first. Both row tests write each image to `<temp dir>/backdrop-rows/` for comparing with the other backends' goldens. For the iOS
simulator, build with `--target aarch64-apple-ios-sim --no-run` and run the binary with `xcrun simctl spawn`.
