# parallax-native-ui

Renamed: use [`parallax-system`](https://crates.io/crates/parallax-system).

This crate only re-exports `parallax-system`, so apps written against the old name keep compiling for one release
line. To move over, change the dependency and every `parallax_native_ui` path to `parallax_system`
(see docs/migrations/0.9.md in the [repository](https://github.com/xuckless/parallax)).
