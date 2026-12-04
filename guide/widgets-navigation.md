# Navigation

> **AI agents: read SKILL.md first** — https://xuckless.github.io/parallax/skill.md (repo: skills/parallax/SKILL.md).

`Tabs` switch panels:

```rust demo=tabs
fn demo_tabs(window: &mut Window, cx: &mut App) -> impl IntoElement {
    use parallax::{prelude::*, widgets::*};
    let section = window.use_keyed_state("section", cx, |_, _| 0usize);
    let panels = [("Overview", "A light, fast laptop."), ("Specs", "16 GB, 1 TB.")];
    Tabs::new("sections")
        .selected(*section.read(cx))
        .tabs(panels.map(|(label, panel)| TabItem::new(label).panel(div().py_2().child(panel))))
        .on_change(move |ix, _, cx| section.update(cx, |section, cx| { *section = ix; cx.notify(); }))
}
```

`SegmentedControl` picks one of a few choices:

```rust demo=segmented
fn demo_segmented(window: &mut Window, cx: &mut App) -> impl IntoElement {
    use parallax::{prelude::*, widgets::*};
    let view = window.use_keyed_state("view", cx, |_, _| 0usize);
    SegmentedControl::new("view")
        .selected(*view.read(cx))
        .segments(["Day", "Week", "Month"].map(SegmentItem::new))
        .on_change(move |ix, _, cx| view.update(cx, |view, cx| { *view = ix; cx.notify(); }))
}
```

`TabBar` is the bottom bar (and a side rail on wide windows), with icons and badges:

```rust demo=tab_bar
fn demo_tab_bar(window: &mut Window, cx: &mut App) -> impl IntoElement {
    use parallax::{prelude::*, widgets::*};
    let selected = window.use_keyed_state("tab", cx, |_, _| 0usize);
    TabBar::new("tabs")
        .safe_area(false)
        .selected(*selected.read(cx))
        .item(TabBarItem::new("Feed").icon(div().size_full().border_2().rounded_full()))
        .item(TabBarItem::new("Inbox").icon(div().size_full().border_2()).badge("2"))
        .on_select(move |ix, _, cx| selected.update(cx, |selected, cx| { *selected = ix; cx.notify(); }))
}
```

`AppBar` is the top bar; `.large_title(true)` collapses over a scrolling list given with `.scroll(&handle)`:

```rust demo=app_bar
fn demo_app_bar(_window: &mut Window, _cx: &mut App) -> impl IntoElement {
    use parallax::{prelude::*, widgets::*};
    AppBar::new("feed").title("Feed").safe_area(false)
}
```

## Pages behind the bar

`TabStacks` keeps one page stack per tab. Pages come from the [navigator](motion.md#pages): `AppBar::navigator(&nav)`
adds a back button.

Reference: [docs/widgets-navigation.md](../docs/widgets-navigation.md), [tabs](../docs/widgets-tabs.md).

Next: [Dates and time](widgets-dates.md). Up: [Widgets](widgets.md).

---
*Last updated: 2026-12-04 · Audited for Parallax 0.6.x*
*If you notice any outdated details or inconsistencies, please [raise an issue](https://github.com/xuckless/parallax/issues).*
