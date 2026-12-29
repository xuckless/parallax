# The floating tab bar

What [`TabBar`](widgets-navigation.md#tab-bar-and-tab-stacks) is in the neutral look
([floating.rs](../crates/widgets/src/tab_bar/floating.rs)): one shape over the content, the same on every platform.

```rust
Scaffold::new("home").track_scroll(&scroll).bottom_bar(
    TabBar::new("tabs").selected(tab).shrink_on_scroll(&scroll).on_select(…)
        .item(TabBarItem::new("Home").icon(icon("house")))
        .item(TabBarItem::new("Mail").icon(icon("mail")).badge("3").badge_label("3 unread")),
)
```

**The chosen item** has a filled icon and the full ink, and nothing behind it (`size.nav.item_mark`,
`ItemMark::Filled { stroke }`). An `icon(…)` of the theme's set fills by itself, or takes lines `stroke` times as thick where
a fill would hide what it is ([icons.md](icons.md#filled)); for your own picture give a second one,
`TabBarItem::selected_icon`. Pointer: full ink, and a held icon gives; keyboard: a soft round fill behind the icon.
`ItemMark::Icon` only thickens; `ItemMark::Pill` puts a sliding pill back: the [OS looks](looks.md) have it.

**The bar** is 60 high under a finger, 40 under a mouse, as wide as its items.
No labels: a mouse and the keyboard get them as tooltips, a screen reader always reads them; `labels(true)` shows them.
`badge("3")` and `dot()` sit just off the icon's corner. What it is made of is one value, of the theme or of one bar
(`TabBar::material`); its edge, its bounce and the icons' ink follow it, the ink 3 : 1 over any page:

```rust
theme.material.tab_bar = Material::smoke(theme.colors.surface);   // smoked glass, the default
theme.material.tab_bar = Material::smoke(ColorTokens::NEUTRAL_DARK.surface);   // dark, on a light page too
theme.material.tab_bar = Material::Backdrop(BackdropMaterial::clear_glass(window.appearance()));
theme.material.tab_bar = Material::Backdrop(BackdropMaterial::stained_glass(window.appearance(), brand));
theme.material.tab_bar = Material::frosted(theme.colors.surface);
theme.material.tab_bar = Material::Backdrop(BackdropMaterial::frosted_stained_glass(window.appearance(), brand));
theme.material.tab_bar = Material::Solid(theme.colors.surface);
theme.size.nav.tab_bar_corners = CornerShape::Continuous;         // a squircle instead of round ends
theme.size.nav.tab_bar_shape = TabBarShape::Docked;               // the bar from edge to edge
```

Glass that bends the page has its rim for an edge; frosted and solid have the theme's shadow ring. Where glass cannot be
drawn, or the user asked for less transparency, the bar is solid.

**Shrinking**: `shrink_on_scroll(&handle)`. As the content scrolls forward the bar becomes a circle with the chosen icon,
the faster the scroll the faster the bar; a scroll back, a tap or the keyboard's focus opens it, also half way. A small
scroll to and fro does not move it. Reduced motion: a short fade.

**By width** (`TabBarLayout::ByWidth`, the default, in a [Scaffold](widgets-scaffold.md)):

| Window | The bar |
|---|---|
| under 600 | at the bottom |
| from 600 | a slim column at the start side, in the middle of the height |

It moves as one shape, and goes back 24 px under the limit, so an edge dragged over it does not flicker. In a window too low
for the column it stays at the bottom. `theme.size.nav.side_bar_place = SideBarPlace::Top` puts the column under the app bar.
The names stand beside the icons, the chosen row filled, only when the app says so: `labels(true)`, or an expanded
`WideRail`. `Bottom` and `Side` fix the place; `rail(true)` is the slim column and
[`WideRail`](widgets-wide-rail.md) the one an app widens itself. A column asked for that does not fit scrolls.

**Room for the page**: a [Scaffold](widgets-scaffold.md) given the bar itself as `bottom_bar` leaves the room, in a scrolling
body inside its scroll, so the last row scrolls clear of the bar. Without one, `bar.over(|room, _, _| page)` lays the bar over
a page that adds `room` inside its own scroll. Anywhere else the bar takes a row, or a column, of its own.
`TabBar::bottom_room(window, cx)` is what a toast stands clear of.

---
*Last updated: 2026-12-29 · Audited for Parallax 0.11.x*
*If you notice any outdated details or inconsistencies, please [raise an issue](https://github.com/xuckless/parallax/issues).*
