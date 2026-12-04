# Spin button and split button

Two GNOME (GTK, libadwaita) controls with no other Parallax equivalent, behaviour only: every look styles them through
the theme ([widgets-styling.md](widgets-styling.md)). Facts come from the public docs
([ledger](../third_party/libadwaita/PORTED.md)); no LGPL source was read.

## Split button

[split_button.rs](../crates/widgets/src/split_button.rs): AdwSplitButton. A main [`Button`](widgets-button.md) joined
to an arrow button that opens a [`DropdownMenu`](widgets-menu.md) hung from its end (`Anchor::TopRight`, mirrored in
right to left). `SplitButton` implements `MenuBuilder`, so rows, the menu's name and a controlled `open` are the menu's
own builders.

```rust
SplitButton::new("open").label("Open").variant(ButtonVariant::Primary).on_click(open)
    .dropdown_label("More open options").items([MenuItem::new("Open in New Window").on_select(new_window)])
```

The joined edges lose their corners (the main action's end, the arrow's start); a separator line sits between them.
`variant`, `size` and `disabled` apply to both halves. Screen readers: a group named by the label holding two buttons,
the main action and the arrow (named by `dropdown_label`, "More options" by default) with a menu popup, expanded while
the menu is open.

| Parts | States it sets | Motion |
|---|---|---|
| `Main`, `Arrow` (each forwarded to its button's `Surface`), `Separator` | the buttons' own (`Hovered`, `Pressed`, `FocusVisible`, `Disabled`; `Selected` on the open arrow) | the buttons' and the menu's |
