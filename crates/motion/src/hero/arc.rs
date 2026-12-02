// Ported from flutter/flutter packages/flutter/lib/src/material/arc.dart @ 3.50.1
// (ae9b586f34a8443573f82ef57c3bf914a908cbf7), with its tests from packages/flutter/test/material/arc_test.dart.
// Copyright 2014 The Flutter Authors. BSD-3-Clause, see third_party/flutter/LICENSE.
//
// Changed: the arcs are computed when the tween is made (Flutter computes them lazily behind a `_dirty` flag, since
// its `begin` and `end` are mutable; here they are not). Dropped: `toString` and the `center`/`radius`/`beginAngle`/
// `endAngle` getters (debug output only), the null `begin`/`end` cases (a hero always has both rects).

//! Material's arc paths for hero flights: `MaterialRectArcTween` moves a rect's corners along circular arcs, as
//! `MaterialApp`'s `HeroController` does.

use gpui::{Bounds, Pixels, Point, point, px};

use crate::{Animatable, Lerp};

// How close the begin and end points must be to an axis to be considered
// vertical or horizontal.
const K_ON_AXIS_DELTA: f32 = 2.0;

/// The circle a [`MaterialPointArcTween`] runs along, when its points are not on one axis.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Arc {
    center: (f32, f32),
    radius: f32,
    begin_angle: f32,
    end_angle: f32,
}

/// A tween whose value is a point on a circular arc from `begin` to `end` (Flutter's `MaterialPointArcTween`).
///
/// The arc's center, radius and angles are chosen so the path is the quarter-circle-like curve Material motion uses:
/// it leaves `begin` horizontally or vertically, whichever axis the points differ most on, and meets `end`
/// at a right angle. Points on one axis (within 2 px) move in a straight line.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct MaterialPointArcTween {
    /// The value at `t = 0.0`.
    pub begin: Point<Pixels>,
    /// The value at `t = 1.0`.
    pub end: Point<Pixels>,
    arc: Option<Arc>,
}

fn xy(p: Point<Pixels>) -> (f32, f32) {
    (f32::from(p.x), f32::from(p.y))
}

fn distance(dx: f32, dy: f32) -> f32 {
    (dx * dx + dy * dy).sqrt()
}

/// Dart's `double.sign`: -1, 0 or 1.
fn sign(v: f32) -> f32 {
    match v {
        v if v > 0.0 => 1.0,
        v if v < 0.0 => -1.0,
        _ => 0.0,
    }
}

impl MaterialPointArcTween {
    /// An arc from `begin` to `end`.
    pub fn new(begin: Point<Pixels>, end: Point<Pixels>) -> Self {
        Self {
            begin,
            end,
            arc: Self::initialize(xy(begin), xy(end)),
        }
    }

    fn initialize(begin: (f32, f32), end: (f32, f32)) -> Option<Arc> {
        // An explanation with a diagram can be found at https://docs.google.com/document/d/1kF7vhX_RpQCIjQYT6lZdLFs4Dl6hHxoXNkTQfzyHNlw/
        let delta = (end.0 - begin.0, end.1 - begin.1);
        let delta_x = delta.0.abs();
        let delta_y = delta.1.abs();
        let distance_from_a_to_b = distance(delta.0, delta.1);
        let c = (end.0, begin.1);

        let sweep_angle = |radius: f32| 2.0 * (distance_from_a_to_b / (2.0 * radius)).asin();

        if !(delta_x > K_ON_AXIS_DELTA && delta_y > K_ON_AXIS_DELTA) {
            return None;
        }
        let pi = std::f32::consts::PI;
        if delta_x < delta_y {
            let radius = distance_from_a_to_b * distance_from_a_to_b
                / distance(c.0 - begin.0, c.1 - begin.1)
                / 2.0;
            let center = (end.0 + radius * sign(begin.0 - end.0), end.1);
            let (begin_angle, end_angle) = if begin.0 < end.0 {
                (sweep_angle(radius) * sign(begin.1 - end.1), 0.0)
            } else {
                (pi + sweep_angle(radius) * sign(end.1 - begin.1), pi)
            };
            Some(Arc {
                center,
                radius,
                begin_angle,
                end_angle,
            })
        } else {
            let radius = distance_from_a_to_b * distance_from_a_to_b
                / distance(c.0 - end.0, c.1 - end.1)
                / 2.0;
            let center = (begin.0, begin.1 + sign(end.1 - begin.1) * radius);
            let begin_angle = if begin.1 < end.1 { -pi / 2.0 } else { pi / 2.0 };
            let end_angle = if begin.1 < end.1 {
                begin_angle + sweep_angle(radius) * sign(end.0 - begin.0)
            } else {
                begin_angle + sweep_angle(radius) * sign(begin.0 - end.0)
            };
            Some(Arc {
                center,
                radius,
                begin_angle,
                end_angle,
            })
        }
    }

