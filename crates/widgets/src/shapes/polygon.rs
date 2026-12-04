// Ported from androidx/androidx graphics/graphics-shapes/src/commonMain/kotlin/androidx/graphics/shapes/
// RoundedPolygon.kt, CornerRounding.kt, Features.kt and Shapes.kt (`circle`, `star`) @
// 5086ec67fb0ed9263046241f1efff502af9cf5ba. Copyright 2022 - 2023 The Android Open Source Project. Apache-2.0, see
// third_party/androidx/LICENSE.
//
// Changed: `Feature` is one enum (an edge, or a corner and its convexity); vertices are points, not a flat float
// array; the `Float.MIN_VALUE` "no center given" sentinel is an `Option`. Dropped: the `require` checks (vertex
// counts, contiguity; every polygon here is a fixed Material shape the tests build), the features constructor,
// `Feature`'s builders, `reversed` and `isIgnorableFeature`, `rectangle`, `pill`, `pillStar`, `star`'s
// `innerRounding` and `perVertexRounding`, the exact (non-`approximate`) bounds, `toString`, `equals`, `hashCode`.

use gpui::{Point, point};

use super::{
    Cubic, DISTANCE_EPSILON, convex, direction_vector, distance, distance_squared, dot_product,
    get_direction, get_distance, interpolate_point, radial_to_cartesian, rotate90,
};

/// CornerRounding defines the amount and quality around a given vertex of a shape. [radius] defines the radius of the
/// circle which forms the basis of the rounding for the vertex. [smoothing] defines the amount by which the curve is
/// extended from the circular arc around the corner to the edge between vertices.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct CornerRounding {
    /// A value of 0 or greater, representing the radius of the circle which defines the inner rounding arc of the
    /// corner. A value of 0 indicates that the corner is sharp, or completely unrounded.
    pub(crate) radius: f32,
    /// The amount by which the arc is "smoothed" by extending the curve from the inner circular arc to the edge
    /// between vertices. 0: only a circular arc; 1: no circular arc, the flanking curves meet at the middle.
    pub(crate) smoothing: f32,
}

impl CornerRounding {
    /// [UNROUNDED] has a rounding radius of zero, producing a sharp corner at a vertex.
    pub(crate) const UNROUNDED: CornerRounding = CornerRounding::new(0.);

    pub(crate) const fn new(radius: f32) -> Self {
        Self {
            radius,
            smoothing: 0.,
        }
    }
}

/// Features group cubics into (straight) edges, convex corners, or concave corners. [Morph] maps corners to corners
/// of the same concavity, and ignores edges.
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum Feature {
    /// Edges lie between corners and have no vertex or concavity; the curves are simply straight lines.
    Edge(Vec<Cubic>),
    /// How the corner is rounded (or not), and whether it is convex. A regular polygon has all convex corners, while a
    /// star polygon generally has both convex (outer) and concave (inner) corners.
    Corner { cubics: Vec<Cubic>, convex: bool },
}

impl Feature {
    pub(crate) fn cubics(&self) -> &[Cubic] {
        match self {
            Feature::Edge(cubics) | Feature::Corner { cubics, .. } => cubics,
        }
    }

    /// Transforms the points in this [Feature] with the given transformer and returns a new [Feature].
    fn transformed(&self, f: &dyn Fn(Point<f32>) -> Point<f32>) -> Feature {
        let cubics = self.cubics().iter().map(|c| c.transformed(f)).collect();
        match self {
            Feature::Edge(_) => Feature::Edge(cubics),
            Feature::Corner { convex, .. } => Feature::Corner {
                cubics,
                convex: *convex,
            },
        }
    }
}

/// The RoundedPolygon class allows simple construction of polygonal shapes with optional rounding at the vertices.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct RoundedPolygon {
    pub(crate) features: Vec<Feature>,
    pub(crate) center: Point<f32>,
    /// A flattened version of the [Feature]s, as a List<Cubic>.
    pub(crate) cubics: Vec<Cubic>,
}

