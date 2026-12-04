# Lists

> **AI agents: read SKILL.md first** — https://xuckless.github.io/parallax/skill.md (repo: skills/parallax/SKILL.md).

`List` holds sections of `ListRow`s in a `ListStyle` (`Plain`, `Grouped` or `InsetGrouped`). A row has a title, subtitle,
trailing content, an accessory and swipe actions.

```rust demo=list
fn demo_list(_window: &mut Window, _cx: &mut App) -> impl IntoElement {
    use parallax::{prelude::*, widgets::*};
    List::new("settings").list_style(ListStyle::InsetGrouped).section(
        ListSection::new("about")
            .header("About")
            .row(ListRow::new("model").title("Model").subtitle("Parallax One"))
            .row(ListRow::new("version").title("Version")),
    )
}
```

## Long lists

`VirtualList` draws only the visible rows of a `VirtualListState` (row counts per section). Sticky headers, pull to
refresh, swipe actions, reordering and type-to-find are options.

```rust demo=virtual_list
fn demo_virtual_list(window: &mut Window, cx: &mut App) -> impl IntoElement {
    use parallax::{prelude::*, widgets::*};
    let inbox = window.use_keyed_state("inbox", cx, |_, cx| VirtualListState::new([500], cx));
    VirtualList::new("inbox", &inbox)
        .accessibility_label("Inbox")
        .h(px(200.))
        .row(|ix: RowIndex, _, _| ListRow::new(("mail", ix.row)).title(format!("Message {}", ix.row + 1)))
}
```

| Call | Does |
|---|---|
| `VirtualListState::new([n, m], cx).with_headers(true)` | two sections |
| `.selection_mode(SelectionMode::Single)` | selectable rows |
| `ListRow::trailing_actions([SwipeAction::new(label, f)])` | swipe actions |
| `VirtualList::on_refresh(…)`, `.on_reorder(…)` | pull to refresh, reorder |

## Cards and avatars

```rust demo=card_avatar
fn demo_card_avatar(_window: &mut Window, _cx: &mut App) -> impl IntoElement {
    use parallax::{prelude::*, widgets::*};
    div().flex().items_center().gap_4()
        .child(Card::new("trip").header("Lisbon").child("Three days by the sea"))
        .child(Avatar::new().name("Ada Lovelace").status(AvatarStatus::Online))
}
```

`AvatarGroup` stacks several. Wrap long content in `ScrollView` for keyboard scrolling and pull to refresh.

Reference: [lists](../docs/widgets-lists.md), [card and avatar](../docs/widgets-card-avatar.md).

Next: [Navigation](widgets-navigation.md). Up: [Widgets](widgets.md).

---
*Last updated: 2026-12-04 · Audited for Parallax 0.6.x*
*If you notice any outdated details or inconsistencies, please [raise an issue](https://github.com/xuckless/parallax/issues).*
