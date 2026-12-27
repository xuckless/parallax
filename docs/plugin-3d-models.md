# 3D: models, camera and picking

**In short:** `parallax-3d` opens a glTF file, lights it, lets a finger or a mouse turn it, and tells what was clicked. The rest
of the plugin: [plugin-3d.md](plugin-3d.md).

```rust
let model = Model::from_bytes(include_bytes!("shoe.glb"))?;
let sky = SkyCube::gradient(rgb(0x3f6fb5), rgb(0xdfe7ee), rgb(0x59534c));
let viewport = Viewport3d::new(Scene::new(model.clone()).sky(Sky::Cube(sky)), window, cx);
viewport.update(cx, |viewport, cx| viewport.set_orbit_camera(OrbitCamera::framing(&model), cx));

// In a click handler on the div around it:
let name = viewport.read(cx).pick(event.position()).and_then(|hit| model.node_name(hit.node));
```

## What it reads

glTF 2.0, `.glb` or `.gltf`: triangle meshes, the tree of nodes, the base colour and its PNG or JPEG texture, opaque, cut-out
and blended alpha, two-sided surfaces, cameras. Metalness, roughness, normal maps and the file's lights are left out; skins,
morphs and animations stand still; points and lines are skipped.

**A file is not trusted:** a broken one is a `ModelError`, and `ModelLimits` caps what it may hold, before memory is taken.
**Nothing is fetched:** a buffer or image in another file is asked of you by name (`Model::with_files`). The name comes from
the file: look it up among what you have, don't open it as a path.

## Drawing

One `Light` from far away, its shadow map (2048 pixels a side; 0 is none) spread over the whole model and drawn once, a `Sky`
(a colour, six pictures or a gradient), four samples a pixel. Blended surfaces are drawn from back to front by their middle:
two that cross can look wrong. A frame is drawn when something changed, none while it stands still.

## The orbit camera

| Input | Does |
|---|---|
| drag, one finger | turns |
| right or middle drag, shift and drag, two fingers | moves sideways |
| wheel, trackpad scroll and pinch, two fingers apart | zooms |

The viewport then takes the wheel and the finger's drag, so a page around it does not scroll there; a tap or click stays yours.
`OrbitTuning` has the numbers. `pick` tests triangles, not pixels: a cut-out hole counts as solid, and glass is hit too.

---
*Last updated: 2026-12-26 · Audited for Parallax 0.10.x*
*If you notice any outdated details or inconsistencies, please [raise an issue](https://github.com/xuckless/parallax/issues).*