    /// The point `t` of the way along the arc (Flutter's `lerp`).
    pub fn lerp(&self, t: f32) -> Point<Pixels> {
        if t == 0.0 {
            return self.begin;
        }
        if t == 1.0 {
            return self.end;
        }
        let Some(arc) = self.arc else {
            return Point::lerp(self.begin, self.end, t);
        };
        let angle = f32::lerp(arc.begin_angle, arc.end_angle, t);
        let x = angle.cos() * arc.radius;
        let y = angle.sin() * arc.radius;
        point(px(arc.center.0 + x), px(arc.center.1 + y))
    }
}

impl Animatable<Point<Pixels>> for MaterialPointArcTween {
    fn evaluate(&self, t: f32) -> Point<Pixels> {
        self.lerp(t)
    }
}

/// The corners of a rect, as `_CornerId`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum CornerId {
    TopLeft,
    TopRight,
    BottomLeft,
    BottomRight,
}

/// Two opposite corners, as `_Diagonal`.
#[derive(Clone, Copy, Debug)]
struct Diagonal {
    begin_id: CornerId,
    end_id: CornerId,
}

/// The four diagonals a rect's flight may follow, as data (`_allDiagonals`).
const ALL_DIAGONALS: [Diagonal; 4] = [
    Diagonal {
        begin_id: CornerId::TopLeft,
        end_id: CornerId::BottomRight,
    },
    Diagonal {
        begin_id: CornerId::BottomRight,
        end_id: CornerId::TopLeft,
    },
    Diagonal {
        begin_id: CornerId::TopRight,
        end_id: CornerId::BottomLeft,
    },
    Diagonal {
        begin_id: CornerId::BottomLeft,
        end_id: CornerId::TopRight,
    },
];

fn corner_for(rect: Bounds<Pixels>, id: CornerId) -> Point<Pixels> {
    match id {
        CornerId::TopLeft => rect.origin,
        CornerId::TopRight => rect.top_right(),
        CornerId::BottomLeft => rect.bottom_left(),
        CornerId::BottomRight => rect.bottom_right(),
    }
}

/// `Rect.fromPoints`: the smallest rect holding both points.
fn rect_from_points(a: Point<Pixels>, b: Point<Pixels>) -> Bounds<Pixels> {
    Bounds::from_corners(
        point(a.x.min(b.x), a.y.min(b.y)),
        point(a.x.max(b.x), a.y.max(b.y)),
    )
}

/// A rect tween whose corners move along [`MaterialPointArcTween`] arcs (Flutter's `MaterialRectArcTween`): the
/// diagonal most aligned with the line between the rects' centers carries the arcs, so the rect sweeps along a
/// curve instead of a straight line. `MaterialApp`'s hero flights use it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct MaterialRectArcTween {
    /// The value at `t = 0.0`.
    pub begin: Bounds<Pixels>,
    /// The value at `t = 1.0`.
    pub end: Bounds<Pixels>,
    begin_arc: MaterialPointArcTween,
    end_arc: MaterialPointArcTween,
}

