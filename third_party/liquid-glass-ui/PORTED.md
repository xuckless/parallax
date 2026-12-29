# Ported from Liquid Glass UI

[Liquid Glass UI](https://github.com/bilalgursen/liquid-glass) @ `64e81488d06060c6e5d3a4625a25d8fcf31afc0b` (MIT, copyright 2026 Bilal
Abdullah Gürşen). It carries code of [unzoid/liquid-glass](https://github.com/unzoid/liquid-glass) @ `918891d` (MIT, copyright 2026 Glass
HQ, unzoid, ktiays). Second source: [GPUI-Glass](https://github.com/unzoid/GPUI-Glass) @ `d0612671b470b5ab8b3bb7aa4e7eb5cc29d70015` (MIT,
copyright 2026 unzoid, ktiays), the same family for GPUI. All notices are in [LICENSE](LICENSE).

**Not to be ported:** `glass-gather.ts` and `glass-sweep.ts`. They are glimm's, whose licence could not be found.

| Source file | Commit | Parallax path | Kind (port / oracle / pattern) | Dropped or changed |
|---|---|---|---|---|
| `engine.ts` (the faces' values: clear, tinted, frosted, and what each is over a busy page), `glass-adapt.ts` (blur 3 over text) | `64e8148` | `patches/0290-liquid-glass-record.patch` (`gpui/src/material_liquid.rs`) | port (TypeScript → Rust) | the hybrid face; reading the page to pick a state (the app says it). Changed: washes chosen for a label's contrast, the frosted finish is the owner's glass shader's |
| `engine.ts` (its shader: the bend along the normal of a rounder box, red and blue `0.35 × dispersion` further and nearer) | `64e8148` | `patches/0291-liquid-glass-wgpu.patch`, `0292-liquid-glass-metal.patch`, `0293-liquid-glass-d3d11.patch` | port (GLSL → WGSL, MSL, HLSL) | the mirrored band, three shaded bands, bounce light, page snapshots, 32-tap frost. Changed: the bend's slope stays below 1, so it cannot fold; the tint absorbs |
| `engine.ts` (`MOTION`: press, hover, slide), `glass-popup.tsx` (`MORPH`), `glass-tab-bar-motion.ts` (the bar's settle), `glass-slider.tsx` (how far a held thumb grows) | `64e8148` | `crates/widgets/src/glass_motion.rs` | port (the numbers) | the stepper (parallax-motion's springs), droplets and buds. Changed: popups close quicker than they open |
