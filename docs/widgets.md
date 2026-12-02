# parallax-widgets

[`parallax-widgets`](../crates/widgets) holds Parallax's everyday widgets (plan: [ROADMAP.md](../ROADMAP.md) Phase 8),
re-exported by the facade as `parallax::parallax_widgets`. Behaviour is ported from GPUI Kit's `gpui-base`
(longbridge/gpui-kit @ 57db94a, Apache-2.0; [ledger](../third_party/gpui-kit/PORTED.md)). Each widget's look comes from a
theme the app supplies as data. Keyboard follows the WAI-ARIA Authoring Practices, touch goes through GPUI's touch to
mouse, screen readers read GPUI's AccessKit tree ([a11y-core.md](a11y-core.md)), and every open and close runs on
[parallax-motion](motion.md).

| Module | What it is | Doc |
|---|---|---|
| [`theme`](../crates/widgets/src/theme.rs), [`theme_tokens`](../crates/widgets/src/theme_tokens.rs) | `Theme`: colour, size, radius, shadow, motion and material tokens; the neutral preset | [widgets-theme.md](widgets-theme.md) |
| [`root`](../crates/widgets/src/root.rs), [`popup`](../crates/widgets/src/popup.rs), [`positioner`](../crates/widgets/src/positioner.rs), [`focus_trap`](../crates/widgets/src/focus_trap.rs) | The overlay layer, anchored popups, placement, focus traps | [widgets-overlays.md](widgets-overlays.md) |
| [`button`](../crates/widgets/src/button.rs) | `Button`: variants, sizes, touch target, hover motion | below |
| [`popover`](../crates/widgets/src/popover.rs) | `Popover`: trigger plus a non-modal dialog | [widgets-overlays.md](widgets-overlays.md) |
| [`slider`](../crates/widgets/src/slider.rs) | `Slider`, `SliderState`, `ValueMapping` | [widgets-slider.md](widgets-slider.md) |
| [`switch`](../crates/widgets/src/switch.rs), [`checkbox`](../crates/widgets/src/checkbox.rs), [`radio`](../crates/widgets/src/radio.rs) | `Switch`, `Checkbox`, `Radio`, `RadioGroup` | [widgets-toggles.md](widgets-toggles.md) |
| [`calendar`](../crates/widgets/src/calendar.rs), [`date_picker`](../crates/widgets/src/date_picker.rs) | `Calendar` (day, month, year views; single or range) and `DatePicker` (trigger plus a popover holding the calendar) | [widgets-calendar.md](widgets-calendar.md) |
| [`select`](../crates/widgets/src/select.rs), [`combobox`](../crates/widgets/src/combobox.rs), [`select_list`](../crates/widgets/src/select_list.rs), `select_root`, `combobox_root` | `Select` (dropdown) and `Combobox` (editable, list autocomplete) | [widgets-select.md](widgets-select.md) |
| [`tooltip`](../crates/widgets/src/tooltip.rs) | `Tooltip`, `TooltipLayer`: a trigger's description, shown on hover, keyboard focus or long press | [widgets-tooltip.md](widgets-tooltip.md) |
| [`menu`](../crates/widgets/src/menu.rs) | `DropdownMenu`, `ContextMenu`, `MenuItem`: menus with submenus, check and radio rows | [widgets-menu.md](widgets-menu.md) |
| [`dialog`](../crates/widgets/src/dialog.rs) | `Modals`, `Dialog`: modal and alert dialogs, sheets | [widgets-dialog.md](widgets-dialog.md) |
| `actions`, `component_traits`, `state_style`, `styled`, `geometry`, `layout_direction`, `A11yDisabledExt` | Shared helpers: `Confirm`/`Cancel`/`Select*` actions, `Selectable`/`Disableable`, `StateStyle`, `RoleOverride`, `Placement`, `LayoutDirection`, disabled semantics | in the code |

## Start-up

```rust
parallax_widgets::init(cx);                                    // key bindings, popup registry, focus traps
let row = parallax_platform::behaviour::current_behaviour()?;  // this target's behaviour row
Theme::neutral(Appearance::Light, &row).set(cx);               // no silent default: the app picks
// windows that use focus traps or overlay plugins: cx.new(|cx| Root::new(view, window, cx))
```

## How a widget reads the theme

In `render`, `cx.theme()` (`ActiveTheme`) returns the `Theme`; a widget copies out the token groups it needs
(`colors`, `size`, `radius` are `Copy`) and paints with them. A widget never names a colour or size of its own: a
variant or state maps to colour *roles* through one table (`ButtonVariant::colors`), and a size picks a row of
`size.controls` (`ControlSize`). App overrides layer on top in one fixed order (`StateStyle`, `resolve_style`):
theme look, then value states (selected), then disabled.

## Button

`Button::new(id).variant(ButtonVariant::Primary).size(ControlSize::Large).child("Save").on_click(…)`. Its hit area is
at least `size.min_touch_target` on each axis (Flutter's padded tap target), with the visible box centred in it;
GPUI's `Styled` API styles the outer box, `.styles(|s| s.selected(…).disabled(…))` the visible one. Enter and Space
click when focused, a tap clicks once, disabled buttons are skipped by Tab and read as disabled. As a popover's
trigger it reads as expanded while the popover is open (`Selectable::open`).

## Adding a widget

1. Port the gpui-base file near-verbatim with the header (AGENTS.md porting rules), a ledger row naming what was
   dropped, and its tests as named rows.
2. Look: read every value from `cx.theme()`; a new role or size goes into `theme_tokens.rs` with a value in the
   neutral preset ([widgets-theme.md](widgets-theme.md)).
3. Motion: hold a `parallax_motion::Motion` in the widget's state, created with `theme.motion.reduce_motion`, moved
   with `theme.motion.open`/`close`/`hover`, sampled while rendering (it asks for frames only while it moves).
4. Accessibility: a role (`RoleOverride` so the app may change it), a label, state (`aria_expanded`, toggled,
   value), `a11y_disabled(disabled)`; test it through the test platform's tree (`cx.simulate_a11y_activation()`,
   `cx.a11y_tree_updates()`).
5. Tests: keyboard (`simulate_keystrokes`), mouse (`simulate_click`), touch (`TouchEvent`s, see
   `button::tests::tap`), tree; set up with `test_support::init_with_theme`. Run: `cargo test -p parallax-widgets`.
