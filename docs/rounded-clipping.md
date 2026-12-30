# Rounded clipping

An element with rounded corners and hidden overflow clips its children to its rounded shape, as CSS does. Fork patch
[0244](../patches/0244-rounded-content-masks.patch), ported from [Quill](../third_party/quill/PORTED.md).

```rust
div().rounded(px(16.)).overflow_hidden().child(img("photo.jpg").size_full())
```

- **When**: both axes hide or scroll. With one axis visible the clip is a rectangle, as before.
- **Shape**: the inside of the border: each radius less the wider of its two borders. `corner_shape` applies
  ([corner-shapes.md](corner-shapes.md)).
- **What is cut**: every primitive: fills, borders, shadows, text, underlines, images, paths, live images, backdrop and
  custom materials, and the hole a native view shows through. The edge is antialiased.
- **Pointer**: a press outside the shape does not hit a child.

An element that must reach past its parent's corners goes outside the clip, or the parent drops `overflow_hidden`.

## By hand

```rust
let mask = ContentMask::rounded(bounds, Corners::all(px(16.)), CornerShape::Circular);
window.with_content_mask(Some(mask), |window| { /* paint */ });
```

`ContentMask::rect(bounds)` is the plain rectangle; it replaces the literal `ContentMask { bounds }`.

## How it works

- A mask is a rectangle and at most one rounded shape (`RoundedMask`). The rectangle is clipped in the vertex stage, the
  shape in the fragment stage.
- **Nested masks**: the rectangles intersect. A shape inside the other replaces it; shapes that share corners merge; of two
  that cross, the one with the wider corner stays.
- **Culling**: a primitive that reaches none of the corners drops the shape as it is painted (`cull_rounded_mask`).
- A continuous corner is a negative radius, so the shape adds no word of its own.
- WebGL allows a uniform block four levels of nested structs, so live images carry the mask's two parts side by side.

## Limits

- Where two shapes cross and neither holds the other, the narrower corner is not cut.
- A rounded clip inside a rotated, skewed or unevenly scaled subtree clips to its bounding box, the element's own
  `rotate` included ([paint-transform-affine.md](paint-transform-affine.md#clipping-and-hit-testing)). A clip around it is exact.
- A native view above the window's content is clipped by its own corners only ([native-view.md](native-view.md)).

## Cost

Every primitive is 32 bytes larger, with or without rounded corners (a quad 224 bytes, was 192). GPUI's
`Primitives` benchmark, 4096 primitives and no rounded mask, on an RTX 5060 (Vulkan), 12 interleaved rounds each on a busy
machine, the fastest round of each:

| Case | Paint, before / with 0244 | Scene, before / with 0244 | GPU, before / with 0244 |
|---|---|---|---|
| random | 3.99 / 4.07 ms | 3.66 / 3.64 ms | 0.103 / 0.104 ms |
| grid | 1.06 / 1.06 ms | 0.72 / 0.73 ms | 0.017 / 0.017 ms |
| editor | 0.84 / 0.85 ms | 0.37 / 0.37 ms | 0.031 / 0.031 ms |

At most 2 %, less than the rounds differ among themselves. The cost of fragments that a rounded corner cuts is not measured.

---
*Last updated: 2026-12-26 · Audited for Parallax 0.12.x*
*If you notice any outdated details or inconsistencies, please [raise an issue](https://github.com/xuckless/parallax/issues).*
