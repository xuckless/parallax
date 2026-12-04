# Sliders and progress

> **AI agents: read SKILL.md first** — https://xuckless.github.io/parallax/skill.md (repo: skills/parallax/SKILL.md).

`Slider` keeps its value in a `SliderState` entity; read it with `state.read(cx).value()`.

```rust demo=slider
fn demo_slider(window: &mut Window, cx: &mut App) -> impl IntoElement {
    use parallax::{prelude::*, widgets::*};
    let volume = window.use_keyed_state("volume", cx, |_, _| {
        SliderState::new().min(0.).max(10.).step(1.).default_value(4.)
    });
    Slider::new(&volume)
        .accessibility_label("Volume")
        .value_text(|value| format!("{value} of 10").into())
}
```

`ProgressBar` shows a value from 0 to 100, or an endless bar when the value is `None`.

```rust demo=progress
fn demo_progress(_window: &mut Window, _cx: &mut App) -> impl IntoElement {
    use parallax::{prelude::*, widgets::*};
    div().flex().flex_col().gap_2()
        .child(ProgressBar::new("upload").accessibility_label("Upload").value(Some(60.)))
        .child(ProgressBar::new("busy").accessibility_label("Syncing"))
}
```

`Spinner` has two looks, `SpinnerLook::Circular` and `SpinnerLook::Spokes`.

```rust demo=spinner
fn demo_spinner(_window: &mut Window, _cx: &mut App) -> impl IntoElement {
    use parallax::{prelude::*, widgets::*};
    div().flex().items_center().gap_4()
        .child(Spinner::new("circular").accessibility_label("Loading").look(SpinnerLook::Circular))
        .child(Spinner::new("spokes").accessibility_label("Refreshing").look(SpinnerLook::Spokes))
}
```

Also in the family: `Skeleton` and `SkeletonGroup` (loading placeholders) and `Badge`
([widgets-feedback.md](../docs/widgets-feedback.md)).

Reference: [docs/widgets-slider.md](../docs/widgets-slider.md).

Next: [Text input](widgets-text.md). Up: [Widgets](widgets.md).

---
*Last updated: 2026-12-04 · Audited for Parallax 0.6.x*
*If you notice any outdated details or inconsistencies, please [raise an issue](https://github.com/xuckless/parallax/issues).*
