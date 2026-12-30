# Glass behaviours in the widgets

What a look can make its glass surfaces do beyond being glass. Each is a field of [`GlassTokens`](../crates/widgets/src/glass.rs) (`theme.material.glass`) whose default keeps
today's drawing, a pure rule in [glass.rs](../crates/widgets/src/glass.rs) or [glow.rs](../crates/widgets/src/glow.rs),
and one place a widget reads it. The renderer side is fork patch 0158 ([material.md](material.md)); the curves are the
owner's glass shader (private) @ 8bba8d9 ([ledger](../third_party/owner-glass/PORTED.md)). Only glass moves: a solid
material is returned as it is, so the Solid tier and reduced transparency draw what they always did.

| Row | Token | Reads it | Rule | Frames |
|---|---|---|---|---|
| G13 glow | `glow` (default on) | `Button` surface, a toggle's indicator, the segmented thumb: when the part's styles give it a built-in backdrop (not a lens: light would hide its edge) | `glow::Glow`: a press lights the glass at the finger (`BackdropMaterial::glow_at`); the held light eases up at 22/s, down at 5.5/s, and spreads 520 px/s from 34 px; a release blooms a tap (radius 46 + 520·age px, intensity `s·e^(-3.4·age)` after a 0.05 s rise) | only while light shows |
| G15 group | `merge` (9 px) | [`GlassGroup`](../crates/widgets/src/glass.rs), any container | children's backdrops melt into one smooth-union glass (`Styled::backdrop_group`, at most 16); members' shadows land above it, so give them to the group | none |
| G15 morph | `morph` (default off) | `Popover` surface, a trigger's top `Menu` | `morph_material`: the surface grows out of its trigger's rect (corner radius `radius.md`) as the reveal runs 0 to 1, and back on close | the reveal's own |
| G16 sheet | `sheet_full` (default none) | a bottom `Dialog` sheet with two or more detents | `detent_material`: one material row per detent (`material.sheet` below the largest, `sheet_full` at it), blended by the sheet's height while it is dragged | the drag's own |
| G17 edge | `edge_fade` (default 0) | `AppBar`; a bottom `TabBar` given `scrolls_under` or `hide_on_scroll` | `scroll_edge_material`: the bar's glass is masked from full at the outer edge to `1 - edge_fade` at the inner while content scrolls under it (`BackdropMaterial::mask`); `under` follows `motion.tint` (the tab bar: `theme.motion.bar`, while content is left below) | the tint's own |
| G18 stretch | `stretch` (default 0) | the sliding indicator of `Tabs` and `SegmentedControl` | `stretch`: along the faster axis of the indicator's spring velocity the bounds grow by 0.28 per px of pull and thin by 0.05 across it, the head where it is going | the indicator's own |
| G19 arrive | none: any glass `material.toast` or centred dialog `material.surface` | `Toast`, a centred `Dialog` | `arrive_material`: the glass swells in by its optics (parallax-motion's `Arrive` at the presence), unfaded, its saturation, stain and luminosity going from neutral to the glass's with the presence, its content arriving a beat later (`settle`); a solid fades as before, and so does glass in a window that draws no blur (`MaterialTier::Solid`) | the presence's own; its shadow comes with it |
| Springs | `motion` (default none; the neutral look `GlassMotion::NEUTRAL`) | popups, a centred `Dialog`, a neutral `Toast`, `SegmentedControl`, `TabBar`, a glass `Button`, held thumbs | `glass_transition`, below | the motion's own |
| Lens | `lens` (default none; the neutral look `BackdropMaterial::lens`) | a held `Slider` thumb and `Switch` knob; the `SegmentedControl`'s thumb while it is held or slides (above the labels) and a `TabBar`'s pill, in a look that has one, while it slides (behind the icons) | `held_material`: a held thumb runs from its solid colour to the lens and grows by the source's 245 : 132, at most 6 px a side. A selection lifts as it sets off and lands from a quarter of its length before its place (`in_flight`), without a bounce (`close`). At rest, and at the Solid tier, every one is the plain thumb or pill: no lens, no second capture | the press's and the slide's own |

## Bounce

Only glass bounces. One function, [`glass_transition`](../crates/widgets/src/glass_motion.rs), picks the spring: a part whose material is
a backdrop, in a look that sets `motion`, in a window that draws glass, gets the glass spring; every other gets the theme's own
transition. A widget never asks. `.motion(…)` on the widget still wins. A change of spring keeps place and speed, and under
reduced motion both land at once.

| `GlassMotion` | Pace (rad/s) | Damping | Moves |
|---|---|---|---|
| `press` | 16 | .60 | a held part swells to 1.08, at most 6 px a side |
| `hover_across`, `hover_up` | 30, 30 | 1, 1 | under the pointer a glass button widens to 1.04 and rises 8 % of its height |
| `select` | 14 | .75 | the segmented thumb slides |
| `open`, `close` | 37, 47 | 1 | a popup comes in 180 ms, goes in 140 |
| `cross` | 16 | .58 | no built-in widget since 0.11.2; for an app's own glass |
| `bar` | 15.7 | .85 | the floating tab bar's shape, or a look's pill, settles |

Closing, colours and opacity never bounce, and a sheet stays on its edge.

## Cards and fields

Bars, menus, popovers, tooltips, dialogs, sheets and toasts lie over content and are frosted. Cards and text fields lie on the
plain page, many at once, where a frosted pane looks the same and costs a capture each. So the neutral look paints them solid, in
the very colour the glass would show there. An app with a photo behind its cards sets one value:

```rust
theme.material.card = Material::frosted(theme.colors.surface);      // and material.field, with colors.background
```

## Labels on glass

- A labelled `Button` whose surface is clear or stained glass is `busy()`: words behind it do not run into its label.
  `Button::over_text(false)` turns that off over a photo or a plain area; an icon alone stays clear. Its
  variant's fill is left out: it would hide the glass.
- [`stained(glass)`](../crates/widgets/src/glass_ink.rs) finds the ink for a tint: near-black or white, with the least change of tint and
  the least cover that reads 4.5 : 1 over any grey page. Work it out when the theme or the tint changes, not in `render`.
- Frosted surfaces hold the main ink at 4.5 : 1 over any page. Quiet text (`muted_foreground`) holds it over the theme's own page;
  dialogs, sheets and toasts are washed as busy glass is, so it holds over the scrim too.
- Focused glass gets no ring, glow or rim.

## Notes

- **One glow slot.** A material has one glow, so the brighter of the held light and the newest tap shows. The source
  sums them and adds a breathing swell to the held light; both are dropped.
- **Where glass comes from.** A button, toggle or thumb glows only when its resolved part style has a backdrop: the
  app's or the theme sheet's `.part(ButtonPart::Surface, |s| s.backdrop(...))`, the theme's `material.control` for a
  segmented thumb. Nothing is added to a solid part.
- **Pull.** The source stretches a slider by how far a drag overshoots its end. A sliding indicator has no overshoot, so
  the pull is its speed times 0.06 s (`PULL_SECONDS`, Parallax's own constant); the 0.28, 0.05 and the centre shift
  are the source's. A look sets `stretch` to scale it.
- **Shadows.** A lens takes no shadow ring (its outline sits there), and its soft shadow comes up with it (`held_shadows`).
- **Arrive.** G19's curve is [motion-arrive.md](motion-arrive.md). The widgets take its material only: the bead's
  scale and the content's later `settle` need an element transform, so the content shows with the glass.

## Checks

Unit rows: `glow.rs` (tap and held curves, the part's light state, frames asked only while lit), `glass.rs` (morph,
detent blend, edge mask, stretch, arrive). Painted backdrops are not readable from the widgets' tests (the test platform's
`backdrops()` is crate-private in GPUI), so the picture itself is an end-phase check: the Gallery on a look with
`glow`, `morph`, `sheet_full`, `edge_fade` and `stretch` set, in the glass check row of the presets checks.

---
*Last updated: 2026-12-29 · Audited for Parallax 0.12.x*
*If you notice any outdated details or inconsistencies, please [raise an issue](https://github.com/xuckless/parallax/issues).*
