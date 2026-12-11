# The facade and its three tiers

> **AI agents: read SKILL.md first** — https://xuckless.github.io/parallax/skill.md (repo: skills/parallax/SKILL.md).

Apps depend on one crate, `parallax`. Never name `parallax-gpui*` or a crate behind it: one `parallax` version pins
a tested set.

```toml
[dependencies]
parallax = "0.8"
```

## The three tiers

| Tier | What | Crates |
|---|---|---|
| **Core** | The GPUI fork, the platform backends and tables, extension traits, the facade and the CLI | `parallax`, `parallax-gpui*`, `parallax-platform`, `parallax-android`, `parallax-ios`, `parallax-web`, `parallax-ext`, `cargo-parallax` |
| **Essentials** | Everyday widgets, motion, icons, and the looks as theme data | `parallax-widgets`, `parallax-motion`, `parallax-icons`, `parallax-presets` |
| **Plugins** | Features added on the facade; native OS UI and 3D | `parallax-native-ui`, `parallax-3d` |

Each crate's exact public API: [docs.rs/parallax](https://docs.rs/parallax), [parallax-widgets](https://docs.rs/parallax-widgets),
[parallax-motion](https://docs.rs/parallax-motion), [parallax-platform](https://docs.rs/parallax-platform),
[parallax-presets](https://docs.rs/parallax-presets), [parallax-native-ui](https://docs.rs/parallax-native-ui),
[cargo-parallax](https://docs.rs/cargo-parallax); the checked-in snapshots are [api/](../api/).

Core and Essentials move with `parallax` in lockstep. Plugins keep their own release train
([stability.md](stability.md)). A plugin or `parallax-presets` is a separate dependency: the facade does not
re-export it.

## What the facade holds

| Path | What |
|---|---|
| `parallax::gpui` | GPUI, whole and not wrapped |
| `parallax::widgets` | widgets and the `Theme` ([widgets.md](widgets.md)) |
| `parallax::motion` | curves, springs, navigator ([motion.md](motion.md)) |
| `parallax::platform` | target and behaviour tables ([platforms.md](platforms.md)) |
| `parallax::ext` | extension traits on GPUI elements |
| `parallax::prelude` | GPUI's prelude, common widgets and theme, `run` |
| `parallax::run`, `android_main!`, `set_gesture_tuning`, `Error` | entry points |

```rust
use parallax::prelude::*;                 // div(), px(), Button, Theme, ...
use parallax::widgets::{Slider, Select};  // the rest of the widgets
use parallax::gpui::BackdropMaterial;     // anything in GPUI
```

Errors are typed: `parallax::Error` from `run`, one enum per crate, no panics in library code.

Next: [Widgets](widgets.md), [Stability](stability.md), [Internals](internals.md).

---
*Last updated: 2026-12-09 · Audited for Parallax 0.8.x*
*If you notice any outdated details or inconsistencies, please [raise an issue](https://github.com/xuckless/parallax/issues).*
