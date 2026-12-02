# Widget menus: dropdown and context menu

[`menu.rs`](../crates/widgets/src/menu.rs): menus with submenus, check and radio rows, separators, group labels and
shortcut hints, ported from GPUI Kit's component menus (gpui-base has none; [ledger](../third_party/gpui-kit/PORTED.md))
with the WAI-ARIA [menu button](https://www.w3.org/WAI/ARIA/apg/patterns/menu-button/) and
[menu](https://www.w3.org/WAI/ARIA/apg/patterns/menubar/) keyboard. Overview: [widgets.md](widgets.md); the popup
pieces under it: [widgets-overlays.md](widgets-overlays.md).

```rust
let items = [
    MenuItem::new("Cut").shortcut("Ctrl+X").on_select(|window, cx| …),
    MenuItem::new("Copy").disabled(true),
    MenuItem::separator(),
    MenuItem::label("View"),
    MenuItem::checkbox("Word wrap", wrap).on_select(…),           // the app flips `wrap`
    MenuItem::radio("Spaces", spaces).on_select(…),
    MenuItem::submenu("Share", [MenuItem::new("Mail"), MenuItem::new("Print")]),
];
DropdownMenu::new("edit").label("Edit").trigger(Button::new("edit-button").child("Edit")).items(items.clone());
ContextMenu::new("row-menu").label("Row").child(row).items(items);
```

Items are data, given on every render, so check marks follow app state. A chosen row closes the whole menu, gives
focus back and then runs its `on_select`.

## Input

| Input | Result |
|---|---|
| Click, tap, Enter or Space on the dropdown's button | Toggles it (from the keyboard the first row is highlighted) |
| Down / Up on the button | Opens on the first / last row |
| Right click, long press, Shift+F10 on a context menu's element | Opens at the pointer, the finger, or the element's bottom start corner (first row highlighted) |
| Down / Up, Home / End | Next / previous row, first / last; separators, labels and disabled rows are skipped; wraps |
| Letters | Type-ahead: the next row starting with what was typed (500 ms between keys keeps one search) |
| Right / Left (mirrored in RTL) | Opens the highlighted submenu on its first row / closes this submenu |
| Enter or Space | Chooses the row (a submenu row opens it) |
| Escape | Closes one level: a submenu back to its parent, the root menu entirely |
| Pointer over a row | Highlights it; over a submenu row, opens the submenu |
| Press outside every level | Closes the menu |

## Screen readers

The surface is `Role::Menu` with `.label(…)` and `.accessibility_id(…)`. Rows are `MenuItem`, `MenuItemCheckBox` or
`MenuItemRadio` with their label, `toggled` for check and radio rows, `expanded` on an open submenu's row, disabled
state and `keyboard_shortcut` from `.shortcut(…)`; labels are `Label` nodes, separators are left out. Focus stays
on the level's surface and the highlighted row is the tree's focus (`aria_active_descendant`). The dropdown's
button reads as expanded while the menu is open. Each row takes `.accessibility_id(…)`.

## Look and motion

Surface: `material.surface`, `colors.border`, `radius.lg`, `shadow.md`. Rows: at least `size.min_touch_target`
tall (the button rule), medium control padding, `colors.accent` behind the highlighted row, `muted_foreground` for
disabled rows, labels and shortcuts. Submenus open beside their row toward the end edge (flipping when there is no
room), the root menu `size.overlay_offset` below its button. The menu fades in with `motion.open` and out with
`motion.close`; under reduced motion both land in one frame.

## Tests

`cargo test -p parallax-widgets menu`: the navigation, Right/Left and type-ahead tables, then keyboard, RTL, mouse,
touch, context menu (right click, long press, Shift+F10), the accessibility tree and reduced motion on GPUI's test
platform.
