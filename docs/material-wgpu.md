# Backdrop materials on wgpu

How the wgpu renderer (Linux, Android, the web) draws `PrimitiveBatch::Backdrops`: fork patch
[0151](../patches/0151-wgpu-backdrop-material.patch). The types, the tier table and the scene order are in
[material.md](material.md). The shader is ported from the owner's glass shader (private) @ 8bba8d9
([ledger](../third_party/owner-glass/PORTED.md)).

## Files

| File (in `gpui-pre-wgpu/src/`) | What |
|---|---|
| `wgpu_renderer/backdrop.rs` | the frame plan, the capture, the blur pyramid, the off-screen frame; its pure tables and their tests |
| `shaders_material.wgsl` | the material (`fs_backdrop`), one pyramid step (`fs_backdrop_build`), the off-screen blit |
| `shaders_material_storage.wgsl`, `shaders_material_webgl.wgsl` | `load_backdrop` over each instance transport |
| `wgpu_renderer.rs` | hooks: the `Backdrops` arm, `begin_frame_pass`, `RenderTarget`, `gpu_tier`, `COPY_SRC` on the surface |

## A frame

1. `BackdropRenderer::prepare` walks the batches once. Each `Backdrops` batch gets a capture rect: the union of its
   backdrops' `reach_bounds()`, clipped to the frame, its origin on the grid of its deepest level (so a pane moving
   over a still picture builds the same pyramid). Its levels come from its deepest frost (`levels_for`, at most 7).
2. A second walk hashes, per batch, every primitive drawn under its rect before it (bytes without draw order) and
   the hashes of earlier batches there. A batch whose pyramid still holds that hash, rect and enough levels
   **reuses** it; otherwise it **captures**. Off screen it **skips**. One table: `action`.
3. The opaque prepass stops at the first capture (`GlobalParams.opaque_cut`); later opaque quads draw in their
   batches. So no quad painted over a backdrop is in its capture ("opaque above" golden row).
4. At a capturing batch the pass ends, the rect is copied into level 0, each level is one Dual Kawase draw into the
   next mip (viewport = what was captured), and the pass resumes with `LoadOp::Load`. Depth restarts: nothing after
   a capture can sit behind a prepass quad, so depth is never stored. A reusing batch draws without a split.
5. Surfaces without `COPY_SRC` (GL, WebGL2) draw a capturing frame into `backdrop_indirect_frame` and blit it on at
   the end. A frame that only reuses draws straight onto the surface.

Pyramids (one per batch slot), the off-screen frame and the uniform slots persist and only grow: once warm, a frame
allocates nothing of its own. Tiers: `gpu_tier` (one table) gives Full on Vulkan, Metal, D3D12, WebGPU and Blur on
GL, WebGL2 and software adapters; Blur skips refraction, dispersion and the rims.

## Numbers

GPU time per frame and per pane, measured with [`backdrop-bench`](#measure): see the table in the patch's lane report
until it moves here with the CI row.

## Tests

`scripts/patch-test.sh backdrop` ([patch-tests.md](patch-tests.md)) runs on the host's Vulkan:
`backdrop_golden_rows` ([material-goldens.md](material-goldens.md)), `an_indirect_frame_draws_what_a_copied_one_does`,
`an_opaque_quad_above_glass_does_not_bleed`, `a_pyramid_is_reused_while_nothing_under_it_changes`,
`backdrop_shaders_are_valid_wgsl` (both transports), `gpu_tier_rows`, and `backdrop.rs`'s tables. GL is checked on
the Android emulator and WebGL2 in the browsers.

## Not yet

Pulses, held-touch light, groups (smooth union), layers, ink and water (Wave 24); a tilt-driven light (one constant
now); separate captures for far-apart panes of one batch (today one union rect).
