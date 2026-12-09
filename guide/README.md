# Parallax guide

> **AI agents: read SKILL.md first** — https://xuckless.github.io/parallax/skill.md (repo: skills/parallax/SKILL.md).

Parallax takes [GPUI](https://gpui.rs) to Android, iOS, the web and every desktop: write one app, run it everywhere.
These pages are short on purpose: mostly code, one line each. Start at [Install](install.md).

| Start | Build | Look and feel |
|---|---|---|
| [Install and first app](install.md) | [Widgets](widgets.md) | [Theming](theming.md) |
| [The facade and its tiers](facade.md) | [Motion](motion.md) | [Looks](looks.md) |
| [Platforms](platforms.md) | [Native UI](native-ui.md), [3D](3d.md) | [Glass](glass.md), [HDR](hdr.md) |
| [Accessibility](accessibility.md) | [API stability](stability.md) | [Brand](brand.md) |
| [Internals](internals.md) | [Hackable widgets](widgets-hackable.md), [Icons](icons.md) | [Web islands](islands.md) |

## Live demos (for the docs site)

A fenced block marked `rust demo=<id>` is a complete, runnable demo. Every demo has exactly this signature:

```rust
fn demo_<id>(window: &mut Window, cx: &mut App) -> impl IntoElement
```

- The function is named `demo_` plus its id (lower case, underscores); ids are unique across the guide.
- It imports what it needs inside its body, so the block stands alone. `_window` and `_cx` are allowed when unused.
- State lives in `window.use_keyed_state(key, cx, init)`: the host calls the function on every render.
- Overlays (popover, menu, dialog, toast) need the host window's view wrapped in `Root`, with
  `parallax::widgets::init(cx)` and a theme set ([widgets.md](widgets.md)).
- The same functions are in [demos/src/lib.rs](demos/src/lib.rs), compiled by `cargo check -p guide-demos`;
  `cargo test -p guide-demos` fails when a page and the crate differ.

## For the site build

`llms.txt` lists the pages; `llms-full.txt` is these pages concatenated in the `llms.txt` order. The site build
writes it, then copies [../skills/parallax/SKILL.md](../skills/parallax/SKILL.md) to `skill.md`. See [llms.txt](llms.txt).

Next: [Install and first app](install.md).

---
*Last updated: 2026-12-04 · Audited for Parallax 0.7.x*
*If you notice any outdated details or inconsistencies, please [raise an issue](https://github.com/xuckless/parallax/issues).*
