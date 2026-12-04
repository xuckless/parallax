// Ported from androidx/androidx graphics/graphics-shapes/src/commonMain/kotlin/androidx/graphics/shapes/Morph.kt @
// 5086ec67fb0ed9263046241f1efff502af9cf5ba. Copyright 2022 The Android Open Source Project. Apache-2.0, see
// third_party/androidx/LICENSE.
//
// Dropped: `calculateBounds`, `calculateMaxBounds`, `forEachCubic` and `MutableCubic` (the loading indicator reads
// `asCubics`), the `require` that both shapes are fully matched, the debug logging and SVG export.

use super::{
    ANGLE_EPSILON, Cubic, RoundedPolygon, interpolate,
    mapping::feature_mapper,
    measure::{MeasuredCubic, measure_polygon},
    positive_modulo,
};

/// This class is used to animate between start and end polygons objects.
///
/// Morphing between arbitrary objects can be problematic because it can be difficult to determine how the points of a
/// given shape map to the points of some other shape. [Morph] simplifies the problem by only operating on
/// [RoundedPolygon] objects, which are known to have similar, contiguous structures. The morph works by determining how
/// to map the curves of the two shapes together (based on proximity and other information, such as distance to
/// polygon vertices and concavity), and splitting curves when the shapes do not have the same number of curves or
/// when the curve placement within the shapes is very different.
#[derive(Clone, Debug)]
pub(crate) struct Morph {
    /// The structure which holds the actual shape being morphed. It contains all cubics necessary to represent the
    /// start and end shapes (the original cubics in the shapes may be cut to align the start/end shapes), matched one
    /// to one in each Pair.
    morph_match: Vec<(Cubic, Cubic)>,
}

impl Morph {
    pub(crate) fn new(start: &RoundedPolygon, end: &RoundedPolygon) -> Self {
        Self {
            morph_match: match_polygons(start, end),
        }
    }

    /// Returns a representation of the morph object at a given [progress] value as a list of Cubics.
    ///
    /// [progress] is a value from 0 to 1 that determines the morph's current shape, between the start and end shapes
    /// provided at construction time. A value of 0 results in the start shape, a value of 1 results in the end shape,
    /// and any value in between results in a shape which is a linear interpolation between those two shapes. The range
    /// is generally [0..1] and values outside could result in undefined shapes, but values close to (but outside) the
    /// range can be used to get an exaggerated effect (e.g., for a bounce or overshoot animation).
    pub(crate) fn as_cubics(&self, progress: f32) -> Vec<Cubic> {
        let mut cubics: Vec<Cubic> = self
            .morph_match
            .iter()
            .map(|(first, second)| {
                Cubic::new(std::array::from_fn(|it| {
                    interpolate(first.points[it], second.points[it], progress)
                }))
            })
            .collect();
        // The first/last mechanism here ensures that the final anchor point in the shape exactly matches the first
        // anchor point. There can be rendering artifacts introduced by those points being slightly off, even by much
        // less than a pixel
        let first = cubics.first().map(|c| (c.points[0], c.points[1]));
        if let (Some(last), Some((x, y))) = (cubics.last_mut(), first) {
            last.points[6] = x;
            last.points[7] = y;
        }
        cubics
    }
}

/// `match`, called at Morph construction time, creates the structure used to animate between the start and end
/// shapes. The technique is to match geometry (curves) between the shapes when and where possible, and to create
/// new/placeholder curves when necessary (when one of the shapes has more curves than the other). The result is a list
/// of pairs of Cubic curves. Those curves are the matched pairs: the first of each pair holds the geometry of the
/// start shape, the second holds the geometry for the end shape. Changing the progress of a Morph object simply
/// interpolates between all pairs of curves for the morph shape.
///
/// Curves on both shapes are matched by running the measurer to determine where the points are in each shape
/// (proportionally, along the outline), and then running [feature_mapper] which decides how to map (match) all of the
/// curves with each other.
fn match_polygons(p1: &RoundedPolygon, p2: &RoundedPolygon) -> Vec<(Cubic, Cubic)> {
    // Measure polygons, returns lists of measured cubics for each polygon, which we then use to match start/end curves
    // features1 and 2 will contain the list of corners (just the inner circular curve) along with the progress at the
    // middle of those corners. These measurement values are then used to compare and match between the two polygons
    let (measured_polygon1, features1) = measure_polygon(p1);
    let (measured_polygon2, features2) = measure_polygon(p2);

    // Map features: doubleMapper is the result of mapping the features in each shape to the closest feature in the
    // other shape. Given a progress in one of the shapes it can be used to find the corresponding progress in the
    // other shape (in both directions)
    let double_mapper = feature_mapper(&features1, &features2);

    // cut point on poly2 is the mapping of the 0 point on poly1
    let polygon2_cut_point = double_mapper.map(0.);

    // Cut and rotate. Polygons start at progress 0, and the featureMapper has decided that we want to match progress 0
    // in the first polygon to `polygon2CutPoint` on the second polygon. So we need to cut the second polygon there and
    // "rotate it", so as we walk through both polygons we can find the matching. The resulting bs1/2 are
    // MeasuredPolygons, whose MeasuredCubics start from outlineProgress=0 and increasing until outlineProgress=1
    let bs1 = measured_polygon1.cubics;
    let bs2 = measured_polygon2.cut_and_shift(polygon2_cut_point).cubics;

    // Match. Now we can compare the two lists of measured cubics and create a list of pairs of cubics [ret], which are
    // the start/end curves that represent the Morph object and the start and end shapes, and which can be
    // interpolated to animate the between those shapes.
    let mut ret = Vec::new();
    // i1/i2 are the indices of the current cubic on the start (1) and end (2) shapes
    let mut i1 = 0;
    let mut i2 = 0;
    // b1, b2 are the current measured cubic for each polygon
    let next = |bs: &[MeasuredCubic], i: &mut usize| {
        let b = bs.get(*i).copied();
        *i += 1;
        b
    };
    let mut b1 = next(&bs1, &mut i1);
    let mut b2 = next(&bs2, &mut i2);
    // Iterate until all curves are accounted for and matched
    while let (Some(c1), Some(c2)) = (b1, b2) {
        // Progresses are in shape1's perspective
        // b1a, b2a are ending progress values of current measured cubics in [0,1] range
        let b1a = match i1 == bs1.len() {
            true => 1.,
            false => c1.end_outline_progress,
        };
        let b2a = match i2 == bs2.len() {
            true => 1.,
            false => double_mapper.map_back(positive_modulo(
                c2.end_outline_progress + polygon2_cut_point,
                1.,
            )),
        };
        let minb = b1a.min(b2a);
        // min b is the progress at which the curve that ends first ends. If both curves ends roughly there, no cutting
        // is needed, we have a match. If one curve extends beyond, we need to cut it.
        let (seg1, newb1) = match b1a > minb + ANGLE_EPSILON {
            true => {
                let (seg, rest) = c1.cut_at_progress(minb);
                (seg, Some(rest))
            }
            false => (c1, next(&bs1, &mut i1)),
        };
        let (seg2, newb2) = match b2a > minb + ANGLE_EPSILON {
            true => {
                let (seg, rest) = c2.cut_at_progress(positive_modulo(
                    double_mapper.map(minb) - polygon2_cut_point,
                    1.,
                ));
                (seg, Some(rest))
            }
            false => (c2, next(&bs2, &mut i2)),
        };
        ret.push((seg1.cubic, seg2.cubic));
        b1 = newb1;
        b2 = newb2;
    }
    ret
}