impl MaterialRectArcTween {
    /// The arc tween from `begin` to `end`.
    pub fn new(begin: Bounds<Pixels>, end: Bounds<Pixels>) -> Self {
        let (cx, cy) = (
            f32::from(end.center().x - begin.center().x),
            f32::from(end.center().y - begin.center().y),
        );
        let diagonal_support = |diagonal: &Diagonal| {
            let (dx, dy) =
                xy(corner_for(begin, diagonal.end_id) - corner_for(begin, diagonal.begin_id));
            let length = distance(dx, dy);
            cx * dx / length + cy * dy / length
        };
        // `_maxBy`: the first diagonal with the largest support.
        let mut diagonal = ALL_DIAGONALS[0];
        let mut max_key = diagonal_support(&diagonal);
        for candidate in &ALL_DIAGONALS[1..] {
            let key = diagonal_support(candidate);
            if key > max_key {
                diagonal = *candidate;
                max_key = key;
            }
        }
        Self {
            begin,
            end,
            begin_arc: MaterialPointArcTween::new(
                corner_for(begin, diagonal.begin_id),
                corner_for(end, diagonal.begin_id),
            ),
            end_arc: MaterialPointArcTween::new(
                corner_for(begin, diagonal.end_id),
                corner_for(end, diagonal.end_id),
            ),
        }
    }

    /// The rect `t` of the way along the arcs (Flutter's `lerp`).
    pub fn lerp(&self, t: f32) -> Bounds<Pixels> {
        if t == 0.0 {
            return self.begin;
        }
        if t == 1.0 {
            return self.end;
        }
        rect_from_points(self.begin_arc.lerp(t), self.end_arc.lerp(t))
    }
}

impl Animatable<Bounds<Pixels>> for MaterialRectArcTween {
    fn evaluate(&self, t: f32) -> Bounds<Pixels> {
        self.lerp(t)
    }
}

/// A rect tween whose center moves along a [`MaterialPointArcTween`] arc while its size changes linearly (Flutter's
/// `MaterialRectCenterArcTween`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct MaterialRectCenterArcTween {
    /// The value at `t = 0.0`.
    pub begin: Bounds<Pixels>,
    /// The value at `t = 1.0`.
    pub end: Bounds<Pixels>,
    center_arc: MaterialPointArcTween,
}

impl MaterialRectCenterArcTween {
    /// The center-arc tween from `begin` to `end`.
    pub fn new(begin: Bounds<Pixels>, end: Bounds<Pixels>) -> Self {
        Self {
            begin,
            end,
            center_arc: MaterialPointArcTween::new(begin.center(), end.center()),
        }
    }

    /// The rect `t` of the way along the arc (Flutter's `lerp`).
    pub fn lerp(&self, t: f32) -> Bounds<Pixels> {
        if t == 0.0 {
            return self.begin;
        }
        if t == 1.0 {
            return self.end;
        }
        let center = self.center_arc.lerp(t);
        let width = Pixels::lerp(self.begin.size.width, self.end.size.width, t);
        let height = Pixels::lerp(self.begin.size.height, self.end.size.height, t);
        Bounds::new(
            point(center.x - width / 2.0, center.y - height / 2.0),
            gpui::size(width, height),
        )
    }
}

impl Animatable<Bounds<Pixels>> for MaterialRectCenterArcTween {
    fn evaluate(&self, t: f32) -> Bounds<Pixels> {
        self.lerp(t)
    }
}

#[cfg(test)]
mod tests {
    use gpui::{Bounds, Point, point, px, size};

    use super::*;

    fn p(x: f32, y: f32) -> Point<Pixels> {
        point(px(x), px(y))
    }

    fn ltwh(l: f32, t: f32, w: f32, h: f32) -> Bounds<Pixels> {
        Bounds::new(p(l, t), size(px(w), px(h)))
    }

    fn ltrb(l: f32, t: f32, r: f32, b: f32) -> Bounds<Pixels> {
        Bounds::from_corners(p(l, t), p(r, b))
    }

    /// (test name, begin, end, [(t, expected)]).
    type Row<'a, T> = (&'a str, T, T, &'a [(f32, T)]);

    fn near(a: Point<Pixels>, b: Point<Pixels>, distance: f32) -> bool {
        let (dx, dy) = xy(a - b);
        super::distance(dx, dy) <= distance
    }

