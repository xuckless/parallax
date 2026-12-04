// Ported from androidx/androidx graphics/graphics-shapes/src/commonMain/kotlin/androidx/graphics/shapes/Cubic.kt @
// 5086ec67fb0ed9263046241f1efff502af9cf5ba. Copyright 2022 The Android Open Source Project. Apache-2.0, see
// third_party/androidx/LICENSE.
//
// Changed: a `Copy` value over the eight floats; `PointTransformer` is a closure on a point. Dropped: the exact
// (non-`approximate`) bounds, `convexTo`, `empty`, the `+`, `*` and `/` operators, `MutableCubic` (every caller here
// builds new cubics), `toString`, `hashCode`.

use gpui::{Point, point};

use super::{DISTANCE_EPSILON, direction_vector, distance, dot_product, interpolate, rotate90};

/// This class holds the anchor and control point data for a single cubic Bézier curve, with anchor points
/// (anchor0X, anchor0Y) and (anchor1X, anchor1Y) at either end and control points (control0X, control0Y) and
/// (control1X, control1Y) determining the slope of the curve between the anchor points.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Cubic {
    pub(crate) points: [f32; 8],
}

impl Cubic {
    pub(crate) fn new(points: [f32; 8]) -> Self {
        Self { points }
    }

    pub(crate) fn from_points(
        anchor0: Point<f32>,
        control0: Point<f32>,
        control1: Point<f32>,
        anchor1: Point<f32>,
    ) -> Self {
        Self::new([
            anchor0.x, anchor0.y, control0.x, control0.y, control1.x, control1.y, anchor1.x,
            anchor1.y,
        ])
    }

    /// The first anchor point.
    pub(crate) fn anchor0(&self) -> Point<f32> {
        point(self.points[0], self.points[1])
    }

    /// The first control point.
    pub(crate) fn control0(&self) -> Point<f32> {
        point(self.points[2], self.points[3])
    }

    /// The second control point.
    pub(crate) fn control1(&self) -> Point<f32> {
        point(self.points[4], self.points[5])
    }

    /// The second anchor point.
    pub(crate) fn anchor1(&self) -> Point<f32> {
        point(self.points[6], self.points[7])
    }

    /// Returns a point on the curve for parameter t, representing the proportional distance along the curve between
    /// its starting point at anchor0 and ending point at anchor1.
    pub(crate) fn point_on_curve(&self, t: f32) -> Point<f32> {
        let u = 1. - t;
        let [a0x, a0y, c0x, c0y, c1x, c1y, a1x, a1y] = self.points;
        point(
            a0x * (u * u * u) + c0x * (3. * t * u * u) + c1x * (3. * t * t * u) + a1x * (t * t * t),
            a0y * (u * u * u) + c0y * (3. * t * u * u) + c1y * (3. * t * t * u) + a1y * (t * t * t),
        )
    }

    pub(crate) fn zero_length(&self) -> bool {
        (self.points[0] - self.points[6]).abs() < DISTANCE_EPSILON
            && (self.points[1] - self.points[7]).abs() < DISTANCE_EPSILON
    }

    /// The approximate bounds: the bounding box of all anchors and controls, as left, top, right, bottom. A curve
    /// might be of zero-length, with both anchors co-lated; then it is the point itself.
    pub(crate) fn calculate_bounds(&self) -> [f32; 4] {
        let [a0x, a0y, c0x, c0y, c1x, c1y, a1x, a1y] = self.points;
        match self.zero_length() {
            true => [a0x, a0y, a0x, a0y],
            false => [
                a0x.min(a1x).min(c0x.min(c1x)),
                a0y.min(a1y).min(c0y.min(c1y)),
                a0x.max(a1x).max(c0x.max(c1x)),
                a0y.max(a1y).max(c0y.max(c1y)),
            ],
        }
    }

    /// Returns two Cubics, created by splitting this curve at the given distance of [t] between the original starting
    /// and ending anchor points.
    pub(crate) fn split(&self, t: f32) -> (Cubic, Cubic) {
        let u = 1. - t;
        let on = self.point_on_curve(t);
        let [a0x, a0y, c0x, c0y, c1x, c1y, a1x, a1y] = self.points;
        (
            Cubic::new([
                a0x,
                a0y,
                a0x * u + c0x * t,
                a0y * u + c0y * t,
                a0x * (u * u) + c0x * (2. * u * t) + c1x * (t * t),
                a0y * (u * u) + c0y * (2. * u * t) + c1y * (t * t),
                on.x,
                on.y,
            ]),
            Cubic::new([
                on.x,
                on.y,
                c0x * (u * u) + c1x * (2. * u * t) + a1x * (t * t),
                c0y * (u * u) + c1y * (2. * u * t) + a1y * (t * t),
                c1x * u + a1x * t,
                c1y * u + a1y * t,
                a1x,
                a1y,
            ]),
        )
    }

    /// Utility function to reverse the control/anchor points for this curve.
    pub(crate) fn reverse(&self) -> Cubic {
        let [a0x, a0y, c0x, c0y, c1x, c1y, a1x, a1y] = self.points;
        Cubic::new([a1x, a1y, c1x, c1y, c0x, c0y, a0x, a0y])
    }

    /// Transforms the points in this [Cubic] with the given transformer and returns a new [Cubic].
    pub(crate) fn transformed(&self, f: &dyn Fn(Point<f32>) -> Point<f32>) -> Cubic {
        Cubic::from_points(
            f(self.anchor0()),
            f(self.control0()),
            f(self.control1()),
            f(self.anchor1()),
        )
    }

    /// Generates a bezier curve that is a straight line between the given anchor points. The control points lie 1/3
    /// of the distance from their respective anchor points.
    pub(crate) fn straight_line(x0: f32, y0: f32, x1: f32, y1: f32) -> Cubic {
        Cubic::new([
            x0,
            y0,
            interpolate(x0, x1, 1. / 3.),
            interpolate(y0, y1, 1. / 3.),
            interpolate(x0, x1, 2. / 3.),
            interpolate(y0, y1, 2. / 3.),
            x1,
            y1,
        ])
    }

    /// Generates a bezier curve that approximates a circular arc, with p0 and p1 as the starting and ending anchor
    /// points. The curve generated is the smallest of the two possible arcs around the entire 360-degree circle. Arcs
    /// of greater than 180 degrees should use more than one arc together. Note that p0 and p1 should be equidistant
    /// from the center.
    pub(crate) fn circular_arc(
        center_x: f32,
        center_y: f32,
        x0: f32,
        y0: f32,
        x1: f32,
        y1: f32,
    ) -> Cubic {
        let p0d = direction_vector(x0 - center_x, y0 - center_y);
        let p1d = direction_vector(x1 - center_x, y1 - center_y);
        let rotated_p0 = rotate90(p0d);
        let rotated_p1 = rotate90(p1d);
        let clockwise = dot_product(rotated_p0, point(x1 - center_x, y1 - center_y)) >= 0.;
        let cosa = dot_product(p0d, p1d);
        if cosa > 0.999 {
            // p0 ~= p1
            return Cubic::straight_line(x0, y0, x1, y1);
        }
        let k = distance(x0 - center_x, y0 - center_y) * 4. / 3.
            * ((2. * (1. - cosa)).sqrt() - (1. - cosa * cosa).sqrt())
            / (1. - cosa)
            * if clockwise { 1. } else { -1. };
        Cubic::new([
            x0,
            y0,
            x0 + rotated_p0.x * k,
            y0 + rotated_p0.y * k,
            x1 - rotated_p1.x * k,
            y1 - rotated_p1.y * k,
            x1,
            y1,
        ])
    }
}
