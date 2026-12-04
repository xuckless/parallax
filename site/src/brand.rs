//! Geometry from the Parallax Brand canvas: the three-bar mark and the
//! constructed 688×100 wordmark, all built from one sheared bar.

use parallax::gpui::{Bounds, Hsla, PathBuilder, Pixels, Point, Window, canvas, point, px};

use crate::tokens::{VALUES, colour, colour_alpha};

/// A 2D point in design space.
pub type P2 = [f32; 2];

/// One bar of the 120×120 mark: 4 corners (BL, BR, TR, TL) and depth value index.
pub struct BarSpec {
    pub pts: [P2; 4],
    pub value: usize,
}

/// The three-bar mark in a 120×120 box, near bar first.
pub const BARS: [BarSpec; 3] = [
    BarSpec {
        pts: [[8.0, 112.0], [30.0, 112.0], [46.0, 32.0], [24.0, 32.0]],
        value: 0,
    },
    BarSpec {
        pts: [[40.0, 100.0], [62.0, 100.0], [78.0, 20.0], [56.0, 20.0]],
        value: 2,
    },
    BarSpec {
        pts: [[72.0, 88.0], [94.0, 88.0], [110.0, 8.0], [88.0, 8.0]],
        value: 3,
    },
];

/// Constructed PARALLAX wordmark in 688×100 coordinates: 8 letters, each a slice of 4-corner quads.
pub const WORD: [&[[P2; 4]]; 8] = [
    // P
    &[
        [[0.0, 100.0], [20.0, 100.0], [40.0, 0.0], [20.0, 0.0]],
        [[16.0, 20.0], [88.0, 20.0], [92.0, 0.0], [20.0, 0.0]],
        [[60.4, 58.0], [80.4, 58.0], [92.0, 0.0], [72.0, 0.0]],
        [[8.4, 58.0], [80.4, 58.0], [84.4, 38.0], [12.4, 38.0]],
    ],
    // A
    &[
        [[88.0, 100.0], [108.0, 100.0], [128.0, 0.0], [108.0, 0.0]],
        [[140.0, 100.0], [160.0, 100.0], [180.0, 0.0], [160.0, 0.0]],
        [[104.0, 20.0], [176.0, 20.0], [180.0, 0.0], [108.0, 0.0]],
        [[94.4, 68.0], [166.4, 68.0], [170.4, 48.0], [98.4, 48.0]],
    ],
    // R
    &[
        [[176.0, 100.0], [196.0, 100.0], [216.0, 0.0], [196.0, 0.0]],
        [[192.0, 20.0], [264.0, 20.0], [268.0, 0.0], [196.0, 0.0]],
        [[236.4, 58.0], [256.4, 58.0], [268.0, 0.0], [248.0, 0.0]],
        [[184.4, 58.0], [256.4, 58.0], [260.4, 38.0], [188.4, 38.0]],
        [[218.4, 58.0], [238.4, 58.0], [248.0, 100.0], [228.0, 100.0]],
    ],
    // A
    &[
        [[264.0, 100.0], [284.0, 100.0], [304.0, 0.0], [284.0, 0.0]],
        [[316.0, 100.0], [336.0, 100.0], [356.0, 0.0], [336.0, 0.0]],
        [[280.0, 20.0], [352.0, 20.0], [356.0, 0.0], [284.0, 0.0]],
        [[270.4, 68.0], [342.4, 68.0], [346.4, 48.0], [274.4, 48.0]],
    ],
    // L
    &[
        [[352.0, 100.0], [372.0, 100.0], [392.0, 0.0], [372.0, 0.0]],
        [[352.0, 100.0], [414.0, 100.0], [418.0, 80.0], [356.0, 80.0]],
    ],
    // L
    &[
        [[430.0, 100.0], [450.0, 100.0], [470.0, 0.0], [450.0, 0.0]],
        [[430.0, 100.0], [492.0, 100.0], [496.0, 80.0], [434.0, 80.0]],
    ],
    // A
    &[
        [[508.0, 100.0], [528.0, 100.0], [548.0, 0.0], [528.0, 0.0]],
        [[560.0, 100.0], [580.0, 100.0], [600.0, 0.0], [580.0, 0.0]],
        [[524.0, 20.0], [596.0, 20.0], [600.0, 0.0], [528.0, 0.0]],
        [[514.4, 68.0], [586.4, 68.0], [590.4, 48.0], [518.4, 48.0]],
    ],
    // X
    &[
        [[616.0, 0.0], [638.0, 0.0], [668.0, 100.0], [646.0, 100.0]],
        [[666.0, 0.0], [688.0, 0.0], [618.0, 100.0], [596.0, 100.0]],
    ],
];

/// Paint a filled polygon from screen-space points.
pub fn paint_poly(window: &mut Window, pts: &[Point<Pixels>], fill: Hsla) {
    let Some((&first, rest)) = pts.split_first() else {
        return;
    };
    let mut b = PathBuilder::fill();
    b.move_to(first);
    for &p in rest {
        b.line_to(p);
    }
    b.close();
    if let Ok(path) = b.build() {
        window.paint_path(path, fill);
    }
}