impl RoundedPolygon {
    fn new(features: Vec<Feature>, center: Point<f32>) -> Self {
        let cubics = flatten(&features, center);
        Self {
            features,
            center,
            cubics,
        }
    }

    /// Transforms (scales/translates/etc.) this [RoundedPolygon] with the given transformer and returns a new
    /// [RoundedPolygon].
    pub(crate) fn transformed(&self, f: &dyn Fn(Point<f32>) -> Point<f32>) -> RoundedPolygon {
        RoundedPolygon::new(
            self.features
                .iter()
                .map(|feature| feature.transformed(f))
                .collect(),
            f(self.center),
        )
    }

    /// Creates a new RoundedPolygon, moving and resizing this one, so it's completely inside the (0, 0) -> (1, 1)
    /// square, centered if there extra space in one direction
    pub(crate) fn normalized(&self) -> RoundedPolygon {
        let [left, top, right, bottom] = self.calculate_bounds();
        let (width, height) = (right - left, bottom - top);
        let side = width.max(height);
        // Center the shape if bounds are not a square
        let offset_x = (side - width) / 2. - left;
        let offset_y = (side - height) / 2. - top;
        self.transformed(&|p| point((p.x + offset_x) / side, (p.y + offset_y) / side))
    }

    /// Like [calculate_bounds], but determines the max dimension of the shape (by calculating the distance from its
    /// center to the start and midpoint of each curve) and returns a square which can be used to hold the object in
    /// any rotation: left, top, right, bottom.
    pub(crate) fn calculate_max_bounds(&self) -> [f32; 4] {
        let (cx, cy) = (self.center.x, self.center.y);
        let max_dist_squared = self.cubics.iter().fold(0f32, |max, cubic| {
            let anchor_distance = distance_squared(cubic.points[0] - cx, cubic.points[1] - cy);
            let middle = cubic.point_on_curve(0.5);
            let middle_distance = distance_squared(middle.x - cx, middle.y - cy);
            max.max(anchor_distance.max(middle_distance))
        });
        let d = max_dist_squared.sqrt();
        [cx - d, cy - d, cx + d, cy + d]
    }

    /// Calculates the axis-aligned bounds of the object (the approximate form: the min/max values of all anchor and
    /// control points): left, top, right, bottom. androidx starts the maxima at `Float.MIN_VALUE` (the smallest
    /// positive float), kept as ported; every shape here reaches past it.
    pub(crate) fn calculate_bounds(&self) -> [f32; 4] {
        let start = [f32::MAX, f32::MAX, f32::from_bits(1), f32::from_bits(1)];
        self.cubics.iter().fold(start, |[l, t, r, b], cubic| {
            let [cl, ct, cr, cb] = cubic.calculate_bounds();
            [l.min(cl), t.min(ct), r.max(cr), b.max(cb)]
        })
    }

