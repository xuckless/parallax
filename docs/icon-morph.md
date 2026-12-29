# Icon morphs

Up: [icons](icons.md) · See also: [motion](motion.md), [animated SVG](animated-svg.md)

`icon(if open { "x" } else { "menu" }).morphs("menu-icon")`: an icon with an id glides to its new drawing when it is given
another name, or another [`chosen`](icons.md#filled) amount, than last time. It turns back at any moment, wants no frames at rest and
lands at once under reduced motion. How it moves: `.transition(..)` on the icon, then the global `IconMotion` (`Theme::set` makes it `motion.fast_spatial`), then a spring
of 150 ms without a bounce. `Icon::morph(a, b, t)` is one frame, for a value of your own.

**Any two drawings of the set do**, the app's own included ([`IconMorph`](../crates/icons/src/between.rs)):

- Strokes go to the strokes that cost the least way: a line stays a line, a circle round, and shapes that move as they are
  win over shapes that change.
- A stroke with no partner is cut from the stroke it lies on (a bell's outline in two), or grows out of the nearest point of
  another; going, it folds back in.
- One drawing in two directions (arrows, chevrons) turns as a whole.
- Fills go to fills and holes to holes; a drawing of lines alone and one of fills alone cross-fade.
- A [filled](icons.md#filled) icon goes into another filled one as a filled shape.
- Work that is done writes its tick: the pairs in `DRAWN` (a loader to a check) are not mixed. The one is taken back along
  its lines while the other is drawn along its own.
- Past a cost (`TANGLE`, found by eye) nothing in between can be read: the two cross-fade, smaller where they are gone
  (`IconMorph::fades`). A bin to a cross does, a cart to a tick.

**By hand:** a row in [`MORPHS`](../crates/icons/src/morph.rs) wins over the rule: both icons on one skeleton (the same commands
in the same order), each end drawn exactly as the icon is.

## Cost

A match takes 0.2 ms on average, 1.2 ms at most (60 pairs, release build, a desktop CPU), once; 128 are kept. A frame paints in
about the time of an icon that has moved: 12.5 µs against 11.4 µs; an icon at rest is kept and takes 4.7 µs. To look at pairs:
`widget-harness --icon-morphs sheet.png` (or `film.mp4`, or `cost` for numbers).


---
*Last updated: 2026-12-29 · Audited for Parallax 0.11.x*
*If you notice any outdated details or inconsistencies, please [raise an issue](https://github.com/xuckless/parallax/issues).*
