# Icons

[`parallax-icons`](../crates/icons/src/lib.rs) (`parallax::icons`): the whole [Lucide](../third_party/lucide/PORTED.md)
set (2177 icons, 2512 names with aliases, Lucide `1.89.0`) as SVG path data, drawn by GPUI's `PathBuilder` on Lucide's
24 grid, 2 px stroke, round caps and joins. Lucide is outline only (a few tiny dots Lucide fills are drawn as strokes,
which covers them the same); [the filled form of an icon](#filled) is derived.

## Use

```rust
use parallax::icons::icon;
icon("search").size(px(20.)).color(theme.colors.primary)   // instance over theme over default
```

Names are Lucide's (`circle-check`, `house`), every Lucide alias (`check-circle`, `home`, deprecated ones too) and
Parallax's own 101 names from before the full set ([`PARALLAX_NAMES`](../crates/icons/src/names.rs): `back`, `cart`,
`share` …), which win where a Lucide name is spelt the same. With no colour the icon takes the text colour in effect
(`currentColor`). An unknown name draws nothing and logs a warning (never a tofu box).

## Look: [`IconStyle`](../crates/icons/src/style.rs)

Every number is a field with a cited default: `size` (16/20/24 = 8u/10u/12u, u = 2), `stroke` (2 at the 24 grid,
scaled with size), `cap`, `join` (round), `color` (`Inherit` or a theme role), `min_stroke_device_px` (1).
Precedence: `IconOverride` on the instance, then `IconTheme::style` (`theme.parts.icons`), then the default.
The box lands on whole device pixels. The stroke scales with the icon and is not rounded, so icons of different sizes
have one weight at every scale; it never goes under one device pixel.

## Filled

`icon("house").chosen(amount, stroke)` is the icon `amount` (0 to 1) of the way to its chosen look, which a
[tab bar](widgets-tab-bar.md) gives its chosen item. [The rule](../crates/icons/src/filled.rs): a closed outline
fills; a line inside it stays as a gap (a letter's flap, a clock's hands), a closed shape inside it as a hole (a gear's
middle); a line outside stays a line (a bell's clapper). An icon with no closed outline, one whose gaps would cross, and
one that no longer reads when filled (a magnifier) gets lines `stroke` times as thick instead. Where the rule draws an
icon wrong (a house whose door would close, open shoulders), `FORMS` holds its drawing: add a row to correct another.
A drawing of your own (`IconSet::with`, `with_svg`) follows the rule too.

## Override and add

The theme holds the set: `theme.parts.icons.set`, an [`IconSet`](../crates/icons/src/set.rs). Every
`IconSet::default()` shares the one built-in table (parsed paths included), and painted paths are cached by
drawing, size and position, so a repaint builds again only the icons that moved or changed.

- `set.with("search", &["M11 4a7 7 0 1 0 0 14 …"])` replaces a built-in or adds a name (absolute and relative
  M L H V C S Q T A Z; strokes on the 24 grid).
- `set.with_grid(15.)` puts the set's own drawings on a 15 x 15 grid (default 24), before `with` and `with_svg`: they are
  scaled from it and the stroke is in its units; built-ins stay on 24 (`IconSet::grid_of(name)` says which).
- `set.with_svg("logo", svg_text)` reads a 24 x 24 SVG (the set's grid): `<path d>`, `<circle>`, `<ellipse>`, `<rect>`, `<line>`,
  `<polyline>`, `<polygon>`. A different `viewBox` is refused. Comments, `<?…?>`, CDATA and `<!DOCTYPE>` are skipped
  whole (a commented-out shape is not drawn); a `<rect>` radius follows SVG's rule (one given serves both, each
  capped at half its side, negative refused); an odd `points` count is an error.

## The generated table: updating Lucide

[`generated/lucide.rs`](../crates/icons/src/generated/lucide.rs) is written by
[`parallax-icons-gen`](../crates/icons-gen/src/main.rs) and committed, so crates.io builds never fetch. Never edit it.

```sh
scripts/lucide-fetch.sh 1.90.0                  # icons/*.svg + *.json into target/lucide/1.90.0 (git-ignored)
cargo run -p parallax-icons-gen -- 1.90.0       # rewrites generated/lucide.rs, prints name clashes
```

The generator turns shapes into path strings with `svg_paths` (the same code `with_svg` uses), reads `aliases` from
each `.json`, and keeps static tables (`ICONS`, `ALIASES`, `LUCIDE_TAG`): one copy of the data, no code per icon.
Precedence per name: Parallax name, then Lucide name, then Lucide alias. A `PARALLAX_NAMES` target Lucide dropped
fails the run. After it: diff the output, update the tag in [PORTED.md](../third_party/lucide/PORTED.md), `NOTICE`
and the CHANGELOG. [`fetch`](../scripts/lucide-fetch.sh) takes release tags only (track releases, never `main`).

## Morph

`icon(if open { "x" } else { "menu" }).morphs("menu-icon")`: an icon with an id glides to its new drawing when it is given
another name, or another [`chosen`](#filled) amount, than last time. It turns back at any moment, wants no frames at rest and
lands at once under reduced motion. How it moves: `.transition(..)` on the icon, then the global `IconMotion` (a theme sets it to
`motion.fast_spatial`), then a spring of 300 ms without a bounce. `Icon::morph(a, b, t)` is one frame, for a value of your own.

**Any two drawings of the set do**, the app's own included ([`IconMorph`](../crates/icons/src/between.rs)):

- Strokes go to the strokes that cost the least way: a line stays a line, a circle round, and shapes that move as they are
  win over shapes that change.
- A stroke with no partner is cut from the stroke it lies on (a bell's outline in two), or grows out of the nearest point of
  another; going, it folds back in.
- One drawing in two directions (arrows, chevrons) turns as a whole.
- Past a cost (`TANGLE`, found by eye) nothing in between can be read: the two cross-fade, smaller where they are gone
  (`IconMorph::fades`). A bin to a cross does, a cart to a tick.

**By hand:** a row in [`MORPHS`](../crates/icons/src/morph.rs) wins over the rule: both icons on one skeleton (the same commands
in the same order), each end drawn exactly as the icon is.

A match is kept (128 at most, by the drawings' content). To look at pairs:
`widget-harness --icon-morphs sheet.png` (or `film.mp4`, or `cost` for numbers).

Harness page: `cargo run -p widget-harness -- --icons` (every icon with its name, a name search, size, stroke,
colour, keylines, morph scrubber). Credits: [NOTICE](../NOTICE).

---
*Last updated: 2026-12-10 · Audited for Parallax 0.11.x*
*If you notice any outdated details or inconsistencies, please [raise an issue](https://github.com/xuckless/parallax/issues).*
