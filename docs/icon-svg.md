# An icon from an SVG file

Up: [icons](icons.md) · See also: [icon morphs](icon-morph.md), [animated SVG](animated-svg.md)

`IconSet::with_svg(name, svg_text)` reads a file as design tools export it ([svg.rs](../crates/icons/src/svg.rs)). usvg, which
GPUI draws SVG with, does the reading: keep both at one version, so an app holds it once.

- **Any `viewBox`:** the longer side fills the set's grid, the shorter is centred. Groups, transforms, `<use>`, CSS classes,
  `style`, a frame that clips nothing.
- **Fills** by the even-odd or non-zero rule beside **strokes**, each with its width, cap and join. It is drawn from paths, so
  it is sharp at every size.
- **Lines all alike take the theme's stroke,** cap and join, so your line icon has one weight with Lucide's. A drawing with
  fills, or with several kinds of line, keeps its own widths. `chosen` then thickens its lines.
- **One colour,** which the icon's own replaces; black and `currentColor` are the same. A second one is `Error::Colours`: draw
  that file with [parallax-animated-svg](animated-svg.md) or `img`.
- **What an icon cannot hold is an error that names it** (`Error::Unsupported`): gradients, opacity, masks, clips that cut,
  filters, dashes, `<text>`, `<image>`, a stroke under an uneven scale.
- A file that names no paint at all (no `fill`, no `stroke`) is lines, as before 0.11.2, where SVG would fill it black. For the
  filled icons of Material, Font Awesome or Simple Icons use `IconSet::with_filled_svg`: there it is filled.
- `parse_svg` and `svg_paths`, which the generator uses, still read plain lines on the grid alone.

---
*Last updated: 2026-12-29 · Audited for Parallax 0.11.x*
*If you notice any outdated details or inconsistencies, please [raise an issue](https://github.com/xuckless/parallax/issues).*
