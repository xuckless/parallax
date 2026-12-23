# Animated SVG

Up: [plugins](plugins.md) · See also: [icons](icons.md), [CSS-style motion](plugin-style.md), [motion](motion.md)

`parallax-animated-svg` (`plugins/animated-svg`, on the facade only) draws SVG markup with CSS: selectors, custom
properties and `@keyframes`. Use it for characters, illustrations and loaders made of many moving parts, or to share
drawings with a web page. For a one-colour icon use [`parallax::icons`](icons.md); for a still picture, GPUI's `img`.

## Using it

1. [`Stylesheet::parse(css)`](../plugins/animated-svg/src/css/sheet.rs), once per sheet. `<style>` elements in the SVG count too.
2. `Surroundings::new(cx)` is what the CSS sees around the drawing: `.inside(".pet.walking:hover")` for each element,
   outermost first, `.variable("--speed", "2")`, `.colour(..)` for `currentColor`.
3. [`Drawing::parse(svg, &sheet, &surroundings)`](../plugins/animated-svg/src/drawing.rs), when one of the three changes.
   `drawing.skipped()` lists what it asks for that isn't drawn: log it while you make a drawing.
4. [`animated_svg(id, drawing)`](../plugins/animated-svg/src/element.rs) in `render`. It fits the `viewBox` to the element
   (`Fit`), `.at(time)` holds one moment, `.label(..)` names it for screen readers.

**Changing state** is another drawing under the same id: parts that are in both (the same `id`, or the same place, tag
and class) go on with the animations they share, new ones start. The [example](../plugins/animated-svg/example/src/lib.rs)
does this on hover.

## What it reads

| | |
|---|---|
| Elements | `svg` (nested too), `g`, `path`, `rect`, `circle`, `ellipse`, `line`, `polyline`, `polygon`, `text`, `use`, `defs`, `clipPath`, `style` |
| Selectors | type, `.class`, `#id`, `[name]`, `[name=value]`, `:not()`, `:root`, the `:nth-*`, `:first-*` and `:last-*` family, all four combinators; `:hover`, `:focus` and the like on the surroundings |
| Values | `var()` with fallbacks, `calc()`, `%`, every CSS colour, `transform` with `translate`, `rotate`, `scale`, `transform-origin`, `transform-box` |
| Animated | `transform`, `opacity`, `fill`, `stroke`, `stroke-width`, `stroke-dashoffset` (with `pathLength`: a line that draws itself), `offset-distance` |
| Timing | every `animation-*` longhand and the shorthand, `cubic-bezier()`, `steps()`, easing per keyframe |

To animate another property, add a row to `PROPERTIES`; for a unit, an easing or a media query, to its table.

## Frames and reduced motion

A drawing that never ends is a GPUI paint animation (patch 0132): it is painted before each present and renders no view.
One that ends draws its view until it is over, then asks for nothing.

Every part is tessellated for each frame at the display's rate: the example's four drawings (about 35 shapes) take 29 % of
one core at 120 Hz on an Apple laptop. For a drawing that is always on screen, drive `.at(time)` from a slower timer.

`Surroundings::new` follows the app's and the OS's reduced motion ([motion-reduce.md](motion-reduce.md)). If the CSS has
a `prefers-reduced-motion` query, that decides. Otherwise what ends jumps to its end and what never ends doesn't start.
Parse again when the setting changes.

## Limits

- **Gradients and patterns** are one colour, the mean of the gradient's stops (or the fallback in the paint). `filter`,
  `mask`, `<image>`, `<tspan>`, SMIL (`<animate>`) and CSS `transition` are not drawn. All are in `skipped()`.
- **A `clipPath`** cuts with one convex shape.
- **`opacity` fades each shape**, not the group as one picture: overlapping shapes show through each other.
- **Strokes keep one width** under an uneven scale, and **text** stays upright; a part's box around text is estimated.
- An animated `fill` or `stroke` colours the shape it is on: children don't inherit the moving colour.
- `<use>` stops at 20,000 parts, and never shows what it is inside; a shape with over 10,000 dashes is drawn solid.
- Nothing is cut at the `viewBox`: style the element with `overflow_hidden()` if it should be.

Checked by eye against Chrome at the same moments, on macOS.

---
*Last updated: 2026-12-23 · Audited for Parallax 0.10.x*
*If you notice any outdated details or inconsistencies, please [raise an issue](https://github.com/xuckless/parallax/issues).*