    /// Takes the vertices plus [CornerRounding] parameters, and creates the actual [RoundedPolygon] shape, rounding
    /// around the vertices (or not) as specified. `per_vertex_rounding`, if given, has one rounding per vertex;
    /// `center` is estimated from the vertices when not given.
    pub(crate) fn from_vertices(
        vertices: &[Point<f32>],
        rounding: CornerRounding,
        per_vertex_rounding: Option<&[CornerRounding]>,
        center: Option<Point<f32>>,
    ) -> RoundedPolygon {
        let n = vertices.len();
        let rounded_corners: Vec<RoundedCorner> = (0..n)
            .map(|i| {
                let vtx_rounding = per_vertex_rounding.map_or(rounding, |r| r[i]);
                RoundedCorner::new(
                    vertices[(i + n - 1) % n],
                    vertices[i],
                    vertices[(i + 1) % n],
                    vtx_rounding,
                )
            })
            .collect();

        // For each side, check if we have enough space to do the cuts needed, and if not split the available space,
        // first for round cuts, then for smoothing if there is space left. Each element in this list is a pair, that
        // represent how much we can do of the cut for the given side (side i goes from corner i to corner i+1), the
        // elements of the pair are: first is how much we can use of expectedRoundCut, second how much of expectedCut
        let cut_adjusts: Vec<(f32, f32)> = (0..n)
            .map(|ix| {
                let (here, next) = (&rounded_corners[ix], &rounded_corners[(ix + 1) % n]);
                let expected_round_cut = here.expected_round_cut + next.expected_round_cut;
                let expected_cut = here.expected_cut() + next.expected_cut();
                let side = vertices[ix] - vertices[(ix + 1) % n];
                let side_size = distance(side.x, side.y);
                // Check expectedRoundCut first, and ensure we fulfill rounding needs first for both corners before
                // using space for smoothing
                if expected_round_cut > side_size {
                    // Not enough room for fully rounding, see how much we can actually do.
                    (side_size / expected_round_cut, 0.)
                } else if expected_cut > side_size {
                    // We can do full rounding, but not full smoothing.
                    (
                        1.,
                        (side_size - expected_round_cut) / (expected_cut - expected_round_cut),
                    )
                } else {
                    // There is enough room for rounding & smoothing.
                    (1., 1.)
                }
            })
            .collect();
        // Create and store list of beziers for each [potentially] rounded corner
        let corners: Vec<Vec<Cubic>> = (0..n)
            .map(|i| {
                // allowedCuts[0] is for the side from the previous corner to this one,
                // allowedCuts[1] is for the side from this corner to the next one.
                let corner = &rounded_corners[i];
                let [cut0, cut1] = [0, 1].map(|delta| {
                    let (round_cut_ratio, cut_ratio) = cut_adjusts[(i + n - 1 + delta) % n];
                    corner.expected_round_cut * round_cut_ratio
                        + (corner.expected_cut() - corner.expected_round_cut) * cut_ratio
                });
                corner.get_cubics(cut0, cut1)
            })
            .collect();
        // Finally, store the calculated cubics. This includes all of the rounded corners from above, along with new
        // cubics representing the edges between those corners.
        let features = (0..n)
            .flat_map(|i| {
                let (end, next_start) = (
                    corners[i][corners[i].len() - 1].anchor1(),
                    corners[(i + 1) % n][0].anchor0(),
                );
                [
                    Feature::Corner {
                        cubics: corners[i].clone(),
                        convex: convex(
                            vertices[(i + n - 1) % n],
                            vertices[i],
                            vertices[(i + 1) % n],
                        ),
                    },
                    Feature::Edge(vec![Cubic::straight_line(
                        end.x,
                        end.y,
                        next_start.x,
                        next_start.y,
                    )]),
                ]
            })
            .collect();
        RoundedPolygon::new(
            features,
            center.unwrap_or_else(|| calculate_center(vertices)),
        )
    }

    /// The polygon of [num_vertices] vertices positioned on a virtual circle around [center], each [radius] from it,
    /// equally spaced.
    pub(crate) fn regular(
        num_vertices: usize,
        radius: f32,
        center: Point<f32>,
        rounding: CornerRounding,
    ) -> RoundedPolygon {
        let vertices: Vec<Point<f32>> = (0..num_vertices)
            .map(|i| {
                radial_to_cartesian(
                    radius,
                    std::f32::consts::PI / num_vertices as f32 * 2. * i as f32,
                    center,
                )
            })
            .collect();
        RoundedPolygon::from_vertices(&vertices, rounding, None, Some(center))
    }

    /// Creates a circular shape, approximating the rounding of the shape around the underlying polygon vertices.
    pub(crate) fn circle(num_vertices: usize, radius: f32, center: Point<f32>) -> RoundedPolygon {
        // Half of the angle between two adjacent vertices on the polygon
        let theta = std::f32::consts::PI / num_vertices as f32;
        // Radius of the underlying RoundedPolygon object given the desired radius of the circle
        let polygon_radius = radius / theta.cos();
        RoundedPolygon::regular(
            num_vertices,
            polygon_radius,
            center,
            CornerRounding::new(radius),
        )
    }

