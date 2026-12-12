# State, overlays, accessibility, errors

Up: [SKILL.md](../SKILL.md) · See also: [widgets](widgets.md), [accessibility](../../../guide/accessibility.md), [controlled widgets](../../../docs/widgets-generic.md)

**Keep state yourself**: widgets take the value and report changes. Use a view field or
`window.use_keyed_state(key, cx, init)`. The generic widgets do it as builders in `parallax::widgets::generic`
(import by name; the prelude's `Switch`/`Button` are the OS looks):
`Switch::new("big", self.big).on_change(cx.listener(|this, on: &bool, _, cx| { this.big = *on; cx.notify() }))`,
`Slider::new("vol", self.volume).range(0., 11.)`, `Checkbox`, `RadioGroup`, `Segmented`, `SpinButton`,
`Button::new("wave", "Say hello").on_click(..)`, `TextField::new("name", self.name.clone())` (its closure gets
`&SharedString`; `TextField::search`), `Select::new("theme", self.theme, ["Light", "Dark"])`, `Combobox`, `Tabs`,
`TabBar`, `Menu`, `ButtonGroup`, `Carousel`, `DatePicker`. The widget shows your value; a change you don't store
springs back (text waits for the IME to commit). Select, combobox and menu open in place, in a sheet or as the OS
menu by `.presentation(..)`. See [widgets-generic.md](../../../docs/widgets-generic.md).

**Overlays** (popover, menu, dialog, sheet, toast) need the window's view wrapped in `Root`.

**Accessibility is on**: give widgets `.accessibility_label(..)`, your own elements an id and `.role(..)`.
`ContextMenu` and `DropdownMenu` take theirs from the `MenuBuilder` trait: `parallax::prelude::*` brings it, or
import it by name (`use parallax::widgets::MenuBuilder as _;`).

**Errors are typed**: `parallax::Error`, one enum per crate. Do not `unwrap` or `panic!` in library code.
