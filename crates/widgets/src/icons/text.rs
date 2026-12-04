//! The text group's icons, as polylines in the unit box (`part_draw::stroke_polyline` strokes them). Each icon that
//! morphs is one skeleton of the same strokes moved by a progress `p`, so it reshapes and never swaps.

/// A polyline in the unit box.
pub type Line = Vec<(f32, f32)>;

fn lerp(a: (f32, f32), b: (f32, f32), p: f32) -> (f32, f32) {
    (a.0 + (b.0 - a.0) * p, a.1 + (b.1 - a.1) * p)
}

/// The magnifier (`p` = 0) turning into a clear × (`p` = 1), on one skeleton of three strokes: the lens (a 16-gon
/// whose radius runs to 0 as its centre runs to the box centre), the handle (which becomes the × stroke down to the
/// right), and a second stroke grown from the centre (the × stroke up to the right). Lens drawn only while it has size.
pub fn magnifier_to_clear(p: f32) -> Vec<Line> {
    let p = p.clamp(0., 1.);
    let centre = lerp((0.42, 0.42), (0.5, 0.5), p);
    let r = 0.28 * (1. - p);
    let lens: Line = (0..=16)
        .map(|step| {
            let a = step as f32 / 16. * std::f32::consts::TAU;
            (centre.0 + r * a.cos(), centre.1 + r * a.sin())
        })
        .collect();
    let handle = vec![
        lerp((0.62, 0.62), (0.22, 0.22), p),
        lerp((0.88, 0.88), (0.78, 0.78), p),
    ];
    let cross = vec![
        lerp((0.5, 0.5), (0.22, 0.78), p),
        lerp((0.5, 0.5), (0.78, 0.22), p),
    ];
    let mut lines = Vec::new();
    if r > 0.02 {
        lines.push(lens);
    }
    lines.push(handle);
    if p > 0. {
        lines.push(cross);
    }
    lines
}

/// A chevron pointing down (`p` = 0) turning to point up (`p` = 1): each of its three points travels straight to the
/// mirrored point, so it turns and never swaps.
pub fn chevron(p: f32) -> Line {
    let down = [(0.25, 0.4), (0.5, 0.62), (0.75, 0.4)];
    let up = [(0.25, 0.6), (0.5, 0.38), (0.75, 0.6)];
    (0..3).map(|i| lerp(down[i], up[i], p.clamp(0., 1.))).collect()
}

/// A check mark, its stroke drawn in by `p` (0 nothing, 1 whole).
pub fn check(p: f32) -> Line {
    let p = p.clamp(0., 1.);
    let (a, b, c) = ((0.22, 0.52), (0.42, 0.72), (0.78, 0.30));
    let first = 0.35;
    if p <= first {
        vec![a, lerp(a, b, p / first)]
    } else {
        vec![a, b, lerp(b, c, (p - first) / (1. - first))]
    }
}
