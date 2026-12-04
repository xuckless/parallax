//! The container widgets' icons as point lists in logical px, with the morph parameter as an argument: a chevron
//! that rotates along its arc, and a spinner arc that straightens into a tick (arrow ↔ tick, spinner → tick: the
//! owner's morph-on-one-skeleton rule, every icon is the same polyline of points that move).

use gpui::{Pixels, Point, point, px};

/// The chevron's three points about (`cx`, `cy`), half-width `r`, rotated by `turn` (0 points down, 0.5 up, in
/// turns): each end travels along an arc about the centre.
pub fn chevron(cx: f32, cy: f32, r: f32, turn: f32) -> [Point<Pixels>; 3] {
    let (s, c) = (turn * std::f32::consts::TAU).sin_cos();
    [(-r, -r / 2.), (0., r / 2.), (r, -r / 2.)]
        .map(|(x, y)| point(px(cx + x * c - y * s), px(cy + x * s + y * c)))
}

/// One skeleton of `N` points that is a spinner's arc at `t = 0` and a tick at `t = 1`: point `i` of the arc (a 270°
/// sweep from `start` turns) moves to point `i` of the tick, so the spinner arc morphs into a tick. `r` is the
/// spinner's radius.
pub fn spinner_tick<const N: usize>(
    cx: f32,
    cy: f32,
    r: f32,
    start: f32,
    t: f32,
) -> [Point<Pixels>; N] {
    // The tick: down-right from the left, then up-right: (-0.5, 0.05), (-0.15, 0.4), (0.5, -0.35) of the radius,
    // sampled along its two strokes.
    let tick = |k: f32| {
        let (a, b, c) = ((-0.5, 0.05), (-0.15, 0.4), (0.5, -0.35));
        let (l1, l2) = (0.495f32, 0.95f32);
        let d = k * (l1 + l2);
        if d <= l1 {
            let u = d / l1;
            (a.0 + (b.0 - a.0) * u, a.1 + (b.1 - a.1) * u)
        } else {
            let u = (d - l1) / l2;
            (b.0 + (c.0 - b.0) * u, b.1 + (c.1 - b.1) * u)
        }
    };
    std::array::from_fn(|i| {
        let k = i as f32 / (N - 1) as f32;
        let angle = (start + 0.75 * k) * std::f32::consts::TAU;
        let (ax, ay) = (angle.cos(), angle.sin());
        let (tx, ty) = tick(k);
        let (x, y) = (ax + (tx - ax) * t, ay + (ty - ay) * t);
        point(px(cx + x * r), px(cy + y * r))
    })
}
