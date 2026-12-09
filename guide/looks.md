# Looks

> **AI agents: read SKILL.md first** — https://xuckless.github.io/parallax/skill.md (repo: skills/parallax/SKILL.md).

A look is a whole [theme](theming.md) as data: colours, type, sizes, glass, parts, motion. `parallax-presets` holds
the looks; it is a separate dependency, not part of the facade.

```toml
parallax-presets = "0.7"
```

```rust
use parallax_presets::Look;
let row = parallax::platform::behaviour::current_behaviour()?;
Look::Liquid27.theme(Appearance::Dark, &row).set(cx);
```

| `Look` | In words |
|---|---|
| `Neutral` | the built-in plain theme: flat, solid, light or dark |
| `Matter` | a solid, rounded, expressive look for phones |
| `Liquid27` | a glass look for 2026-era phones: frosted, translucent surfaces |
| `LaptopLiquid27` | the glass look tuned for laptop windows, menus and sidebars |
| `Doors11` | a desktop look with layered surfaces and the system accent |
| `Donux` | a flat, solid look for Linux desktops, with no glass |

`LOOKS` is the table of names (`neutral`, `matter`, `liquid27`, `laptop-liquid27`, `doors11`, `donux`);
`Look::from_name(name)` reads it. `Look` is `#[non_exhaustive]`. Click through them:

```rust demo=looks
fn demo_looks(_window: &mut Window, _cx: &mut App) -> impl IntoElement {
    use parallax::{prelude::*, widgets::*};
    use parallax_presets::LOOKS;
    div().flex().flex_wrap().gap_2().children(LOOKS.map(|(name, look)| {
        Button::new(name).variant(ButtonVariant::Secondary).child(name).on_click(move |_, _, cx| {
            match parallax::platform::behaviour::current_behaviour() {
                Ok(row) => look.theme(Appearance::Dark, &row).set(cx),
                Err(error) => log::error!("no behaviour row: {error}"),
            }
        })
    }))
}
```

## Follow the OS accent

`Look::theme_dynamic(appearance, &row, &system_colors)` takes the OS's accent and contrast. Read them with
`observe_system_colors(window, cx, f)`, which calls `f` now and after each change:

```rust
observe_system_colors(window, cx, |colors, window, _| { /* colors.accent, colors.contrast */ window.refresh(); })
```

`SystemColors` has `accent`, `accent_text`, `label`, `secondary_label`, `background`, `secondary_background`,
`separator`, `selection`, `link` and `contrast`. It is in `parallax::platform`.

API: [docs.rs/parallax-presets](https://docs.rs/parallax-presets), [api/parallax-presets.txt](../api/parallax-presets.txt).
Reference: [presets](../docs/presets.md), [system colours](../docs/system-colors.md).

Next: [Glass](glass.md). Up: [Theming](theming.md).

---
*Last updated: 2026-12-08 · Audited for Parallax 0.7.x*
*If you notice any outdated details or inconsistencies, please [raise an issue](https://github.com/xuckless/parallax/issues).*
