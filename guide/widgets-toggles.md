# Toggles

> **AI agents: read SKILL.md first** — https://xuckless.github.io/parallax/skill.md (repo: skills/parallax/SKILL.md).

`Switch`, `Checkbox`, `Radio` and `RadioGroup` hold no state: you pass the value and write it back in `on_change`.
Keep it in a view field or `window.use_keyed_state`.

```rust demo=switch
fn demo_switch(window: &mut Window, cx: &mut App) -> impl IntoElement {
    use parallax::{prelude::*, widgets::*};
    let on = window.use_keyed_state("wifi", cx, |_, _| false);
    Switch::new("wifi")
        .checked(*on.read(cx))
        .child("Wi-Fi")
        .on_change(move |value, _, _, cx| on.update(cx, |on, cx| { *on = value; cx.notify(); }))
}
```

```rust demo=checkbox
fn demo_checkbox(window: &mut Window, cx: &mut App) -> impl IntoElement {
    use parallax::{prelude::*, widgets::*};
    let state = window.use_keyed_state("files", cx, |_, _| CheckboxState::Indeterminate);
    Checkbox::new("files")
        .state(*state.read(cx))
        .child("All files")
        .on_change(move |value, _, _, cx| state.update(cx, |state, cx| { *state = value; cx.notify(); }))
}
```

`CheckboxState` is `Unchecked`, `Checked` or `Indeterminate`.

```rust demo=radio
fn demo_radio(window: &mut Window, cx: &mut App) -> impl IntoElement {
    use parallax::{prelude::*, widgets::*};
    let chosen = window.use_keyed_state("size", cx, |_, _| 1usize);
    RadioGroup::new("size")
        .accessibility_label("Size")
        .selected_index(Some(*chosen.read(cx)))
        .on_change(move |ix, _, _, cx| chosen.update(cx, |chosen, cx| { *chosen = ix; cx.notify(); }))
        .radios(["Small", "Medium", "Large"].map(|label| Radio::new(label).child(label)))
}
```

`RadioGroup` owns the selection by index and reports it in `on_change`.

| Call | Does |
|---|---|
| `Switch::label_side(LabelSide::Start)` | label before the switch, as a settings row |
| `.disabled(true)` | disabled, announced as such |
| `.accessibility_label(text)` | the screen reader's name |

Reference: [docs/widgets-toggles.md](../docs/widgets-toggles.md).

Next: [Sliders and progress](widgets-sliders.md). Up: [Widgets](widgets.md).

---
*Last updated: 2026-12-04 · Audited for Parallax 0.6.x*
*If you notice any outdated details or inconsistencies, please [raise an issue](https://github.com/xuckless/parallax/issues).*