/// Paint a C1-smooth closed quadratic Bézier spline through the midpoints of `pts`
/// (eliminates polygonal faceting during logo-to-bar silhouette morphing).
pub fn paint_poly_smooth(window: &mut Window, pts: &[Point<Pixels>], fill: Hsla) {
    let n = pts.len();
    if n < 3 {
        paint_poly(window, pts, fill);
        return;
    }
    let mid = |a: Point<Pixels>, b: Point<Pixels>| point((a.x + b.x) * 0.5, (a.y + b.y) * 0.5);
    let mut b = PathBuilder::fill();
    let start = mid(pts[n - 1], pts[0]);
    b.move_to(start);
    for i in 0..n {
        let next = pts[(i + 1) % n];
        b.curve_to(mid(pts[i], next), pts[i]);
    }
    b.close();
    if let Ok(path) = b.build() {
        window.paint_path(path, fill);
    }
}

/// Paint a stroked closed polygon from screen-space points.
pub fn paint_poly_stroke(window: &mut Window, pts: &[Point<Pixels>], width: f32, stroke: Hsla) {
    let Some((&first, rest)) = pts.split_first() else {
        return;
    };
    let mut b = PathBuilder::stroke(px(width));
    b.move_to(first);
    for &p in rest {
        b.line_to(p);
    }
    b.close();
    if let Ok(path) = b.build() {
        window.paint_path(path, stroke);
    }
}

/// Paint the three-bar mark scaled into `bounds` with `alpha` and optional tube tint.
pub fn paint_mark(window: &mut Window, bounds: Bounds<Pixels>, alpha: f32, tint: Option<u32>) {
    if alpha <= 0.001 {
        return;
    }
    let sx = f32::from(bounds.size.width) / 120.0;
    let sy = f32::from(bounds.size.height) / 120.0;
    let ox = f32::from(bounds.origin.x);
    let oy = f32::from(bounds.origin.y);
    for bar in BARS.iter().rev() {
        let hex = tint.unwrap_or(VALUES[bar.value]);
        let pts = bar
            .pts
            .map(|[x, y]| point(px(ox + x * sx), px(oy + y * sy)));
        paint_poly(window, &pts, colour_alpha(hex, alpha));
    }
}

/// Paint the 688×100 constructed wordmark with per-letter `(alpha, hex_color)` and an `(ox, oy)` pixel offset.
pub fn paint_wordmark(
    window: &mut Window,
    bounds: Bounds<Pixels>,
    offset: (f32, f32),
    letters: [(f32, u32); 8],
) {
    let sx = f32::from(bounds.size.width) / 688.0;
    let sy = f32::from(bounds.size.height) / 100.0;
    let ox = f32::from(bounds.origin.x) + offset.0;
    let oy = f32::from(bounds.origin.y) + offset.1;
    for (li, quads) in WORD.iter().enumerate() {
        let (alpha, hex) = letters[li];
        if alpha <= 0.001 {
            continue;
        }
        let fill = colour_alpha(hex, alpha);
        for quad in *quads {
            let pts = quad.map(|[x, y]| point(px(ox + x * sx), px(oy + y * sy)));
            paint_poly(window, &pts, fill);
        }
    }
}

/// Paint a single sheared parallelogram bar (like the layer bullet or ghosting bar).
pub fn paint_sheared_bar(window: &mut Window, bounds: Bounds<Pixels>, fill: Hsla) {
    let x = f32::from(bounds.origin.x);
    let y = f32::from(bounds.origin.y);
    let w = f32::from(bounds.size.width);
    let h = f32::from(bounds.size.height);
    let pts = [
        point(px(x), px(y + h)),
        point(px(x + w * 0.579), px(y + h)),
        point(px(x + w), px(y)),
        point(px(x + w * 0.421), px(y)),
    ];
    paint_poly(window, &pts, fill);
}

/// Convenience GPUI element for the 30×30 navbar mark.
pub fn mark_element(
    size_px: f32,
    alpha: f32,
    tint: Option<u32>,
) -> impl parallax::gpui::IntoElement {
    use parallax::gpui::Styled;
    canvas(
        |_, _, _| (),
        move |bounds, _, window, _| {
            paint_mark(window, bounds, alpha, tint);
        },
    )
    .w(px(size_px))
    .h(px(size_px))
    .flex_shrink_0()
}

/// Convenience GPUI element for a solid single-colour wordmark of height `height_px`.
pub fn wordmark_element(height_px: f32, hex: u32, alpha: f32) -> impl parallax::gpui::IntoElement {
    use parallax::gpui::Styled;
    let width_px = height_px * 6.88;
    canvas(
        |_, _, _| (),
        move |bounds, _, window, _| {
            paint_wordmark(window, bounds, (0.0, 0.0), [(alpha, hex); 8]);
        },
    )
    .w(px(width_px))
    .h(px(height_px))
    .flex_shrink_0()
}

/// Convenience GPUI element for a sheared bullet bar.
pub fn sheared_bar_element(w: f32, h: f32, hex: u32) -> impl parallax::gpui::IntoElement {
    use parallax::gpui::Styled;
    canvas(
        |_, _, _| (),
        move |bounds, _, window, _| {
            paint_sheared_bar(window, bounds, colour(hex));
        },
    )
    .w(px(w))
    .h(px(h))
    .flex_shrink_0()
}
