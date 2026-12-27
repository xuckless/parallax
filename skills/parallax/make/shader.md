# Your own shader on an element

Up: [SKILL.md](../SKILL.md) · See also: [make a widget](widget.md), [glass](../../../guide/glass.md), [every input and limit](../../../docs/material-shaders.md)

Register once, keep the id, animate it through its params:

```rust
let id = cx.register_material_shader("// material prelude 1
fn material(i: MaterialInput) -> vec4<f32> {
    let glow = exp(-abs(i.local.x - i.params[1].x) / 18.0);               // a light at params[1].x
    return vec4<f32>(mix(i.params[0].rgb, vec3<f32>(1.0), glow), 1.0);
}")?;
el.backdrop(CustomMaterial::new(id, fallback_colour).param(0, [r, g, b, 1.]).param(1, [x, 0., 0., 0.]))
```

The input has `local`, `size`, `sdf`, `normal`, `time`, `scale`, `params` (8 vec4s); `backdrop(pos, blur)` reads what is
behind (then set `.reach(px)`). Where shaders can't run the fallback colour draws
([material-shaders.md](../../../docs/material-shaders.md)).

More than an element's fill: [your own wgpu on GPUI's device](../../../docs/gpu-textures.md) (feature `gpu-textures`,
not on Windows) or [glTF models](../../../docs/plugin-3d-models.md) (`parallax-3d`).
