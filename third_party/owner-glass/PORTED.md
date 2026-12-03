# Ported from the owner's glass shader (private)

The owner's glass shader (private) @ 8bba8d9 is the Parallax owner's own code, contributed under Apache-2.0 (owner
decision Q10, Wave 22). Its location is never written in the repo. Cite it only as "the owner's glass shader
(private) @ 8bba8d9". Ports keep its parameter names, defaults and comments. Rows follow AGENTS.md porting rules 4
and 10.

| Source file | Commit | Parallax path | Kind (port / oracle / pattern) | Dropped parts |
|---|---|---|---|---|
| `engine.ts` (`Pane` and its comments, `pane()` defaults, the global `grain` default), `widgets.ts` (`GLASS` house finish) | `8bba8d9` | `patches/0150-backdrop-material-core.patch` (`gpui-pre/src/material.rs`: `BackdropMaterial` rows, `glass()`, `clear()`, `frosted()`) | port (TypeScript → Rust) | the shader itself (renderer patches 0151–0153); `x/y/w/h` and `r` (the element's bounds and corner radii), `shadow` (GPUI's box shadows), `layer` (scene order). `grain` moves from a global to a per-material field. Added: `luminosity` (an acrylic's luminosity opacity), `opacity` (element opacity) and `fallback` (the Solid tier) |
| `shader.ts` (`FRAG` modes 2 build and 0 glass: `sdgBox`, `bend`, `hit` for one pane, `tent`, `back`, `finish`; `engine.ts`'s `pyramid()` level count and `lightDir` default) | `8bba8d9` | `patches/0153-directx-backdrop-material.patch` (`gpui-pre-windows/src/material.hlsl`, `directx_renderer/backdrop_plan.rs`'s `MAX_LEVELS`) | port (GLSL → HLSL SM 4.1) | mode 1 plain (the scene draws the backdrop), `field`'s smooth union of 16 panes and `uMerge` (one pane per instance), the shadow, pulses, held touch and lamp (`lit`, `uGlow`), `sdgDrop`/wet, wear, ink, the drawn shape and morph, `stain()`'s overlap product (one pane's stain only), layers 1+ and `uTop`/`uTopClear`, `uFlip`, `tone()`. Added: per-corner radii, `luminosity` (W3C `SetLum`), the Blur tier, clamping reads to the captured rect |
