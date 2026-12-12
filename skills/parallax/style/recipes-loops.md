# Recipes: loops, numbers, keyframes

Up: [SKILL.md](../SKILL.md) · See also: [CSS to Parallax](css-to-parallax.md), [press, hover, toggle, variants](recipes-state.md), [enter and exit](recipes-enter-exit.md), [scroll-driven](recipes-scroll.md), [layout and shared elements](recipes-layout.md)

Each is a fragment of `render(&mut self, window, cx)`; `accent`, `surface`, `muted` are your theme colours, `ms(n)` is
`Duration::from_millis(n)`. Imports: [css-to-parallax.md](css-to-parallax.md).

```rust
// Skeleton: animate-pulse
div().h_4().w_48().rounded_md().bg(muted).animate("skeleton").animate_loop(&PULSE)

// Spinner: animate-spin
svg().path("icons/loader.svg").size_5().text_color(accent).animate_spin("spinner")

// Live dot: animate-ping behind a solid dot
div().relative().size_3()
    .child(div().absolute().inset_0().rounded_full().bg(accent).animate("ping").animate_loop(&PING))
    .child(div().relative().size_3().rounded_full().bg(accent))

// Scroll hint: animate-bounce
div().size_6().child(icon("chevron-down")).animate("hint").animate_loop(&BOUNCE)

// Number counter: animate(count, target, { duration: 0.8, ease: "easeOut" })
let shown = window.animated("revenue", self.revenue, Timing::new(ms(800), EASE_OUT), cx);
div().text_3xl().font_weight(FontWeight::BOLD).child(format!("${shown:.0}"))

// Progress bar that springs to each new value (0..1)
let p = window.animated("upload", self.progress, Spring::GENTLE, cx);
div().h_2().w_full().rounded_full().bg(muted).child(div().h_full().rounded_full().bg(accent).w(relative(p)))

// Shake on error: a new id replays it
div().id("field").child(input).animate(("shake", self.errors)).shake_x(None, px(6.)).duration(ms(400))

// Like pop: @keyframes { 0% { scale: 1 } 40% { scale: 1.3 } 100% { scale: 1 } }
heart.animate(("like", self.likes)).scale_keyframes(keyframes([(0.0, 1.0), (0.4, 1.3), (1.0, 1.0)]).ease([EASE_OUT]))
    .duration(DURATION_300)
```

Tips: an element needs `.id(..)` before `.transition(..)`, and `.transition(..)` goes after its other builder calls
(styles, `.scale`, `.translate_*`): what it returns takes only `.transition_delay` and `.starting_style`.
A chain replays when its id changes (`("shake", count)`). `Presence` needs keys and builders, not elements. Exact
names: the `pub` items in `plugins/style/src/` (repo).
