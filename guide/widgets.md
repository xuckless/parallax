# Widgets

> **AI agents: read SKILL.md first** — https://xuckless.github.io/parallax/skill.md (repo: skills/parallax/SKILL.md).

`parallax::widgets`: behaviour-only widgets, every look from a [theme](theming.md) given as data. Keyboard follows
WAI-ARIA, touch works through GPUI's touch-to-mouse, screen readers read the [accessibility tree](accessibility.md),
every open and close runs on [motion](motion.md).

## Start-up, once per process

```rust
parallax::widgets::init(cx);                                    // key bindings, popup registry, focus traps
let row = parallax::platform::behaviour::current_behaviour()?;  // this target's behaviour row
Theme::neutral(Appearance::Light, &row).set(cx);                // no silent default: the app picks
```

A window that shows overlays (popover, menu, dialog, toast) wraps its view in `Root`:

```rust
cx.open_window(WindowOptions::default(), |window, cx| {
    let view = cx.new(|_| MyView);
    cx.new(|cx| Root::new(view, window, cx))
});
```

## Pages

| Family | Widgets |
|---|---|
| [Buttons](widgets-buttons.md) | `Button` |
| [Toggles](widgets-toggles.md) | `Switch`, `Checkbox`, `Radio`, `RadioGroup` |
| [Sliders and progress](widgets-sliders.md) | `Slider`, `ProgressBar`, `Spinner` |
| [Text input](widgets-text.md) | `TextField` |
| [Select, combobox, menu](widgets-select.md) | `Select`, `Combobox`, `DropdownMenu` |
| [Overlays](widgets-overlays.md) | `Popover`, `Tooltip`, `Dialog`, sheets, `Toast` |
| [Lists](widgets-lists.md) | `List`, `VirtualList`, `Card`, `Avatar` |
| [Navigation](widgets-navigation.md) | `Tabs`, `SegmentedControl`, `TabBar`, `AppBar` |
| [Dates and time](widgets-dates.md) | `Calendar`, `DatePicker`, `TimeField` |
| [Colour picker](widgets-color.md) | `ColorPicker` |

Also in the crate: `ScrollView`, `Scrollbar`, `Skeleton`, `Badge`, `DateField`, `ContextMenu`
([widgets reference](../docs/widgets.md)).

API: [docs.rs/parallax-widgets](https://docs.rs/parallax-widgets), [api/parallax-widgets.txt](../api/parallax-widgets.txt).

Next: [Theming](theming.md), [Buttons](widgets-buttons.md).

---
*Last updated: 2026-12-04 · Audited for Parallax 0.6.x*
*If you notice any outdated details or inconsistencies, please [raise an issue](https://github.com/xuckless/parallax/issues).*
