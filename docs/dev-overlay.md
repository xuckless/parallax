# The dev overlay

Part of the [layout inspector](inspector.md)'s side panel, debug builds only. Best under [`cargo parallax dev`](cli-dev.md):
the frames and the semantics tree come from the `inspect` feature it turns on ([cli-inspect.md](cli-inspect.md)).

Open the inspector (Ctrl/Cmd+Shift+I, Alt+Shift+I on the web):

| Part | Shows | Read from |
|---|---|---|
| Bars | the last 112 frames' drawing time; the line is the budget (one refresh, 16.7 ms where the display does not tell), red is over it | the counts of `inspect frames` |
| Layout | the element picked with **Pick an element**, its style to edit; the stacks' padding and gaps | GPUI's inspector |
| Semantics | what a screen reader is told, a row per node with its box over the app; click a row to fill its box | the tree of `inspect tree` |
| Tokens | every token of the theme; click one to change it | [theme-file.md](theme-file.md)'s table |
| Quarter speed | animations at a quarter of their speed, until pressed again | [clock.rs](../crates/motion/src/clock.rs) |

- **Copy as code** gives each token changed as a line of Rust (`theme.radius.md = px(12.);`), **Copy for theme.toml** as a
  line of the theme file (`radius.md = 12`). **Undo** is per token and for all. A change lives until the app ends; a theme set
  meanwhile, dark for light say, keeps it. A style edit has its own Copy as code ([inspector-style-edit.md](inspector-style-edit.md)).
- **An idle window stays idle.** The overlay draws only when the window draws: the bars move when something else does.
- The panel is 30 rem wide, at most half the window: on a phone the app is laid out in the other half and stays live.
- While an element is being picked, GPUI gives neither the app nor the panel a click.
- Dropped frames are not counted on the web: a browser does not tell its refresh rate.
- The semantics tree needs no screen reader: GPUI builds it once the tab is open, as for [`inspect tree`](cli-inspect.md).

## What quarter speed slows

Everything that reads `parallax::motion::animation_now(cx)`: the springs, tweens and timelines of
[parallax-motion](motion.md), and with them the widgets, `parallax-style`, the dock and the charts. An app's own animation
does the same by reading that clock instead of `Instant::now()`.

Not slowed: gestures, whose speed is the finger's; GPUI's own paint animations (spinner, skeleton), animated SVGs, a rich
text's fade; times that are no motion, as a toast's stay, a caret's blink or a hover's delay.

## Source

[dev_panel.rs](../crates/widgets/src/inspector/dev_panel.rs) draws it. `parallax-widgets` does not know
`parallax-inspect`: that crate puts two functions into the app at start (`Reads`, [dev.rs](../crates/widgets/src/dev.rs)), one
for the frames and one for the tree. One factor on the clock is the idea of Flutter's `timeDilation`
([ledger](../third_party/flutter/PORTED.md)). All of it is `cfg(debug_assertions)`: a release build has none of it.

---
*Last updated: 2026-12-26 · Audited for Parallax 0.11.x*
*If you notice any outdated details or inconsistencies, please [raise an issue](https://github.com/xuckless/parallax/issues).*
