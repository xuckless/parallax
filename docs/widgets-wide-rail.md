# Wide navigation rail

Material 3 Expressive's `WideNavigationRail` is the [`TabBar`](widgets-navigation.md)'s third layout, not a second
rail: [tab_bar.rs](../crates/widgets/src/tab_bar.rs) `TabBarLayout::WideRail(Expansion)`. Numbers and behaviour from
Compose material3 1.5's `WideNavigationRail.kt` and its tokens ([ledger](../third_party/androidx/PORTED.md)).

```rust
TabBar::new("nav").accessibility_label("Mail")
    .layout(TabBarLayout::WideRail(Expansion::Expanded))
    .header(menu_button)
    .selected(0)
    .items(["Inbox", "Outbox", "Favorites"].map(TabBarItem::new))
```

The numbers below are the docked bar's (`TabBarShape::Docked`). In the neutral look both forms are the
[floating bar](widgets-tab-bar.md)'s column: slim when collapsed, and as wide as its longest name when
expanded, up to `wide_rail_expanded_width`.

| `TabBarLayout` | Shape |
|---|---|
| `ByWidth` (default), `Bottom` (`rail(false)`) | a bar along the bottom edge |
| `Rail` (`rail(true)`) | an 80 wide column, icon over label (`NavigationRail`) |
| `WideRail(Collapsed)` | a 96 wide column, icon over label (`theme.size.nav.wide_rail_width`) |
| `WideRail(Expanded)` | 220 wide (`wide_rail_expanded_width`), items as tall as a control or the touch target (32, 48 for a finger), 4 apart, the medium control's padding at the sides, the label (control text) its gap beside the icon, a badge after the label, the column padded 8 (12) |

A change of expansion animates the width (`TabBarMotion::rail`, `theme.motion.indicator`); each item switches its
layout at once, as Compose's item follows `railExpanded`, and the rail clips it while it narrows. The selected item's
pill, in a look that has one, sits behind its icon (collapsed) or behind its icon and label (expanded) and slides to a new selection; the
neutral look fills the icon, and expanded the row ([widgets-tab-bar.md](widgets-tab-bar.md)).
`header` puts content above a rail's items, a list's section gap (18, 24 for a finger) above the first when expanded, 28
(40, `HeaderSpaceMinimum`) when collapsed; a bottom bar ignores it.

Keyboard, tree and selection are the tab bar's: a vertical tab list, Up and Down. Parts add `Header`.

## Parity

| Feature | Compose (port source) | Flutter | React Aria | gpui-kit | Parallax |
|---|---|---|---|---|---|
| Collapsed and expanded rail | `WideNavigationRail` | `NavigationRail(extended:)` | — | sidebar | present |
| Width animating between them | `animateDpAsState` | `extendedAnimation` | — | — | present |
| Header slot | `header` | `leading` | — | sidebar header | present |
| Expanded width growing to the widest item (to 360) | measure policy | `minExtendedWidth` | — | — | not ported: fixed 220 |
| Modal expanded rail over content | `ModalWideNavigationRail` | — | — | — | not ported |
| Arrangement (centre, bottom) | `arrangement` | `groupAlignment` | — | — | not ported: top |

---
*Last updated: 2026-12-10 · Audited for Parallax 0.12.x*
*If you notice any outdated details or inconsistencies, please [raise an issue](https://github.com/xuckless/parallax/issues).*
