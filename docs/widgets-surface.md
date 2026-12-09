# Surface depth

Inside a card, sheet, popover or sidebar the ground steps up a tier, and the controls, lines and muted text inside
resolve their colours against the tier they sit on, so a field in a card is never grey on the same grey. Code:
[surface.rs](../crates/widgets/src/surface.rs). ROADMAP Tier 2, item 9.

## The tier is a value you pass down

[`SurfaceTier`](../crates/widgets/src/surface.rs) is `Ground`, `Raised1` … `Raised4`. A container takes the tier it sits
on and paints the next one (`tier.up()`); a control takes the tier it sits on:

```rust
let inner = SurfaceTier::Ground.up(); // Raised1
Card::new("trip")
    .child(Text::muted("Three days by the sea").tier(inner))
    .child(Switch::new("wifi", self.wifi).label("Wi-Fi").tier(inner))
    .child(Card::new("nested").tier(inner).child(Slider::new("v", 40.).tier(inner.up())))
```

Why an argument: GPUI has no typed context a parent can hand to descendants during render. Its only inherited
stacks live on `Window` (text style, rem size, content mask), and Parallax's own lookups (`cx.theme()`) read
globals. A scope would need new state on `Window` or a global stack, which the owner ruled out (2026-12-08). An
argument is visible at the call site, costs nothing, and a control with no tier is exactly today's look (`Ground`).

| Takes `.tier(t)` | Meaning of `t` |
|---|---|
| `Card`, `ElasticCard`, `Dialog` (dialog and sheet), `Popover` | what it sits on; it paints `t.up()` and resolves its own text and lines there |
| `NavigationDrawer` | what its column sits on (`Raised1` in a sheet or sidebar surface); it paints no surface |
| generic `Button` / `Switch` / `Slider`, `ElasticField`, `ElasticSelect`, `Text` | what the control sits on |

A glass panel the app draws itself takes `theme.material_on(material, t)` and hands `t.up()` to its controls.
Layout containers (VStack, Section, Split) do not step a tier.

## Colours per tier

`theme.colors_on(tier)` returns the colour roles for something on `tier`. `Ground` is `theme.colors` unchanged. Above
it, every role measured from the ground (background, surface, secondary and its hover and active, muted, accent,
border, input) moves by the tier's tone step (CIELAB L\*, hue and saturation kept), so a control keeps the same step
from whatever it sits on. Muted text then moves further, if needed, to keep `theme.surfaces.muted_contrast` (4.5:1,
WCAG 1.4.3) against the new ground, with Material's contrast tone solver (`Contrast.lighter` / `darker`). Accents and
text on fills do not move.

`theme.material_on(material, tier)` is the material a container on `tier` paints: a solid's colour, or a backdrop's
tint and fallback, replaced by the ground of `tier.up()` (the tint's strength and the glass optics stay).

## The tone table

`theme.surfaces.tones` is the tone added per tier, Ground first. The neutral preset uses
`SurfaceTokens::material3(appearance)`: Material 3's `surface` and `surfaceContainerLow`, `Container`, `High` and
`Highest` tones at standard contrast (material-color-utilities `color_spec_2021.ts`), less the surface's:

| Appearance | M3 tones | Steps |
|---|---|---|
| Light | 98, 96, 94, 92, 90 | 0, −2, −4, −6, −8 (containers darken) |
| Dark | 6, 10, 12, 17, 22 | 0, +4, +6, +11, +16 (containers lighten) |

Apple's base and elevated backgrounds (`systemBackground` black, `secondarySystemBackground` #1C1C1E in dark, from
[roles.rs](../crates/platform/src/system_colors/roles.rs)) step the same way. A look sets its own steps by changing
`theme.surfaces.tones`; all zeros gives one flat ground. Precedence: a widget's `.part(…)` style, then the theme's
tones, then Material's.

## Demo

`cargo run -p widgets -- --page surface` (add `--appearance dark`): the same controls on the ground, in a card, in a
card in a card and on glass, with a non-modal bottom sheet over the page
([surface.rs](../examples/widgets/src/surface.rs)).

Ported: [third_party/material-color-utilities/PORTED.md](../third_party/material-color-utilities/PORTED.md).

---
*Last updated: 2026-12-08 · Audited for Parallax 0.6.x*
*If you notice any outdated details or inconsistencies, please [raise an issue](https://github.com/xuckless/parallax/issues).*
