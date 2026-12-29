# Liquid glass

The glass of our neutral look: five kinds, one shader, one table of rows (`gpui/src/material_liquid.rs`, fork patch
[0290](../patches/0290-liquid-glass-record.patch)). Drawn by [0291](../patches/0291-liquid-glass-wgpu.patch) (wgpu, WebGL2),
[0292](../patches/0292-liquid-glass-metal.patch) (Metal) and [0293](../patches/0293-liquid-glass-d3d11.patch) (Direct3D 11). Ported from Liquid
Glass UI ([ledger](../third_party/liquid-glass-ui/PORTED.md)). `glass()`, `clear()` and `frosted()` are the older model
([material.md](material.md)) and draw as they did.

| Constructor | Edge | For |
|---|---|---|
| `clear_glass(appearance)` | refracts | a control over a photo or a plain area |
| `stained_glass(appearance, tint)` | refracts | the same, coloured |
| `frosted_glass(appearance)` | flat | what carries text: bars, menus, dialogs, cards |
| `frosted_stained_glass(appearance, tint)` | flat | the same, coloured |
| `lens(appearance)` | refracts | a thumb or a selection moving over labels |

- **Two edges, nothing between.** A refracting edge bends the page in a thin band, with a dark outline and a light line:
  that is the pane's border. A flat pane has no edge at all; a shadow with a ring sets it off. Draw no stroke on either.
- **Over text** clear and stained glass need `.busy()`: it blurs by 3 px and shows more of itself. No wash alone makes a
  label readable over sharp text.
- **Morphing.** `refract` runs from 0 (flat) to 1 and scales everything the edge does. Flat rows keep the edge's numbers, so
  moving `refract` and `frost` alone turns one kind into the other.

## The edge

```
W      = clamp(shorter side / 4, 6, 14) px, at most half the shorter side
u      = clamp(1 - depth / W, 0, 1)
offset = steepness * W / 2 * u^2, inwards, along the normal of a box at least 1.5 W round
```

The offset's slope is at most `steepness`. Below 1 the page is only stretched: nothing folds, mirrors or repeats, and one
lookup a colour is enough. A stain absorbs: `page * tint^(density * path)`, then `body` of the tint itself; the path is longer at
the rim.

## Tiers

| Tier | What draws |
|---|---|
| Full | all of it |
| Blur | no bend; blur, colour, the dark outline and the light line |
| Solid | `fallback`: the wash's or the tint's colour, for a lens a faint mark its label shows through |

---
*Last updated: 2026-12-29 · Audited for Parallax 0.11.x*
*If you notice any outdated details or inconsistencies, please [raise an issue](https://github.com/xuckless/parallax/issues).*
