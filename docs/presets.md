# Presets

`parallax-presets` ([plugins/presets](../plugins/presets/src/lib.rs)) holds the OS looks, each a
[`Theme`](widgets.md) built as data over parallax-widgets. It is a plugin: it depends on the `parallax` facade only
and the facade does not re-export it ([plugins.md](plugins.md)), so an app lists `parallax-presets` itself.

## The `Look` enum

`Look { Neutral, Matter, Liquid27, LaptopLiquid27, Doors11, Donux }` is `#[non_exhaustive]`.
`Look::theme(appearance, behaviour)` builds the theme; `behaviour` is the target's row, as
`Theme::neutral` takes it. `LOOKS` is the one table of `--look` names (`neutral`, `matter`, `liquid27`,
`laptop-liquid27`, `doors11`, `donux`); `Look::from_name` reads it. To add a look: a variant, a
`LOOKS` row, a module with `pub(crate) fn theme`, a row in `Look::theme`.

## Status

Every look returns the neutral theme for now; each module's doc comment names its section of the look's parity
table, and the lanes fill them in. The widgets demo ([examples-widgets.md](examples-widgets.md)) maps `--look` to
`LOOKS` ([options.rs](../examples/widgets/src/options.rs)).

The widgets added for GNOME parity (level bar, banner, expander, spin button, split button, carousel) keep their own shapes;
[derived.rs](../plugins/presets/src/derived.rs), called after a look's sheet, adds only the rows that change a look
(the split button's separator, the carousel's corners) from its colours and radius until each look measures its own.
Donux sets what it measured from GNOME (presets-donux.md); the neutral sheet stays empty.

Licence: Apache-2.0 until a look ports code under another licence
([AGENTS.md](../AGENTS.md) porting rules 5 and 11).

---
*Last updated: 2026-12-04 · Audited for Parallax 0.6.x*
*If you notice any outdated details or inconsistencies, please [raise an issue](https://github.com/xuckless/parallax/issues).*
