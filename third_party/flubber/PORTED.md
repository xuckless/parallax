# Code ported from flubber

[flubber](https://github.com/veltman/flubber) is MIT (`LICENSE` here). Every file that ports it gets one row, with what it
left out ([porting rules](../../docs/rules/porting.md) 3, 4, 10 and 11). Pinned: `master` @
`0cadadf3eb15cd5b2ec7c45c70601ff88b76a6c3`.

| Source | Version | Parallax path | Kind (port / oracle) | Dropped parts |
|---|---|---|---|---|
| `src/rotate.js`, `src/order.js` | `0cadadf3` | `crates/icons/src/between.rs` (`nearest_span`, `assign`) | port of the method (JavaScript → Rust) | The search over every order of up to 8 pieces (the Hungarian method, any number); centroids as the distance (points along the stroke); polygons, triangulation and `separate` (a stroke is cut along its length instead). Added: both directions, a part of a stroke, open strokes |
