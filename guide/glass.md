# Glass and materials

> **AI agents: read SKILL.md first** — https://xuckless.github.io/parallax/skill.md (repo: skills/parallax/SKILL.md).

A backdrop material draws glass or frost from what is behind an element, like CSS `backdrop-filter`.

```rust demo=glass
fn demo_glass(_window: &mut Window, _cx: &mut App) -> impl IntoElement {
    use parallax::{gpui::BackdropMaterial, prelude::*};
    div().relative().p_6()
        .child(div().absolute().inset_0().flex().children(
            [0xef4444, 0x22c55e, 0x3366cc, 0xeab308].map(|color| div().flex_1().h_full().bg(rgb(color))),
        ))
        .child(div().rounded(px(16.)).p_4().backdrop(BackdropMaterial::glass()).child("Glass"))
}
```

`BackdropMaterial::glass()` is the house finish, `clear()` has no frost or milk, `frosted(radius)` blurs only. Change a
field with the setter of the same name. The element's corner radii and `corner_shape` apply.

## It degrades, never breaks

`Window::material_tier()` is the lowest of: the GPU (Vulkan, Metal, D3D12, WebGPU draw `Full`; GL and WebGL2 `Blur`;
a native software adapter such as llvmpipe, or none, `Solid`), reduce transparency (`Solid`), and the app's cap
(`App::set_material_tier_cap`). A solid fallback colour draws when glass cannot.

## In themes and widgets

`theme.material` gives each surface a `Material::Solid` or `Material::Backdrop`; [looks](looks.md) fill it.
`GlassGroup` melts its children's glass into one shape:

```rust
GlassGroup::new().merge(px(9.)).child(first).child(second)
```

Glass behaviours a look can switch on: a glow where you press, morphing popovers, sheet detents, edge fades.

## Shape, shadow and light

`BackdropMaterial::glass()` is clean: a flat sheet with a bright edge (a 0 bezel). Three more fields make it a
pane you can place:

- `shadow`: the soft shadow glass casts around its edge, dropped a little below it (0 is none, about 0.22 a pane's).
- `light_x`, `light_y`: where the light comes from, per material; every edge facing it brightens.
- `shape`: glass cut from a drawn shape instead of a rounded rectangle.

```rust
let shape = Arc::new(BackdropShape::from_coverage(w, h, &alpha));   // once; alpha is a w x h coverage mask
window.paint_backdrop_shape(bounds, BackdropMaterial { shadow: 0.22, ..BackdropMaterial::glass() }, shape);
```

The Linux, Windows and web renderers draw all three; Metal reads them in a later release.

## Your own shader

```rust
let id = cx.register_material_shader(WGSL)?;                  // once, at startup
let material = CustomMaterial::new(id, fallback).param(0, top).param(1, bottom).reach(8.);
Button::new("b").part(ButtonPart::Surface, |style| style.backdrop(material))
```

The WGSL defines `fn material(i: MaterialInput) -> vec4<f32>` and may call `backdrop(pos, blur)`.

Reference: [material](../docs/material.md), [shaders](../docs/material-shaders.md),
[widgets glass](../docs/widgets-glass.md).

Next: [HDR](hdr.md). Up: [Looks](looks.md).

---
*Last updated: 2026-12-11 · Audited for Parallax 0.8.x*
*If you notice any outdated details or inconsistencies, please [raise an issue](https://github.com/xuckless/parallax/issues).*
