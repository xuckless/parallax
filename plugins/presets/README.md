# parallax-presets

Renamed: use [`parallax-looks`](https://crates.io/crates/parallax-looks).

This crate only re-exports `parallax-looks`, so apps written against the old name keep compiling for one release
line. To move over, change the dependency and every `parallax_presets` path to `parallax_looks`
(see docs/migrations/0.9.md in the [repository](https://github.com/xuckless/parallax)).
