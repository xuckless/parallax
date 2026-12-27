# Code ported from Quill

[Quill](https://github.com/shinycake/quill) (copyright 2026 shinycake) vendors GPUI with patches of its own under
`third_party/gpui*`. The repository is MIT; those crates are Apache-2.0, as GPUI is (`LICENSE-APACHE` here, theirs, the same
text as GPUI's; their `Cargo.toml` and `THIRD_PARTY.md` say so too). Parallax uses them under Apache-2.0; the credit is in
`NOTICE`. Pinned: `b821a22dc51217878afd5379b8a04d356a2b8331`.

Sync rule: delete the patch once GPUI has rounded masks of its own. Until then, look here for fixes on a GPUI sync.

| Quill path | Commit | Parallax path | Kind (port / oracle) | Dropped or changed |
|---|---|---|---|---|
| `third_party/gpui/src/scene/rounded_mask.rs` | `b821a22` | `patches/0244-rounded-content-masks.patch` (`gpui/src/rounded_mask.rs`) | port | the counter of crossing shapes. Changed: continuous corners as a negative radius; shapes that share a corner merge; of two that cross, the wider corner wins |
| `third_party/gpui*` (the scene, style, window and shader changes) | `b821a22` | `patches/0244-rounded-content-masks.patch` (`scene.rs`, `style.rs`, `window.rs`, the WGSL, MSL and HLSL shaders) | port | the opt-in: every rounded element with hidden overflow clips. Added: paint transforms, live images, backdrops, custom materials, native view holes |
