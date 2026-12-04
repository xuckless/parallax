# Colour picker

> **AI agents: read SKILL.md first** — https://xuckless.github.io/parallax/skill.md (repo: skills/parallax/SKILL.md).

`ColorPicker`: a colour area, hue and alpha sliders, a hex field and swatches, over a `ColorPickerState`.

```rust demo=color_picker
fn demo_color_picker(window: &mut Window, cx: &mut App) -> impl IntoElement {
    use parallax::{prelude::*, widgets::*};
    let picker = window.use_keyed_state("color", cx, |_, cx| {
        ColorPickerState::new("color", cx).default_value(rgb(0x3366cc))
    });
    ColorPicker::new(&picker)
}
```

Subscribe to `ColorPickerEvent` to react to a change:

```rust
cx.subscribe(&picker, |_, _, _: &ColorPickerEvent, cx| cx.notify()).detach();
```

Sizes come from `theme.color_picker`. The OS's own picker is `pick_colour` in [Native UI](native-ui.md).

Reference: [docs/widgets-color-picker.md](../docs/widgets-color-picker.md).

Next: [Theming](theming.md). Up: [Widgets](widgets.md).

---
*Last updated: 2026-12-04 · Audited for Parallax 0.6.x*
*If you notice any outdated details or inconsistencies, please [raise an issue](https://github.com/xuckless/parallax/issues).*
