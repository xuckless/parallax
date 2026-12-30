# Navigation

> **AI agents: read SKILL.md first** — https://parallaxrs.dev/skill.md (repo: skills/parallax/SKILL.md).

The generic tabs, tab bar and app bar are overlay widgets: an `OverlayState` of one `OverlayKind`, drawn by
`ElasticOverlay`. Their text is the state's `content`; subscribe to the state for `OverlayEvent::Chosen(i)`. Sizes
and feel come from `theme.parts.tabs`, `.tab_bar` and `.app_bar`; `.metrics(…)` and `.tuning(…)` override them for
one widget.

Tabs switch panels; one indicator travels between them, and the arrow keys move it:

```rust demo=tabs
fn demo_tabs(window: &mut Window, cx: &mut App) -> impl IntoElement {
    use parallax::{prelude::*, widgets::overlays::{ElasticOverlay, OverlayKind, OverlayState}};
    let sections = window.use_keyed_state("sections", cx, |_, cx| {
        let mut tabs = OverlayState::new(OverlayKind::Tabs, cx);
        tabs.content.items = vec!["Overview".into(), "Specs".into(), "Reviews".into()];
        tabs.content.lines = vec!["A light, fast laptop".into(), "16 GB, 1 TB".into(), "Loved by its owners".into()];
        tabs
    });
    ElasticOverlay::new(&sections).label("Sections")
}
```

`ElasticSegmented` picks one of a few choices; its state is a `ChoiceState` over a `SegmentedModel`:

```rust demo=segmented
fn demo_segmented(window: &mut Window, cx: &mut App) -> impl IntoElement {
    use parallax::{prelude::*, widgets::choice_kit::ChoiceState};
    use parallax::widgets::segmented::elastic::{ElasticSegmented, SegmentedModel};
    let view = window.use_keyed_state("view", cx, |_, cx| ChoiceState::new(|t| SegmentedModel::new(3, 0, t), cx));
    ElasticSegmented::new(&view, ["Day", "Week", "Month"].map(SharedString::from).to_vec())
}
```

The tab bar is the bottom bar: icons from parallax-icons, labels from `content.items`, and one capsule that travels:

```rust demo=tab_bar
fn demo_tab_bar(window: &mut Window, cx: &mut App) -> impl IntoElement {
    use parallax::{prelude::*, widgets::overlays::{ElasticOverlay, OverlayKind, OverlayState}};
    let tabs = window.use_keyed_state("tabs", cx, |_, cx| OverlayState::new(OverlayKind::TabBar, cx));
    ElasticOverlay::new(&tabs).label("Sections")
}
```

`TabBar` is the themed one: smoked glass over the page, the chosen icon filled. Scroll the list and it shrinks to a circle; in a
`Scaffold` it moves to the side of a wide window. It can be clear, stained, frosted or solid, with one value
(`theme.material.tab_bar`, or `.material(..)` on one bar):

```rust demo=floating_tab_bar
fn demo_floating_tab_bar(window: &mut Window, cx: &mut App) -> impl IntoElement {
    use parallax::{gpui::ScrollHandle, icons::icon, prelude::*, widgets::*};
    let tab = window.use_keyed_state("floating-tab", cx, |_, _| 0usize);
    let scroll = window.use_keyed_state("floating-scroll", cx, |_, _| ScrollHandle::new());
    let (chosen, scroll) = (*tab.read(cx), scroll.read(cx).clone());
    let bar = TabBar::new("floating").accessibility_label("Sections").layout(TabBarLayout::Bottom).selected(chosen)
        .item(TabBarItem::new("Home").icon(icon("house")))
        .item(TabBarItem::new("Alerts").icon(icon("bell")).badge("3").badge_label("3 new"))
        .item(TabBarItem::new("Mail").icon(icon("mail")).dot())
        .item(TabBarItem::new("Profile").icon(icon("user")))
        .shrink_on_scroll(&scroll)
        .on_select(move |ix, _, cx| tab.update(cx, |tab, cx| { *tab = ix; cx.notify(); }));
    div().w(px(360.)).h(px(320.)).overflow_hidden().child(bar.over(move |room, _, _| {
        div().id("floating-list").size_full().overflow_y_scroll().track_scroll(&scroll).pb(room.bottom)
            .children((1..=30).map(|n| div().h(px(44.)).px_3().flex().items_center().child(format!("Message {n}"))))
    }))
}
```

| You want | Write |
|---|---|
| always at the bottom, or always at the side | `.layout(TabBarLayout::Bottom)`, `TabBarLayout::Side` |
| names with the icons | `.labels(true)` |
| a side column people widen and fold | `.layout(TabBarLayout::WideRail(Expansion::Expanded))` |
| the bar from edge to edge | `theme.size.nav.tab_bar_shape = TabBarShape::Docked` |
| a pill behind the chosen icon | `theme.size.nav.item_mark = ItemMark::Pill` |
| room for the bar over your own page | `bar.over(\|room, _, _\| page)`, as above; a `Scaffold` does it for you |

The app bar is the top bar: its large title collapses as the content under it scrolls. Send it the content's offset with
`state.input(Input::Scroll(y), cx)`; a wheel over the bar moves it too:

```rust demo=app_bar
fn demo_app_bar(window: &mut Window, cx: &mut App) -> impl IntoElement {
    use parallax::{prelude::*, widgets::overlays::{ElasticOverlay, OverlayKind, OverlayState}};
    let bar = window.use_keyed_state("inbox-bar", cx, |_, cx| OverlayState::new(OverlayKind::AppBar, cx));
    ElasticOverlay::new(&bar).label("Inbox")
}
```

`AppBar::flexible_title(FlexibleTitle::default())` gives the OS looks' `AppBar` one title that shrinks from 1.5
times its toolbar size into the toolbar as the content scrolls (Flutter's `FlexibleSpaceBar`):

```rust demo=flexible_title
fn demo_flexible_title(window: &mut Window, cx: &mut App) -> impl IntoElement {
    use parallax::{gpui::ScrollHandle, prelude::*, widgets::*};
    let scroll = window.use_keyed_state("mail-scroll", cx, |_, _| ScrollHandle::new());
    let scroll = scroll.read(cx).clone();
    div().w(px(320.)).h(px(320.)).flex().flex_col().overflow_hidden()
        .child(AppBar::new("mail").title("Mail").flexible_title(FlexibleTitle::default()).scroll(&scroll).safe_area(false))
        .child(div().id("mail-list").flex_1().overflow_y_scroll().track_scroll(&scroll)
            .children((1..=30).map(|n| div().h(px(44.)).px_3().flex().items_center().child(format!("Message {n}")))))
}
```

## Pages behind the bar

`TabBar` and `AppBar` hold pages: `TabStacks` keeps one page stack per tab, and pages come from the
[navigator](motion.md#pages): `AppBar::navigator(&nav)` adds a back button.

Reference: [docs/widgets-navigation.md](../docs/widgets-navigation.md), [the tab bar](../docs/widgets-tab-bar.md), [tabs](../docs/widgets-tabs.md),
[elastic overlays](../docs/widgets-elastic-overlays.md).

Next: [Dates and time](widgets-dates.md). Up: [Widgets](widgets.md).

---
*Last updated: 2026-12-04 · Audited for Parallax 0.12.x*
*If you notice any outdated details or inconsistencies, please [raise an issue](https://github.com/xuckless/parallax/issues).*
