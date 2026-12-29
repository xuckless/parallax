# Icons

Up: [SKILL.md](../SKILL.md) · See also: [guide page](../../../guide/icons.md), [widgets](widgets.md), [how the set is made](../../../docs/icons.md)

`parallax-icons` is built in as `parallax::icons`: the whole Lucide set (about 2,200 outline icons by Lucide's names
and aliases, SVG path data on a 24 grid) drawn by GPUI. `icon("search").size(px(20.)).color(c)`; with no colour it takes the text colour. Look numbers
(size, stroke, caps, colour) are fields of `IconStyle`: instance over `theme.parts.icons` over the default. Override or
add icons by data on the theme's set: `set.with("name", &["M11 4a7 7 0 1 0 0 14"])?` for path data, or
`set.with_svg("logo", svg_text)?` for an SVG as design tools export it (any viewBox, fills and strokes, one colour).
`icon(if open { "x" } else { "menu" }).morphs("id")` glides to its new name by itself, for any two icons;
`Icon::morph("plus", "x", t)` draws one moment of it. An icon set on another grid: `IconSet::with_grid`; a filled form: `.chosen(..)`; how all icons glide: the global `IconMotion`; two
drawings of your own: `IconMorph` ([icon-morph.md](../../../docs/icon-morph.md)). An unknown name draws nothing and logs a warning. Exact names: `api/parallax-icons.txt`.
