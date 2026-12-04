//! The text group's own icons (the chevron and check come from parallax-icons), as polylines in the unit box (`part_draw::stroke_polyline` strokes them). Each icon that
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