    /// Creates a star polygon, which is like a regular polygon except every other vertex is on either an inner or
    /// outer radius, centred on (0, 0).
    pub(crate) fn star(
        num_vertices_per_radius: usize,
        radius: f32,
        inner_radius: f32,
        rounding: CornerRounding,
    ) -> RoundedPolygon {
        let step = std::f32::consts::PI / num_vertices_per_radius as f32;
        let vertices: Vec<Point<f32>> = (0..num_vertices_per_radius)
            .flat_map(|i| {
                let i = i as f32;
                [
                    radial_to_cartesian(radius, step * 2. * i, point(0., 0.)),
                    radial_to_cartesian(inner_radius, step * (2. * i + 1.), point(0., 0.)),
                ]
            })
            .collect();
        RoundedPolygon::from_vertices(&vertices, rounding, None, Some(point(0., 0.)))
    }
}

/// The cubics of `features`, flattened. The first/last mechanism here ensures that the final anchor point in the shape
/// exactly matches the first anchor point. There can be rendering artifacts introduced by those points being slightly
/// off, even by much less than a pixel
fn flatten(features: &[Feature], center: Point<f32>) -> Vec<Cubic> {
    let mut cubics = Vec::new();
    let mut first_cubic: Option<Cubic> = None;
    let mut last_cubic: Option<Cubic> = None;
    let split = features
        .first()
        .map(Feature::cubics)
        .filter(|c| c.len() == 3)
        .map(|c| {
            let (start, end) = c[1].split(0.5);
            (vec![c[0], start], vec![end, c[2]])
        });
    // iterating one past the features list size allows us to insert the initial split cubic if it exists
    for i in 0..=features.len() {
        let feature_cubics: &[Cubic] = match &split {
            Some((_, end)) if i == 0 => end,
            Some((start, _)) if i == features.len() => start,
            None if i == features.len() => break,
            Some(_) | None => features[i].cubics(),
        };
        for cubic in feature_cubics {
            // Skip zero-length curves; they add nothing and can trigger rendering artifacts
            match (cubic.zero_length(), &mut last_cubic) {
                (false, last) => {
                    cubics.extend(last.replace(*cubic));
                    first_cubic.get_or_insert(*cubic);
                }
                // Dropping several zero-ish length curves in a row can lead to enough discontinuity to throw an
                // exception later, even though the distances are quite small. Account for that by making the last
                // cubic use the latest anchor point, always.
                (true, Some(last)) => {
                    last.points[6] = cubic.points[6];
                    last.points[7] = cubic.points[7];
                }
                (true, None) => {}
            }
        }
    }
    match (last_cubic, first_cubic) {
        (Some(last), Some(first)) => {
            let p = last.points;
            cubics.push(Cubic::new([
                p[0],
                p[1],
                p[2],
                p[3],
                p[4],
                p[5],
                first.points[0],
                first.points[1],
            ]));
        }
        // Empty / 0-sized polygon.
        (None, _) | (_, None) => cubics.push(Cubic::new([
            center.x, center.y, center.x, center.y, center.x, center.y, center.x, center.y,
        ])),
    }
    cubics
}

/// Calculates an estimated center position for the polygon: the average of its vertices.
fn calculate_center(vertices: &[Point<f32>]) -> Point<f32> {
    let sum = vertices.iter().fold(point(0., 0.), |sum, v| sum + *v);
    sum / vertices.len() as f32
}

/// Holds the information about each corner in a polygon. The shape of the corner can be returned by calling
/// [get_cubics]. If rounding is zero, the corner is a single point at [p1], a [Cubic] of length 0. Else it is rounded
/// with a curve approximating a circular arc of the radius specified in the rounding, or with three curves if it has a
/// nonzero smoothing: a circular arc in the middle and two symmetrical flanking curves on either side.
///
/// This is a class because we usually need to do the work in 2 steps: first we determine how much we want to cut to
/// comply with the parameters, then we are given how much we can actually cut (because of space restrictions outside
/// this corner)
struct RoundedCorner {
    p0: Point<f32>,
    p1: Point<f32>,
    p2: Point<f32>,
    d1: Point<f32>,
    d2: Point<f32>,
    corner_radius: f32,
    smoothing: f32,
    expected_round_cut: f32,
}

