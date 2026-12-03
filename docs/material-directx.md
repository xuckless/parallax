# Backdrop materials on Direct3D 11

How the Windows renderer draws `PrimitiveBatch::Backdrops` ([material.md](material.md) has the types, tiers and
scene order). Fork patch [0153](../patches/0153-directx-backdrop-material.patch): `material.hlsl` (the shader, ported
from the owner's glass shader (private) @ 8bba8d9, [ledger](../third_party/owner-glass/PORTED.md)),
`directx_renderer/directx_backdrop.rs` (acting) and `directx_renderer/backdrop_plan.rs` (deciding, plain values).

## One batch, step by step

| Step | What | Cost rule |
|---|---|---|
| capture | `CopySubresourceRegion` of the batch's union of `reach_bounds()` from the back buffer into level 0 of a scratch texture, at its top-left | reach rect only |
| pyramid | each mip level drawn from the one above (Dual Kawase: 4 × centre + 4 diagonal taps, / 8), one render-target switch per level, no depth; up to 7 levels, as deep as the owner's for the captured size | blur on downsampled copies |
| material | back buffer and depth rebound, viewport depth set to the batch's; every backdrop of the batch in one instanced draw, reading the whole mip chain | one pyramid per batch |
| skip | the pyramid keeps the key it was built from; a batch with the same key draws its materials without capturing or blurring | skip when unchanged |

The scratch texture is the target's size with a view per mip level, made on the first backdrop and again on resize:
nothing is allocated per frame. Reads clamp to the captured rect at every level, as the owner's `CLAMP_TO_EDGE` does
at its backdrop's edge.

**The key** hashes the instance rows of every batch drawn before (`Behind` in `directx_backdrop.rs`), the captured
rect, the target size and the clear colour. Only frames with backdrops hash. Paths and native view holes draw from
more than their rows, so a frame with one before the batch has no key and captures again. One pyramid serves one
batch at a time: a window with two backdrop batches captures both every frame.

**Opaque quads.** The opaque pass draws ahead of every batch, so an opaque quad painted over glass would be in the
back buffer when the glass copies it, and bleed into the blur. `backdrop_plan::opaque_quad_limit` stops the pass at
the first backdrop batch (`GlobalParams.opaque_quad_limit`); later opaque quads draw in their own batch. Depth needs
nothing more: the depth buffer stays bound across the copy, and the pyramid passes bind none.

## The shader

`material.hlsl` is included at the end of `shaders.hlsl`, so it shares its structs, helpers and registers, and
build.rs compiles two more modules, `backdrop_material` and `backdrop_pyramid`, SM 4.1 like the rest (fxc in
release builds, `D3DCompileFromFile` in debug). Lengths are device pixels (`uDpr` = 1).

| Tier | Draws |
|---|---|
| Full | per-corner rounded box and normal, bezel height profile (circular arc ↔ squircle by `soft`), Snell at two faces and the air gap, dispersion, frost, grain, saturation, luminosity, milk, stain, dark rim, rim light |
| Blur | frost, grain, saturation, luminosity, milk, stain |

`luminosity` is W3C Compositing's luminosity blend (`SetLum`) toward `tint`, mixed by the field: the acrylic recipe's
luminosity layer. Dropped from the owner's shader: pane unions and layers (one pane per instance; groups are patch
0146's), the shadow (GPUI's box shadows), pulses, touch and lamp light, ink, wet, wear and drawn shapes.

## GPU tier

`DirectXRenderer::gpu_tier`, read by the window's `PlatformWindow::gpu_tier` every frame: `High` on a hardware
adapter at feature level 11_0 and up, `Low` on WARP and at feature level 10_1 (`backdrop_plan::gpu_tier`, one row
per input pair). CI's runners have only WARP, so a window there draws the Blur tier.

## Acrylic as a parameter row

The Windows 11 acrylic recipe (microsoft-ui-xaml `AcrylicBrush`, MIT, [ledger](../third_party/winui/PORTED.md)) is a
row of the same material: `frosted(30.)` (its blur radius), `luminosity` = TintLuminosityOpacity, `milk` = the
effective TintOpacity, `tint` = TintColor, `fallback` = FallbackColor. Its 2 % noise texture has no field; `grain`
jitters the blur instead. The in-app default (light: #FCFCFC, opacity 0, luminosity 0.85) is a test row.

## Tests

- Any host: `backdrop_plan.rs`'s rows through [patch-test.sh](../scripts/patch-test.sh)'s `windows-pure` crate.
- Windows: `directx_backdrop/tests.rs`, drawn by the real renderer into an offscreen composition swap chain on the
  first adapter. Rows: one per material feature (frost, clear, bend, rim, grain, saturation, luminosity, milk, Blur
  tier, opacity, corners, acrylic), the opaque quad that must not bleed, and pyramid reuse. `gpu_time_per_frame_and_per_element`
  prints GPU time from timestamp queries at 0, 1 and 10 panels, every frame recaptured or reused.
  CI's windows row runs them ([ci.md](ci.md)):

```sh
cargo test --manifest-path build/parallax-gpui/Cargo.toml -p parallax-gpui-windows --features test-support \
  --lib directx_backdrop --target-dir target/parallax-gpui -- --nocapture --test-threads=1
```
