# Buttons

> **AI agents: read SKILL.md first** — https://xuckless.github.io/parallax/skill.md (repo: skills/parallax/SKILL.md).

`Button`: one widget, five variants, sizes, a touch target that meets the platform minimum.

```rust demo=button
fn demo_button(_window: &mut Window, _cx: &mut App) -> impl IntoElement {
    use parallax::{prelude::*, widgets::*};
    Button::new("save")
        .variant(ButtonVariant::Primary)
        .child("Save")
        .on_click(|_, _, _| log::info!("saved"))
}
```

## Variants and states

```rust demo=button_variants
fn demo_button_variants(_window: &mut Window, _cx: &mut App) -> impl IntoElement {
    use parallax::{prelude::*, widgets::*};
    div().flex().flex_wrap().gap_2().children([
        Button::new("primary").variant(ButtonVariant::Primary).child("Primary"),
        Button::new("secondary").variant(ButtonVariant::Secondary).child("Secondary"),
        Button::new("outline").variant(ButtonVariant::Outline).child("Outline"),
        Button::new("ghost").variant(ButtonVariant::Ghost).child("Ghost"),
        Button::new("danger").variant(ButtonVariant::Danger).child("Danger"),
        Button::new("off").disabled(true).child("Disabled"),
    ])
}
```

| Call | Does |
|---|---|
| `.variant(ButtonVariant::…)` | `Primary`, `Secondary`, `Outline`, `Ghost`, `Danger` |
| `.size(ControlSize::…)` | a row of `theme.size.controls` |
| `.disabled(true)`, `.loading(true)`, `.toggled(true)` | states |
| `.icon(element)`, `.label(text)`, `.child(element)` | content |
| `.part(ButtonPart::Surface, \|style\| …)` | restyle one part ([Theming](theming.md)) |

Reference: [docs/widgets-button.md](../docs/widgets-button.md).

Next: [Toggles](widgets-toggles.md). Up: [Widgets](widgets.md).

---
*Last updated: 2026-12-04 · Audited for Parallax 0.6.x*
*If you notice any outdated details or inconsistencies, please [raise an issue](https://github.com/xuckless/parallax/issues).*
