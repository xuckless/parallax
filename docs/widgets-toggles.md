# Toggles: slider, switch, check box, radio

[`slider.rs`](../crates/widgets/src/slider.rs), [`switch.rs`](../crates/widgets/src/switch.rs),
[`checkbox.rs`](../crates/widgets/src/checkbox.rs) and [`radio.rs`](../crates/widgets/src/radio.rs) port gpui-base's
behaviour ([ledger](../third_party/gpui-kit/PORTED.md)) and draw it from the theme ([widgets-theme.md](widgets-theme.md):
`size.toggles`, `motion.toggle`). Overview: [widgets.md](widgets.md).

```rust
Switch::new("wifi").checked(on).on_change(cx.listener(|v, on: &bool, _, cx| { v.on = *on; cx.notify() })).child("Wi-Fi")
Checkbox::new("all").state(CheckboxState::Indeterminate).on_change(…).child("Select all")
RadioGroup::new("size").accessibility_label("Size").radios([Radio::new("s").checked(true).child("Small"), …])
let volume = cx.new(|_| SliderState::new().min(0.).max(10.).step(1.).default_value(5.));  // (2., 8.) for a range
Slider::new(&volume).accessibility_label("Volume")          // .vertical(); cx.subscribe(&volume, …) for SliderEvent
```

Every value is the app's: a control reports the next one (`on_change`, `SliderEvent::Change`/`Release`) and the app
renders it back.

## Input (WAI-ARIA Authoring Practices)

| Widget | Keys | Pointer and touch | Screen reader |
|---|---|---|---|
| Switch | Space, Enter toggle | click or tap anywhere on the control or its label | `Switch`, toggled, Click |
| Check box | Space, Enter: unchecked or mixed → checked → unchecked | as switch | `CheckBox`, toggled true/false/mixed, Click |
| Radio | Space, Enter select; in a group arrows move *and* select, wrapping and skipping disabled radios, Left/Right swapped in right to left | click or tap selects; a checked radio is inert | `RadioButton`, toggled and selected, Click, position "2 of 4"; the group is `RadioGroup` with orientation and label |
| Slider | arrows a step (Left/Right mirrored on a horizontal slider in right to left), Page Up/Down ten steps, Home/End the ends; a modifier makes a key pass | a press jumps the nearer thumb to its step, a drag moves it; a tap jumps, a finger drag moves the thumb once past the touch slop | `Slider` with value, min, max, step, orientation; Increment, Decrement, SetValue (snapped to the step) |

Keys and the arrow rules are tables (`KEYS` in slider.rs, `ARROWS` in radio.rs); add a key with a row. A radio group
is one Tab stop: the focused radio, else the checked one, else the first enabled one. A range slider is a group of two
slider nodes, one per thumb, each with its own Tab stop and keys, each bounded by the other thumb (ARIA's multi-thumb
slider). A step that is not a positive finite number makes a slider continuous; keys and screen readers then move a
hundredth of the range.

Touch: GPUI turns a tap into a click (touch to mouse). A slider *competes* for the finger drag
(`Window::compete_for_touch_drag`), so the drag wins only past the slop of the window's gesture tuning, which the
Parallax entry points set from the platform behaviour row ([behaviour.md](behaviour.md)); before that the touch is
still a tap. Every control's hit area is at least `size.min_touch_target` on
each axis (a slider across its track), as `Button`'s.

Disabled controls take no input of any kind, are skipped by Tab, read as disabled, and keep a press from reaching
their parent (one rule with `Button`).

## Look and motion

Check box and radio draw `size.toggles.indicator` boxes in the primary role (muted text role when disabled), a drawn
tick (no glyph: the web's embedded fonts have no ✓) or dash, a `mark`-sized dot. The switch's track is `input` off,
`primary` on; its thumb slides on `motion.toggle`. A slider's thumbs slide on `motion.toggle` after a key, click or
screen reader step and follow a held pointer or finger at once. Under reduced motion both land in one frame.
`.styles(|s| s.checked(…).mixed(…).disabled(…))` (`ToggleStyles`) refines the indicator over the theme.

## Tests

`cargo test -p parallax-widgets` (filter `slider`, `switch`, `checkbox`, `radio`, `toggle_control`): gpui-base's tests as named rows, each
key row, clamping, steps, disabled rejecting every input, right to left, touch slop, and the accessibility tree
through the test platform's screen reader (patch 0073). Shared parts (focus, label, activation, styles, the thumb's
motion) are in [`toggle_control.rs`](../crates/widgets/src/toggle_control.rs).
