# Text input

> **AI agents: read SKILL.md first** — https://xuckless.github.io/parallax/skill.md (repo: skills/parallax/SKILL.md).

`text_field::TextField` is an entity: make it once (here with `use_keyed_state`) and use it as a child. It uses
the platform's keyboard and IME.

```rust demo=text_field
fn demo_text_field(window: &mut Window, cx: &mut App) -> impl IntoElement {
    use parallax::{prelude::*, widgets::*};
    window.use_keyed_state("name", cx, |_, cx| {
        text_field::TextField::new("name", cx).label("Name").placeholder("Ada")
    })
}
```

| Call | Does |
|---|---|
| `.label(text)`, `.description(text)`, `.placeholder(text)` | the texts around the field |
| `.required(true)` | marks it required |
| `.multi_line(min_rows, max_rows, submit_chord)` | grows between the row counts |
| `.configuration(TextInputConfiguration { secure: true, ..Default::default() })` | a password field |
| `field.text()` | the current text |
| `field.set_invalid(Some(message), cx)` | shows an error |

React to edits with `cx.subscribe(&field, …)` and `TextFieldEvent::{Change, Blur, …}`.

Reference: [docs/widgets-text-field.md](../docs/widgets-text-field.md). Selection:
[docs/text-selection.md](../docs/text-selection.md).

Next: [Select, combobox, menu](widgets-select.md). Up: [Widgets](widgets.md).

---
*Last updated: 2026-12-04 · Audited for Parallax 0.6.x*
*If you notice any outdated details or inconsistencies, please [raise an issue](https://github.com/xuckless/parallax/issues).*
