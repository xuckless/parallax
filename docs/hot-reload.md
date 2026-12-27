# Hot reload

Edit a view's code, save, and the running app shows the change with its state kept.
[`cargo parallax dev`](cli-dev.md) does all of this page for you, and has the measured times. This is upstream GPUI's own hot reload ([`hot_reload.rs`](../upstream/gpui/src/hot_reload.rs), Zed PR #65738), built on Dioxus's
[`subsecond`](https://github.com/DioxusLabs/dioxus/tree/main/packages/subsecond). Parallax only exposes it as the
facade feature `hot-reload` ([Cargo.toml](../crates/parallax/Cargo.toml)).

## Use it by hand

1. Install the `dx` CLI at exactly the version of GPUI's pinned `subsecond` (`=0.7.10` in
   [upstream/gpui/Cargo.toml](../upstream/gpui/Cargo.toml)): `cargo install dioxus-cli --version 0.7.10 --locked`.
2. Run the app under it, with the feature on:

   ```sh
   DX_TELEMETRY_ENABLED=false dx serve --hot-patch --linux -p my-app --features parallax/hot-reload --interactive false
   ```

   Use `--macos` or `--windows` on those hosts.

## How it works

- `dx` builds the app once with its own linker settings, then on each save rebuilds the changed crates into a small patch
  library and sends its jump table over a websocket.
- GPUI wraps every view's `render` in a `subsecond::HotFn`. It applies each patch on the main thread between updates,
  then refreshes every window. The next frame calls the new code; views keep their state.
- Without `dx` running, the feature only logs a warning.

## Limits

- Only the modules of the app's own binary: `dx` 0.7.10 never rebuilds that package's library for a patch, and says
  "Hot-patching" all the same ([what to do](cli-dev.md#code-patched-or-built-again)).
- Only function bodies. A change to a struct's layout, a function's signature or a static needs a restart (`dx`
  restarts it).
- Thread-locals in patched crates reset on each patch. Each patch stays loaded, so a long session grows; restart now and
  then.
- Debug builds on macOS, Linux, Windows and iOS (simulator) only: upstream gates the dependencies. Android and the web
  rebuild instead.

---
*Last updated: 2026-12-26 · Audited for Parallax 0.11.x*
*If you notice any outdated details or inconsistencies, please [raise an issue](https://github.com/xuckless/parallax/issues).*
