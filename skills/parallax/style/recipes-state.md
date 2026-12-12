# Recipes: press, hover, toggle, variants

Up: [SKILL.md](../SKILL.md) · See also: [CSS to Parallax](css-to-parallax.md), [enter and exit](recipes-enter-exit.md), [scroll-driven](recipes-scroll.md), [layout and shared elements](recipes-layout.md), [loops, numbers, keyframes](recipes-loops.md)

Each is a fragment of `render(&mut self, window, cx)`; `accent`, `surface`, `muted` are your theme colours, `ms(n)` is
`Duration::from_millis(n)`. Imports: [css-to-parallax.md](css-to-parallax.md).

```rust
// Button press: active:scale-95 with a spring
div().id("buy").px_4().py_2().rounded_lg().bg(accent)
    .on_mouse_down(MouseButton::Left, cx.listener(|this, _, _, cx| { this.pressed = true; cx.notify() }))
    .on_mouse_up(MouseButton::Left, cx.listener(|this, _, _, cx| { this.pressed = false; cx.notify() }))
    .scale(if self.pressed { 0.95 } else { 1. })
    .transition(Props::TRANSFORM, Spring::SNAPPY)

// Card hover lift: hover:-translate-y-1 hover:shadow-lg transition duration-200 ease-out
div().id("card").p_6().rounded_xl().bg(surface)
    .when(self.hovered, |s| s.shadow_lg()).when(!self.hovered, |s| s.shadow_sm())
    .on_hover(cx.listener(|this, h: &bool, _, cx| { this.hovered = *h; cx.notify() }))
    .translate_y(px(if self.hovered { -4. } else { 0. }))
    .transition(Props::SHADOW | Props::TRANSFORM, Timing::new(DURATION_200, EASE_OUT))

// Toggle colours: transition-colors
div().id("chip").bg(if on { accent } else { muted }).text_color(if on { surface } else { accent })
    .transition(Props::COLORS, Timing::new(DURATION_150, EASE_IN_OUT))

// Hover-revealed action: group-hover:opacity-100
div().id("row").group("row").flex().justify_between().child("Item")
    .child(div().opacity(0.).group_hover("row", |s| s.opacity(1.)).child("Edit"))

// Responsive, dark and motion-safe variants: md:flex-row md:p-8 dark:bg-* motion-safe:hover:shadow-lg
div().flex_col().p_4().bg(surface)
    .at(SizeClass::Medium, window, |s| s.flex_row().p_8())
    .dark(cx, |s| s.bg(dark_surface))
    .motion_safe(cx, |s| s.hover(|h| h.shadow_lg()))
```

Tips: an element needs `.id(..)` before `.transition(..)`, and `.transition(..)` goes after its other builder calls
(styles, `.scale`, `.translate_*`): what it returns takes only `.transition_delay` and `.starting_style`.
A chain replays when its id changes (`("shake", count)`). `Presence` needs keys and builders, not elements. Exact
names: the `pub` items in `plugins/style/src/` (repo).
