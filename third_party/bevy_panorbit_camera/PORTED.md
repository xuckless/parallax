# Code ported from bevy_panorbit_camera

[Plonq/bevy_panorbit_camera](https://github.com/Plonq/bevy_panorbit_camera) is `MIT OR Apache-2.0` (see `LICENSE-APACHE` and
`LICENSE-MIT` here). Parallax uses it under Apache-2.0; the credit is in `NOTICE`. Pinned: `0.36.0` from crates.io, commit
`09f2cdf7df7745efefab7054b8ed96e75d3be06a`. When its maths changes, compare these files and port the fixes.

| Source | Version | Parallax path | Kind (port / oracle) | Dropped parts |
|---|---|---|---|---|
| `src/lib.rs`, `src/util.rs`, `src/input.rs` | 0.36.0 | `plugins/3d/src/orbit.rs` | port (maths) | Bevy's components, systems and input, other axes than y. Changed: a pinch zooms by the ratio of the fingers' distance, not by pixels; the smoothed focus snaps in every axis, not in x alone |
