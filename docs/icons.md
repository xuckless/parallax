# Icons

[`parallax-icons`](../crates/icons/src/lib.rs) (`parallax::icons`): about 100 everyday icons as SVG path data, drawn by
GPUI's `PathBuilder`. The drawings are [Lucide's](../third_party/lucide/PORTED.md) (24 grid, 2 px stroke, round caps
and joins), ported near-verbatim ([data.rs](../crates/icons/src/data.rs), one row per icon, sorted by name).

## Use

```rust
use parallax::icons::icon;
icon("search").size(px(20.)).color(theme.colors.primary)   // instance over theme over default
```

With no colour the icon takes the text colour in effect (`currentColor`). An unknown name draws nothing and logs a
warning (never a tofu box).

## Look: [`IconStyle`](../crates/icons/src/style.rs)

Every number is a field with a cited default: `size` (16/20/24 = 8u/10u/12u, u = 2), `stroke` (2 at the 24 grid,
scaled with size), `cap`, `join` (round), `color` (`Inherit` or a theme role), `min_stroke_device_px` (1).
Precedence: `IconOverride` on the instance, then `IconTheme::style` (`theme.parts.icons`), then the default.
The icon's box and stroke land on whole device pixels, and the stroke never goes under one, so lines stay crisp at
any size. `geometry(&style, dpr)` is the justify table the [harness](widget-harness.md) page shows.

## Override and add

The theme holds the set: `theme.parts.icons.set`, an [`IconSet`](../crates/icons/src/set.rs).

- `set.with("search", &["M11 4a7 7 0 1 0 0 14 …"])` replaces a built-in or adds a name (absolute and relative
  M L H V C S Q T A Z; shapes in an icon must be strokes on the 24 grid).
- `set.with_svg("logo", svg_text)` reads a 24 x 24 SVG: `<path d>`, `<circle>`, `<ellipse>`, `<rect>`, `<line>`,
  `<polyline>`, `<polygon>`. A different `viewBox` is refused.
- To add to the built-in table itself: a row in `ICONS` (sorted) and in [PORTED.md](../third_party/lucide/PORTED.md).

## Morph

[`MORPHS`](../crates/icons/src/morph.rs): plus/x, menu/x, chevron-down/chevron-up, arrow-right/check, play/pause,
drawn originally on one skeleton (same commands, same order), so `Icon::morph("plus", "x", t)` interpolates and
never teleports (the owner's "morph over teleport" rule). `morph(a, b, t)` does it for any two drawings that share a
skeleton; others return `Error::Skeleton`. A pair's endpoints are its own drawings, close to but not identical with
the Lucide icons of the same name. Reduced motion may pass t = 0 or 1.

Harness page: `cargo run -p widget-harness -- --icons` (grid with names, size, stroke, colour, keylines, morph
scrubber). Credits: [NOTICE](../NOTICE).

---
*Last updated: 2026-12-08 · Audited for Parallax 0.6.x*
*If you notice any outdated details or inconsistencies, please [raise an issue](https://github.com/xuckless/parallax/issues).*
