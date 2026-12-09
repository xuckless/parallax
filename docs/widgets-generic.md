# Generic widgets: value in, closure out

> **AI agents: read SKILL.md first** — https://xuckless.github.io/parallax/skill.md (repo: skills/parallax/SKILL.md).

[`generic.rs`](../crates/widgets/src/generic.rs) holds the generic (elastic) widgets as controlled builders: the app
passes its value each render and gets the user's change in a closure. The pattern is Flutter's controlled widgets
(`Switch` / `Slider` `value` + `onChanged`, `TextField` + `TextEditingController`). Nothing is ported, so there is no
ledger row.

```rust
use parallax::widgets::generic::{Switch, TextField};
Switch::new("big", self.big).label("Big").on_change(cx.listener(|this, on: &bool, _, cx| {
    this.big = *on;
    cx.notify();
}))
```

| Builder | Value in | Closure gets | Renders |
|---|---|---|---|
| `Switch::new(id, on)` | `bool` | `&bool` | `ElasticSwitch` |
| `Slider::new(id, value)`, `.range(min, max)`, `.step(s)` | `f32`, 0..=100 by 1 by default | `&f32`, while dragging | `ElasticSlider` |
| `Checkbox::new(id, checked)`, `.mixed(true)` | `bool` (or the dash) | `&bool` | `ElasticCheckbox` |
| `RadioGroup::new(id, chosen, labels)` | `Option<usize>` (`None` clears) | `&usize` | `ElasticRadioGroup` |
| `Segmented::new(id, chosen, labels)` | `usize` | `&usize` | `ElasticSegmented` |
| `SpinButton::new(id, value, label)`, `.range(min, max, step)` | `i32` | `&i32` | `ElasticSpinButton` |
| `Button::new(id, label)` (label only; `.icon(…)` adds one), `.phase(Phase)` | the work phase | `&ButtonClicked` (`on_click`) | `ElasticButton` |
| `TextField::new(id, text)`, `TextField::search(id, text)`, `.invalid(bool)` (the error look, no message), `.reserve_helper(bool)` | text | `&SharedString` | `ElasticField` |
| `Select::new(id, chosen, labels)` | `Option<usize>` | `&Option<usize>` | `ElasticSelect` |
| `Combobox::new(id, chosen, labels)` | `Option<usize>` | `&Option<usize>` (`None`: emptied) | `ElasticCombobox` |
| `Tabs::new(id, chosen, labels)`, `TabBar::new(…)`, `Menu::new(…)` | `usize` | `&usize` | `ElasticOverlay` |
| `ButtonGroup::new(id, mode, mask, labels)` | `u8`, bit i = button i | `&u8` | `ElasticButtonGroup` |
| `Carousel::new(id, page)` + children | `usize` | `&usize` | `Carousel` |
| `DatePicker::new(id, date)` | `Option<jiff::civil::Date>` | `&Option<Date>` | the elastic `Picker` |

Every builder mirrors its elastic widget's look setters (`.label`, `.width`, `.metrics`, `.tuning`, …) and
`.disabled(bool)`. `Button` also takes `.size(ControlSize)`, the themed `Button`'s enum: medium is the theme's
`elastic_button.metrics`; small and large re-derive them with the target and font scaled by the theme's control-size
and label ratios (`ButtonMetrics::sized`); `.metrics(..)` wins over it. Its tap area grows to the theme's
`size.min_touch_target` on any axis it is drawn smaller on, centred, as a hitbox only: the layout keeps the drawn size,
and where two areas overlap the one drawn later wins. Each hugs its content or fills its column, with `.max_w(px)` and `.sizing(Width)`
([widgets-fluid.md](widgets-fluid.md)). `Select`, `Combobox` and `Menu` take `.presentation(OverlayPresentation)`
([widgets-adaptive.md](widgets-adaptive.md)): in place, a sheet, or the OS menu.

## How it works

- **One engine, one impl per widget.** `bind` keeps a `Binding` (the state, the value the app passed last, its
  handler) under the id with `window.use_keyed_state`. A `Controlled` impl per state says how to read, show and report
  the value; a new widget adds one impl. A widget drawn over a second state (the field around a text editor, the
  select around its behaviour) keeps it beside the binding, under the id's child (`beside`).
- **The widget shows the app's value.** Each render, when nothing holds it and its value differs from the app's, it
  moves there with its own motion (no event). So a value the app changes animates, and a change the app does not
  store springs back, as in Flutter. What "holds" is per widget: a pointer on it, an open list (select, combobox,
  date picker), a carousel drag, an IME composing.
- **Only the user's changes reach the closure.** A change event equal to the app's own value is dropped.
- **The id keys the state** among its siblings, as any `use_keyed_state` key. Read when first shown: counts and
  labels, a slider's or spin button's range, a text field's placeholder, a button group's mode.

## Text and the IME

The text field is Flutter's `TextEditingController` semantics, not a fully controlled input: the app's text is
applied only when it differs from the field's and no IME composition is open (the marked text is the person's until
it commits). Applying it mid-composition would end the composition and lose the candidate, which every IME treats as
a cancel. So a transform (say, upper case, or a length cap as in the guide demo) lands as the composition commits;
setting text moves the caret to the end. The search bar's clear × reports the empty text.

## Names and the old widgets

The OS-look widgets keep `Switch`, `Slider`, `Button`, `Checkbox`, `RadioGroup`, `Select`, `TextField`, … at the crate
root and in the prelude, so these builders live in `widgets::generic`. Import them by name: an explicit `use` wins
over the prelude's glob. The `Elastic*` widgets over an explicit `Entity<*State>` stay for programmatic control and
harness recording.

## Not covered

- **Expander**: it is already controlled (`Expander::state(Disclosure)` + `on_change`) and has no elastic form.
- **Split button, time field, colour picker, calendar, toasts, dialogs, popover, app bars, drawer, toolbar**: no plain
  value to bind yet, or an action rather than a value; they keep the entity API.
- Tabs, tab bar and menu draw the generic overlay models: at most 8 items; tabs show each tab's art and `.copy` line.

See [widgets-toggles.md](widgets-toggles.md), [widgets-choice.md](widgets-choice.md), the guide's [toggles page](../guide/widgets-toggles.md) (demo `controlled`).

---
*Last updated: 2026-12-08 · Audited for Parallax 0.7.x*
*If you notice any outdated details or inconsistencies, please [raise an issue](https://github.com/xuckless/parallax/issues).*
