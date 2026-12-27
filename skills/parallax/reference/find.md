# Find exact names, examples and docs

Up: [SKILL.md](../SKILL.md) · See also: [crates](crates.md), [widgets](../app/widgets.md), [moving to 0.11](../../../docs/migrations/0.11.md)

- Exact public API: `api/parallax.txt`, `api/parallax-widgets.txt`, `api/parallax-motion.txt`, `api/parallax-router.txt`,
  `api/parallax-platform.txt`, `api/parallax-icons.txt`, `api/parallax-looks.txt`, `api/parallax-system.txt`,
  `api/parallax-style.txt`
  (one line per item).
- docs.rs: https://docs.rs/parallax, https://docs.rs/parallax-widgets, https://docs.rs/parallax-motion,
  https://docs.rs/parallax-platform, https://docs.rs/parallax-icons, https://docs.rs/parallax-looks,
  https://docs.rs/parallax-system, https://docs.rs/parallax-style, https://docs.rs/parallax-inlay (and `-controls`,
  `-app-bars`, `-web-view`, `-video`, `-map`, `-camera`, `-pdf`, `-pay-button`), https://docs.rs/parallax-passkeys,
  https://docs.rs/parallax-3d, https://docs.rs/cargo-parallax
- Working code: `examples/hello-app` (the ten-line `parallax::app`), `examples/hello` (app with `parallax::run`),
  `examples/router` (pages, links), `examples/widgets` (every widget), `examples/motion`, `examples/inlay-wheel` (an app's own inlay), `examples/native-islands`
  (Parallax in a SwiftUI and a Compose app), `examples/demo` (a whole product-like app), `examples/native-view`,
  `examples/services-demo`, `examples/plugin-hello`, `plugins/3d/example`, `plugins/animated-svg/example`.
- Upgrading: `cargo parallax upgrade`, then [migrations/0.11.md](../../../docs/migrations/0.11.md) (from 0.8:
  [0.9](../../../docs/migrations/0.9.md) first).
- Internals (contributors only): [docs index](../../../docs/README.md); rules: [AGENTS.md](../../../AGENTS.md).
- Each guide page that shows a widget has a runnable snippet: a block marked `rust demo=<id>` with the signature
  `fn demo_<id>(window: &mut Window, cx: &mut App) -> impl IntoElement`.

## Checking a widget (contributors)

`cargo run -p widget-harness` (flags `--switch`, `--glass`) shows a generic widget on a blueprint canvas with rulers, a
loupe, part bounds, a scrubbable motion timeline and an alignment report that checks every number, overrides included.
Use it to judge a widget's pixels and motion, not a screenshot. [widget-harness.md](../../../docs/widget-harness.md).
