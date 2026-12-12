# Recipes: layout and shared elements

Up: [SKILL.md](../SKILL.md) · See also: [CSS to Parallax](css-to-parallax.md), [press, hover, toggle, variants](recipes-state.md), [enter and exit](recipes-enter-exit.md), [scroll-driven](recipes-scroll.md), [loops, numbers, keyframes](recipes-loops.md)

Each is a fragment of `render(&mut self, window, cx)`; `accent`, `surface`, `muted` are your theme colours, `ms(n)` is
`Duration::from_millis(n)`. Imports: [css-to-parallax.md](css-to-parallax.md).

```rust
// Tab pill that slides between tabs (Framer layoutId)
div().flex().gap_1().children(tabs.iter().enumerate().map(|(i, label)| {
    div().id(("tab", i)).relative().px_3().py_1()
        .when(i == self.tab, |t| t.child(div().layout_id("tabs-pill").absolute().inset_0().rounded_full().bg(accent)))
        .child(div().relative().child(*label))   // relative: the label paints over the pill
        .on_click(cx.listener(move |this, _, _, cx| { this.tab = i; cx.notify() }))
}))

// Accordion: the body's height animates (Flutter's AnimatedSize; content centred while it grows)
div().flex_col()
    .child(div().id("q1").child("Shipping?").on_click(cx.listener(|this, _, _, cx| { this.expanded ^= true; cx.notify() })))
    .child(div().when(self.expanded, |d| d.child("We ship worldwide.")).animate_size("q1-body", Spring::GENTLE))
// known height instead: div().overflow_hidden().morph_layout("q1").h(px(if open { 120. } else { 0. }))

// Shared element: thumbnail → detail (the same layout id in consecutive frames)
match self.selected {
    None => div().grid().grid_cols(3).gap_2().children((0..9).map(|i| div().id(("thumb", i))
        .child(div().layout_id(("photo", i)).size_24().rounded_lg().bg(accent))
        .on_click(cx.listener(move |this, _, _, cx| { this.selected = Some(i); cx.notify() })))).into_any_element(),
    Some(i) => div().id("detail").child(div().layout_id(("photo", i)).w_full().h(px(360.)).bg(accent))
        .on_click(cx.listener(|this, _, _, cx| { this.selected = None; cx.notify() })).into_any_element(),
}

// Search box that grows on focus (Framer layout)
div().morph_layout("search").w(px(if self.searching { 320. } else { 120. })).with_transition(Spring::GENTLE)

// Reorder, insert, remove: siblings spring to their new places
div().flex_col().gap_2().animated_layout("todo", Spring::GENTLE).children(rows)
```

Tips: an element needs `.id(..)` before `.transition(..)`, and `.transition(..)` goes after its other builder calls
(styles, `.scale`, `.translate_*`): what it returns takes only `.transition_delay` and `.starting_style`.
A chain replays when its id changes (`("shake", count)`). `Presence` needs keys and builders, not elements. Exact
names: the `pub` items in `plugins/style/src/` (repo).
