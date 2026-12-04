# Motion

> **AI agents: read SKILL.md first** — https://xuckless.github.io/parallax/skill.md (repo: skills/parallax/SKILL.md).

`parallax::motion`, built on GPUI's own animation element and springs. Nothing animating means no frames, and reduce
motion is obeyed from the OS.

## A value that follows its target

`window.animated(key, target, transition, cx)` returns the current value; change the target and it animates there,
keeping its velocity.

```rust demo=animated
fn demo_animated(window: &mut Window, cx: &mut App) -> impl IntoElement {
    use parallax::{motion::*, prelude::*, widgets::*};
    let wide = window.use_keyed_state("wide", cx, |_, _| false);
    let width = window.animated("width", px(if *wide.read(cx) { 300. } else { 80. }), Spring::GENTLE, cx);
    div().flex().flex_col().gap_2()
        .child(div().h(px(24.)).w(width).bg(rgb(0xff4a1c)))
        .child(Button::new("toggle").child("Toggle").on_click(move |_, _, cx| {
            wide.update(cx, |wide, cx| { *wide = !*wide; cx.notify(); })
        }))
}
```

A transition is `Spring::GENTLE` (also `WIGGLY`, `SNAPPY`) or `Timing::new(duration, Curves::EASE_IN_OUT)`. Every
Flutter curve is a constant on `Curves`. `Motion<T>` is the same thing as a field, with `track` and `release` for
gestures.

## Chains

`.animate(id)` on an element, then effects as data: `fade_in`, `slide_x`, `move_y`, `scale`, `tint`, `shake`.
`.then()` starts the next row after the last.

```rust demo=chain
fn demo_chain(_window: &mut Window, _cx: &mut App) -> impl IntoElement {
    use parallax::{motion::*, prelude::*};
    use std::time::Duration;
    div().size(px(48.)).bg(rgb(0xff4a1c))
        .animate("chip")
        .fade_in().duration(Duration::from_millis(300))
        .then().scale(0.6, 1.)
}
```

Entering and exiting presets (`FadeIn`, `SlideInUp`, `ZoomIn`, `BounceIn`, …) work with `Presence`, which keeps a
removed child while it leaves. `AnimateList` staggers children.

## Pages

A `Navigator` is a page stack with per-platform transitions and back handling.

```rust
let nav = cx.new(|cx| Navigator::new([Route::new(|_, _, _| home().into_any_element()).name("/")], cx));
nav.update(cx, |nav, cx| drop(nav.push::<()>(Route::new(|_, _, _| detail().into_any_element()), window, cx)));
```

The transition per target (Android predictive back, iOS Cupertino, Windows and Linux zoom) comes from the behaviour
table; `Route::page_transition` overrides it. Heroes fly shared elements between routes.

## Arrive

`Arrive` makes glass materialise by its optics instead of fading: `Arrive::new(BackdropMaterial::glass(), 0.22)`,
then `arrive.frame(k, origin)` for a `k` from any driver ([Glass](glass.md)).

Reference: [motion](../docs/motion.md), [values](../docs/motion-values.md), [navigator](../docs/motion-navigator.md),
[page transitions](../docs/motion-page-transitions.md), [arrive](../docs/motion-arrive.md).

API: [docs.rs/parallax-motion](https://docs.rs/parallax-motion), [api/parallax-motion.txt](../api/parallax-motion.txt).

Next: [Glass](glass.md). Up: [Guide](README.md).

---
*Last updated: 2026-12-04 · Audited for Parallax 0.6.x*
*If you notice any outdated details or inconsistencies, please [raise an issue](https://github.com/xuckless/parallax/issues).*
