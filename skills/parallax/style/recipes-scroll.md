# Recipes: scroll-driven

Up: [SKILL.md](../SKILL.md) · See also: [CSS to Parallax](css-to-parallax.md), [press, hover, toggle, variants](recipes-state.md), [enter and exit](recipes-enter-exit.md), [layout and shared elements](recipes-layout.md), [loops, numbers, keyframes](recipes-loops.md)

Each is a fragment of `render(&mut self, window, cx)`; `accent`, `surface`, `muted` are your theme colours, `ms(n)` is
`Duration::from_millis(n)`. Imports: [css-to-parallax.md](css-to-parallax.md).

```rust
// Reading progress: animation-timeline: scroll()
div().absolute().top_0().left_0().h_1().bg(accent).w(relative(scroll().progress(&self.scroll)))

// Parallax header: useTransform(scrollY, [0, 300], [0, -100]) and a fade
let y = scroll_value(&self.scroll, [0., 300.], [px(0.), px(-100.)]);
let fade = scroll_value(&self.scroll, [0., 200.], [1.0_f32, 0.0]);
div().id("page").overflow_y_scroll().track_scroll(&self.scroll)
    .child(div().h(px(320.)).bg(accent).opacity(fade).child(div().mt(y).child("Hero")))
    .children(sections)

// Reveal on scroll: animation-timeline: view(); animation-range: entry
div().id("feed").overflow_y_scroll().track_scroll(&self.scroll).children((0..20).map(|i| {
    card(i).animate(("reveal", i)).fade_in().slide_y(0.3, 0.0)
        .scroll_timeline(&self.scroll, view(i, ViewRange::Entry))
}))
```

Tips: an element needs `.id(..)` before `.transition(..)`, and `.transition(..)` goes after its other builder calls
(styles, `.scale`, `.translate_*`): what it returns takes only `.transition_delay` and `.starting_style`.
A chain replays when its id changes (`("shake", count)`). `Presence` needs keys and builders, not elements. Exact
names: the `pub` items in `plugins/style/src/` (repo).