    fn same_rect(a: Bounds<Pixels>, b: Bounds<Pixels>) -> bool {
        [
            (a.left(), b.left()),
            (a.top(), b.top()),
            (a.right(), b.right()),
            (a.bottom(), b.bottom()),
        ]
        .iter()
        .all(|(a, b)| f32::from(*a - *b).abs() < 2.0)
    }

    /// arc_test.dart: (test name, begin, end, [(t, expected point)]) within 2 px.
    #[test]
    fn material_point_arc_tween() {
        let (begin, end) = (p(180., 110.), p(37., 250.));
        let rows: [Row<Point<Pixels>>; 4] = [
            (
                "on-axis MaterialPointArcTween (vertical)",
                p(0., 0.),
                p(0., 10.),
                &[(0.5, p(0., 5.))],
            ),
            (
                "on-axis MaterialPointArcTween (horizontal)",
                p(0., 0.),
                p(10., 0.),
                &[(0.5, p(5., 0.))],
            ),
            (
                "MaterialPointArcTween",
                begin,
                end,
                &[
                    (0., begin),
                    (0.25, p(126., 120.)),
                    (0.75, p(48., 196.)),
                    (1., end),
                ],
            ),
            (
                "MaterialPointArcTween (reversed)",
                end,
                begin,
                &[
                    (0., end),
                    (0.25, p(91., 239.)),
                    (0.75, p(168.3, 163.8)),
                    (1., begin),
                ],
            ),
        ];
        for (name, begin, end, samples) in rows {
            let tween = MaterialPointArcTween::new(begin, end);
            for (t, expected) in samples {
                let value = tween.lerp(*t);
                assert!(
                    near(value, *expected, 2.0),
                    "{name} at {t}: {value:?} != {expected:?}"
                );
            }
        }
    }

    /// arc_test.dart's rect rows; `same_rect` is the test's 2 px rule.
    #[test]
    fn material_rect_arc_tween() {
        let (begin, end) = (ltrb(180., 100., 330., 200.), ltrb(32., 275., 132., 425.));
        let rows: [Row<Bounds<Pixels>>; 4] = [
            (
                "on-axis MaterialRectArcTween (vertical)",
                ltwh(0., 0., 10., 10.),
                ltwh(0., 10., 10., 10.),
                &[(0.5, ltwh(0., 5., 10., 10.))],
            ),
            (
                "on-axis MaterialRectArcTween (horizontal)",
                ltwh(0., 0., 10., 10.),
                ltwh(10., 0., 10., 10.),
                &[(0.5, ltwh(5., 0., 10., 10.))],
            ),
            (
                "MaterialRectArcTween",
                begin,
                end,
                &[
                    (0., begin),
                    (0.25, ltrb(120., 113., 259., 237.)),
                    (0.75, ltrb(42.3, 206.5, 153.5, 354.7)),
                    (1., end),
                ],
            ),
            (
                "MaterialRectArcTween (reversed)",
                end,
                begin,
                &[
                    (0., end),
                    (0.25, ltrb(92., 262., 203., 388.)),
                    (0.75, ltrb(169.7, 168.5, 308.5, 270.3)),
                    (1., begin),
                ],
            ),
        ];
        for (name, begin, end, samples) in rows {
            let tween = MaterialRectArcTween::new(begin, end);
            for (t, expected) in samples {
                let value = tween.lerp(*t);
                assert!(
                    same_rect(value, *expected),
                    "{name} at {t}: {value:?} != {expected:?}"
                );
            }
        }
    }

    /// The control tests ("MaterialPointArcTween control test", "MaterialRectArcTween control test"): two tweens
    /// made from the same rects are the same tween (Flutter compares their `toString`).
    #[test]
    fn equal_inputs_make_equal_tweens() {
        let a = MaterialRectArcTween::new(ltwh(0., 0., 10., 10.), ltwh(0., 10., 10., 10.));
        let b = MaterialRectArcTween::new(ltwh(0., 0., 10., 10.), ltwh(0., 10., 10., 10.));
        assert_eq!(a, b);
        assert_eq!(
            MaterialPointArcTween::new(p(0., 0.), p(0., 10.)),
            MaterialPointArcTween::new(p(0., 0.), p(0., 10.))
        );
    }
}
