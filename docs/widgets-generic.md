# Generic widgets: value in, closure out

> **AI agents: read SKILL.md first** — https://xuckless.github.io/parallax/skill.md (repo: skills/parallax/SKILL.md).

[`generic.rs`](../crates/widgets/src/generic.rs) holds the generic (elastic) widgets as controlled builders: the app
passes its value each render and gets the user's change in a closure. The pattern is Flutter's controlled widgets
(`Switch` / `Slider` `value` + `onChanged`). Nothing is ported, so there is no ledger row.

```rust
use parallax::widgets::generic::{Button, Switch};
Switch::new("big", self.big).label("Big").on_change(cx.listener(|this, on: &bool, _, cx| {
    this.big = *on;
    cx.notify();
}))
```

| Builder | Value in | Closure gets | Renders |
|---|---|---|---|
| `Switch::new(id, on)` | `bool` | `&bool` | `ElasticSwitch` |
| `Slider::new(id, value)` | `f32`, 0..=100 by 1 | `&f32`, while dragging | `ElasticSlider` |
| `Checkbox::new(id, checked)`, `.mixed(true)` | `bool` (or the dash) | `&bool` | `ElasticCheckbox` |
| `RadioGroup::new(id, chosen, labels)` | `Option<usize>` | `&usize` | `ElasticRadioGroup` |
| `Segmented::new(id, chosen, labels)` | `usize` | `&usize` | `ElasticSegmented` |
| `SpinButton::new(id, value, label)`, `.range(min, max, step)` | `i32` | `&i32` | `ElasticSpinButton` |
| `Button::new(id, label)`, `.phase(Phase)` | the work phase | `&ButtonClicked` (`on_click`) | `ElasticButton` |

Every builder also mirrors its elastic widget's look setters (`.label`, `.width`, `.metrics`, `.tuning`, the button's
icons and variant) and `.disabled(bool)`.

## How it works

- **One engine, one impl per widget.** `bind` keeps a `Binding` (the elastic state, the value the app passed last,
  its handler) under the id with `window.use_keyed_state`. A `Controlled` impl per state says how to read, show and
  report the value; a new widget adds one impl.
- **The widget shows the app's value.** Each render, when no pointer holds it and its value differs from the app's,
  it moves there with its own motion (no event). So a value the app changes animates, and a change the app does not
  store springs back, as in Flutter.
- **Only the user's changes reach the closure.** A change event equal to the app's own value is dropped.
- **The id keys the state** among its siblings, as any `use_keyed_state` key. Counts read when first shown: the
  number of radios or segments, a spin button's range.

## Names and the old widgets

The OS-look widgets keep `Switch`, `Slider`, `Button`, `Checkbox` and `RadioGroup` at the crate root and in the
prelude, so these builders live in `widgets::generic`. Import them by name: an explicit `use` wins over the prelude's
glob. The `Elastic*` widgets over an explicit `Entity<*State>` stay for programmatic control and harness recording.

## Not covered yet

Widgets whose elastic state is not a plain value keep the entity API: text field and search bar (an editor, as
Flutter's `TextEditingController`), select and combobox, button group (a multi-select mask), split button, carousel,
expander, tabs and tab bar, date picker, time field, colour picker, calendar, toasts and overlays.

See [widgets-toggles.md](widgets-toggles.md), [widgets-choice.md](widgets-choice.md), the guide's
[toggles page](../guide/widgets-toggles.md) (demo `controlled`).

---
*Last updated: 2026-12-08 · Audited for Parallax 0.6.x*
*If you notice any outdated details or inconsistencies, please [raise an issue](https://github.com/xuckless/parallax/issues).*
