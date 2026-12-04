// Written for Parallax, to the owner's baseline. The tick's proportions are the golden ratio (legs at 45 degrees, the
// short leg 1/φ² of the width), so the spinner can morph into it and the banner's success icon is the same mark.

//! The feedback group's icons as data: marks in a unit box, painted by [`paint`] with one stroke weight.

use gpui::{Hsla, Point, Window, point};

use crate::feedback::{dot, polyline};

/// One drawn mark, in a unit box (0..1 each way, y down).
#[derive(Clone, Copy, Debug)]
pub enum Mark {
    /// An open polyline.
    Line(&'static [(f32, f32)]),
    /// A closed polyline.
    Closed(&'static [(f32, f32)]),
    /// A circle outline: centre x, centre y, radius.
    Circle(f32, f32, f32),
    /// A filled dot: centre x, centre y, radius in stroke widths.
    Dot(f32, f32),
}

/// The tick, in the unit box, its bounding box (width 0.5, height 1/φ of that) centred: the spinner's morph target.
pub const TICK: [(f32, f32); 3] = [(0.25, 0.4635), (0.441, 0.6545), (0.75, 0.3455)];

/// The icons, as marks. To add one, add a row; the painter reads nothing else.
pub const INFO: &[Mark] = &[
    Mark::Circle(0.5, 0.5, 0.46),
    Mark::Line(&[(0.5, 0.46), (0.5, 0.72)]),
    Mark::Dot(0.5, 0.3),
];
/// Success: a circle and the tick.
pub const SUCCESS: &[Mark] = &[Mark::Circle(0.5, 0.5, 0.46), Mark::Line(&TICK)];
/// Warning: a triangle and an exclamation mark.
pub const WARNING: &[Mark] = &[
    Mark::Closed(&[(0.5, 0.08), (0.96, 0.9), (0.04, 0.9)]),
    Mark::Line(&[(0.5, 0.42), (0.5, 0.64)]),
    Mark::Dot(0.5, 0.77),
];
/// Danger: a circle and a cross.
pub const DANGER: &[Mark] = &[
    Mark::Circle(0.5, 0.5, 0.46),
    Mark::Line(&[(0.34, 0.34), (0.66, 0.66)]),
    Mark::Line(&[(0.66, 0.34), (0.34, 0.66)]),
];
/// Close: a cross.
pub const CLOSE: &[Mark] = &[
    Mark::Line(&[(0.1, 0.1), (0.9, 0.9)]),
    Mark::Line(&[(0.9, 0.1), (0.1, 0.9)]),
];
/// Plus: the badge's "99+".
pub const PLUS: &[Mark] = &[
    Mark::Line(&[(0.5, 0.1), (0.5, 0.9)]),
    Mark::Line(&[(0.1, 0.5), (0.9, 0.5)]),
];

/// Points of a circle outline, 48 steps, closed.
fn circle(cx: f32, cy: f32, r: f32) -> Vec<(f32, f32)> {
    (0..=48)
        .map(|i| {
            let a = i as f32 / 48. * std::f32::consts::TAU;
            (cx + r * a.cos(), cy + r * a.sin())
        })
        .collect()
}

/// Paints `marks` in the square at `origin` (device px), `side` device px wide, `weight` device px thick.
pub fn paint(
    window: &mut Window,
    marks: &[Mark],
    origin: Point<f32>,
    side: f32,
    weight: f32,
    s: f32,
    color: Hsla,
) {
    let at = |&(x, y): &(f32, f32)| point(origin.x + x * side, origin.y + y * side);
    for mark in marks {
        match mark {
            Mark::Line(pts) => polyline(
                window,
                &pts.iter().map(at).collect::<Vec<_>>(),
                s,
                weight,
                color,
            ),
            Mark::Closed(pts) => {
                let mut v: Vec<_> = pts.iter().map(at).collect();
                v.push(at(&pts[0]));
                v.push(at(&pts[1]));
                polyline(window, &v, s, weight, color);
            }
            Mark::Circle(cx, cy, r) => polyline(
                window,
                &circle(*cx, *cy, *r).iter().map(at).collect::<Vec<_>>(),
                s,
                weight,
                color,
            ),
            Mark::Dot(x, y) => dot(window, at(&(*x, *y)), weight * 0.75, s, color),
        }
    }
}
