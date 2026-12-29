# Icons

> **AI agents: read SKILL.md first** — https://parallaxrs.dev/skill.md (repo: skills/parallax/SKILL.md).

The whole Lucide set is built in as `parallax::icons`: about 2,200 icons, stored as SVG path data on a 24 grid and
stroked by GPUI at any size. Use Lucide's names (`circle-check`, `house`) or any Lucide alias (`check-circle`,
`home`), as on lucide.dev. Lucide is outline only; `.chosen(1., 1.5)` fills an icon.

```rust
use parallax::icons::icon;
icon("search").size(px(20.)).color(theme.colors.primary)
```

With no colour an icon takes the text colour in effect. An unknown name draws nothing and logs a warning, never a
box. The look's numbers are fields of `IconStyle`: `size` (16, 20 or 24), `stroke` (2 at the 24 grid, scaled with
size), `cap`, `join`, `color`. Precedence: the instance, then `theme.parts.icons`, then the default; the box
lands on whole device pixels and the stroke scales with it, so icons of different sizes have one weight.

## Override and add

The theme holds the set, an `IconSet`; replace a built-in or add a name with path data or an SVG:

```rust
theme.parts.icons.set = theme.parts.icons.set
    .with("search", &["M11 4a7 7 0 1 0 0 14"])?       // path data on the 24 grid
    .with_svg("logo", include_str!("logo.svg"))?;     // as Figma, Illustrator or Inkscape export it
```

An SVG can have any `viewBox`, groups, fills and strokes. It has one colour, the theme's. Lines that all look alike take the
theme's stroke, so your icon weighs the same as the ones beside it. What an icon cannot hold (a second colour, a gradient, text)
is an error that says so. `IconSet::with_grid(15.)` (before `with`) is for path data drawn on another grid than 24.

## Morph

Give an icon an id with `morphs`, then give it another name: it glides there.

```rust demo=icon_morph
fn demo_icon_morph(window: &mut Window, cx: &mut App) -> impl IntoElement {
    use parallax::{icons::icon, prelude::*, widgets::*};
    let on = window.use_keyed_state("icon-morph", cx, |_, _| false);
    let shown = *on.read(cx);
    let pairs = [("menu", "x"), ("play", "pause"), ("bell", "bell-off"), ("sun", "moon"), ("loader-circle", "check"), ("house", "settings")];
    div().flex().flex_col().items_center().gap_4()
        .child(div().flex().gap_6().children(pairs.map(|(a, b)| {
            icon(if shown { b } else { a }).size(px(40.)).morphs(a)
        })))
        .child(Button::new("icon-morph-toggle").child("Morph").on_click(move |_, _, cx| {
            on.update(cx, |on, cx| { *on = !*on; cx.notify(); })
        }))
}
```

Any two icons do, yours too. It can turn back halfway, and under reduce motion it lands at once. Two icons too unlike to morph
cross-fade. For another speed: `.transition(Spring::SNAPPY)` on the icon, or the global `IconMotion` for all of them. To move it
by a value of your own, `Icon::morph("plus", "x", t)` draws one moment of it.

Next: [Theming](theming.md). Up: [Widgets](widgets.md).

---
*Last updated: 2026-12-29 · Audited for Parallax 0.11.x*
*If you notice any outdated details or inconsistencies, please [raise an issue](https://github.com/xuckless/parallax/issues).*