impl RoundedCorner {
    fn new(p0: Point<f32>, p1: Point<f32>, p2: Point<f32>, rounding: CornerRounding) -> Self {
        let v01 = p0 - p1;
        let v21 = p2 - p1;
        let d01 = get_distance(v01);
        let d21 = get_distance(v21);
        if d01 > 0. && d21 > 0. {
            let d1 = v01 / d01;
            let d2 = v21 / d21;
            // cosine of angle at p1 is dot product of unit vectors to the other two vertices
            let cos_angle = dot_product(d1, d2);
            // identity: sin^2 + cos^2 = 1
            // sinAngle gives us the intersection
            let sin_angle = (1. - cos_angle * cos_angle).sqrt();
            // How much we need to cut, as measured on a side, to get the required radius calculating where the
            // rounding circle hits the edge. This uses the identity of tan(A/2) = sinA/(1 + cosA), where
            // tan(A/2) = radius/cut
            let expected_round_cut = match sin_angle > 1e-3 {
                true => rounding.radius * (cos_angle + 1.) / sin_angle,
                false => 0.,
            };
            Self {
                p0,
                p1,
                p2,
                d1,
                d2,
                corner_radius: rounding.radius,
                smoothing: rounding.smoothing,
                expected_round_cut,
            }
        } else {
            // One (or both) of the sides is empty, not much we can do.
            Self {
                p0,
                p1,
                p2,
                d1: point(0., 0.),
                d2: point(0., 0.),
                corner_radius: 0.,
                smoothing: 0.,
                expected_round_cut: 0.,
            }
        }
    }

    /// smoothing changes the actual cut. 0 is same as expectedRoundCut, 1 doubles it
    fn expected_cut(&self) -> f32 {
        (1. + self.smoothing) * self.expected_round_cut
    }

    fn get_cubics(&self, allowed_cut0: f32, allowed_cut1: f32) -> Vec<Cubic> {
        // We use the minimum of both cuts to determine the radius, but if there is more space in one side we can use
        // it for smoothing.
        let allowed_cut = allowed_cut0.min(allowed_cut1);
        // Nothing to do, just use lines, or a point
        if self.expected_round_cut < DISTANCE_EPSILON
            || allowed_cut < DISTANCE_EPSILON
            || self.corner_radius < DISTANCE_EPSILON
        {
            let p1 = self.p1;
            return vec![Cubic::straight_line(p1.x, p1.y, p1.x, p1.y)];
        }
        // How much of the cut is required for the rounding part.
        let actual_round_cut = allowed_cut.min(self.expected_round_cut);
        // We have two smoothing values, one for each side of the vertex. Space is used for rounding values first. If
        // there is space left over, then we apply smoothing, if it was requested
        let actual_smoothing0 = self.calculate_actual_smoothing_value(allowed_cut0);
        let actual_smoothing1 = self.calculate_actual_smoothing_value(allowed_cut1);
        // Scale the radius if needed
        let actual_r = self.corner_radius * actual_round_cut / self.expected_round_cut;
        // Distance from the corner (p1) to the center
        let center_distance = (actual_r * actual_r + actual_round_cut * actual_round_cut).sqrt();
        // Center of the arc we will use for rounding
        let center = self.p1 + get_direction((self.d1 + self.d2) / 2.) * center_distance;
        let circle_intersection0 = self.p1 + self.d1 * actual_round_cut;
        let circle_intersection2 = self.p1 + self.d2 * actual_round_cut;
        let flanking0 = compute_flanking_curve(
            actual_round_cut,
            actual_smoothing0,
            self.p1,
            self.p0,
            circle_intersection0,
            circle_intersection2,
            center,
            actual_r,
        );
        let flanking2 = compute_flanking_curve(
            actual_round_cut,
            actual_smoothing1,
            self.p1,
            self.p2,
            circle_intersection2,
            circle_intersection0,
            center,
            actual_r,
        )
        .reverse();
        vec![
            flanking0,
            Cubic::circular_arc(
                center.x,
                center.y,
                flanking0.points[6],
                flanking0.points[7],
                flanking2.points[0],
                flanking2.points[1],
            ),
            flanking2,
        ]
    }

