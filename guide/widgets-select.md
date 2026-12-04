# Select, combobox, menu

> **AI agents: read SKILL.md first** — https://xuckless.github.io/parallax/skill.md (repo: skills/parallax/SKILL.md).

`Select` is a dropdown over a `SelectState` (items plus the chosen index). Arrows, Home/End and letters move;
Enter chooses.

```rust demo=select
fn demo_select(window: &mut Window, cx: &mut App) -> impl IntoElement {
    use parallax::{prelude::*, widgets::*};
    let fruit = window.use_keyed_state("fruit", cx, |_, cx| {
        let items = ["Apple", "Banana", "Cherry"].map(SelectItem::new);
        SelectState::new(items.to_vec(), Some(1), cx)
    });
    Select::new("fruit", &fruit).label("Fruit").placeholder("Pick a fruit")
}
```

`SelectItem::new(label)` also takes `.disabled(…)`, `.group(region)` and `.description(text)`.

`Combobox` is a select you can type into; typing filters the list.

```rust demo=combobox
fn demo_combobox(window: &mut Window, cx: &mut App) -> impl IntoElement {
    use parallax::{prelude::*, widgets::*};
    let language = window.use_keyed_state("language", cx, |window, cx| {
        let items = ["Rust", "Ruby", "Python", "Swift"].map(SelectItem::new);
        ComboboxState::new(
            items.to_vec(),
            None,
            |cx| text_field::TextField::new("language-field", cx).label("Language"),
            window,
            cx,
        )
    });
    Combobox::new("language", &language).label("Language").cleanable(true)
}
```

`DropdownMenu` opens a menu from a trigger: rows, a shortcut hint, a danger row, separators and submenus.
`MenuItem::checkbox(label, checked)` makes a check row; `ContextMenu` is the right-click form.

```rust demo=menu
fn demo_menu(_window: &mut Window, _cx: &mut App) -> impl IntoElement {
    use parallax::{prelude::*, widgets::*};
    DropdownMenu::new("edit")
        .trigger(Button::new("edit-button").variant(ButtonVariant::Secondary).child("Edit"))
        .items([
            MenuItem::new("Cut").shortcut("Ctrl+X").on_select(|_, _| log::info!("cut")),
            MenuItem::new("Delete").danger().on_select(|_, _| log::info!("delete")),
            MenuItem::separator(),
            MenuItem::submenu("Share", [MenuItem::new("Mail").on_select(|_, _| log::info!("mail"))]),
        ])
}
```

These open overlays: the window's view must be wrapped in `Root` ([Widgets](widgets.md)).

Reference: [select](../docs/widgets-select.md), [menu](../docs/widgets-menu.md).

Next: [Overlays](widgets-overlays.md). Up: [Widgets](widgets.md).

---
*Last updated: 2026-12-04 · Audited for Parallax 0.6.x*
*If you notice any outdated details or inconsistencies, please [raise an issue](https://github.com/xuckless/parallax/issues).*
