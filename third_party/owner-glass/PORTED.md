# Ported from the owner's glass shader (private)

The owner's glass shader (private) @ 8bba8d9 is the Parallax owner's own code, contributed under Apache-2.0 (owner
decision Q10, Wave 22). Its location is never written in the repo. Cite it only as "the owner's glass shader
(private) @ 8bba8d9". Ports keep its parameter names, defaults and comments. Rows follow AGENTS.md porting rules 4
and 10.

| Source file | Commit | Parallax path | Kind (port / oracle / pattern) | Dropped parts |
|---|---|---|---|---|
| `engine.ts` (`Pane` and its comments, `pane()` defaults, the global `grain` default), `widgets.ts` (`GLASS` house finish) | `8bba8d9` | `patches/0150-backdrop-material-core.patch` (`gpui-pre/src/material.rs`: `BackdropMaterial` rows, `glass()`, `clear()`, `frosted()`) | port (TypeScript → Rust) | the shader itself (renderer patches 0151–0153); `x/y/w/h` and `r` (the element's bounds and corner radii), `shadow` (GPUI's box shadows), `layer` (scene order). `grain` moves from a global to a per-material field. Added: `luminosity` (an acrylic's luminosity opacity), `opacity` (element opacity) and `fallback` (the Solid tier) |