    /// If allowedCut (the amount we are able to cut) is greater than the expected cut (without smoothing applied
    /// yet), then there is room to apply smoothing and we calculate the actual smoothing value here.
    fn calculate_actual_smoothing_value(&self, allowed_cut: f32) -> f32 {
        if allowed_cut > self.expected_cut() {
            self.smoothing
        } else if allowed_cut > self.expected_round_cut {
            self.smoothing * (allowed_cut - self.expected_round_cut)
                / (self.expected_cut() - self.expected_round_cut)
        } else {
            0.
        }
    }
}

/// Compute a Bezier to connect the linear segment defined by corner and sideStart with the circular segment defined by
/// circleCenter, circleSegmentIntersection, otherCircleSegmentIntersection and actualR. The bezier will start at the
/// linear segment and end on the circular segment.
#[allow(clippy::too_many_arguments)] // androidx's signature, kept for diffing
fn compute_flanking_curve(
    actual_round_cut: f32,
    actual_smoothing_values: f32,
    corner: Point<f32>,
    side_start: Point<f32>,
    circle_segment_intersection: Point<f32>,
    other_circle_segment_intersection: Point<f32>,
    circle_center: Point<f32>,
    actual_r: f32,
) -> Cubic {
    // sideStart is the anchor, 'anchor' is actual control point
    let side_direction = get_direction(side_start - corner);
    let curve_start = corner + side_direction * actual_round_cut * (1. + actual_smoothing_values);
    // We use an approximation to cut a part of the circle section proportional to 1 - smooth, When smooth = 0, we
    // take the full section, when smooth = 1, we take nothing.
    // TODO: revisit this, it can be problematic as it approaches 180 degrees
    let p = interpolate_point(
        circle_segment_intersection,
        (circle_segment_intersection + other_circle_segment_intersection) / 2.,
        actual_smoothing_values,
    );
    // The flanking curve ends on the circle
    let curve_end =
        circle_center + direction_vector(p.x - circle_center.x, p.y - circle_center.y) * actual_r;
    // The anchor on the circle segment side is in the intersection between the tangent to the circle in the
    // circle/flanking curve boundary and the linear segment.
    let circle_tangent = rotate90(curve_end - circle_center);
    let anchor_end = line_intersection(side_start, side_direction, curve_end, circle_tangent)
        .unwrap_or(circle_segment_intersection);
    // From what remains, we pick a point for the start anchor.
    // 2/3 seems to come from design tools?
    let anchor_start = (curve_start + anchor_end * 2.) / 3.;
    Cubic::from_points(curve_start, anchor_start, anchor_end, curve_end)
}

/// Returns the intersection point of the two lines d0->d1 and p0->p1, or None if the lines do not intersect
fn line_intersection(
    p0: Point<f32>,
    d0: Point<f32>,
    p1: Point<f32>,
    d1: Point<f32>,
) -> Option<Point<f32>> {
    let rotated_d1 = rotate90(d1);
    let den = dot_product(d0, rotated_d1);
    if den.abs() < DISTANCE_EPSILON {
        return None;
    }
    let num = dot_product(p1 - p0, rotated_d1);
    // Also check the relative value. This is equivalent to abs(den/num) < DistanceEpsilon, but avoid doing a division
    if den.abs() < DISTANCE_EPSILON * num.abs() {
        return None;
    }
    let k = num / den;
    Some(p0 + d0 * k)
}
