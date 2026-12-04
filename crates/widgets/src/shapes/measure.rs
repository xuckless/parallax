// Ported from androidx/androidx graphics/graphics-shapes/src/commonMain/kotlin/androidx/graphics/shapes/
// PolygonMeasure.kt @ 5086ec67fb0ed9263046241f1efff502af9cf5ba. Copyright 2023 The Android Open Source Project.
// Apache-2.0, see third_party/androidx/LICENSE.
//
// Changed: the `Measurer` interface goes (its one implementation, `LengthMeasurer`, is two functions); a measured
// feature points at its polygon's feature. Dropped: the `require` checks, the debug logging, `toString`, and
// `cutAndShift`'s shifted features (`Morph.match` reads the features before the shift).

use gpui::point;

use super::{
    Cubic, DISTANCE_EPSILON, RoundedPolygon, get_distance, polygon::Feature, positive_modulo,
};

/// A feature of a polygon along with the [0..1] progress at that feature.
#[derive(Clone, Copy, Debug)]
pub(super) struct ProgressableFeature<'a> {
    pub(super) progress: f32,
    pub(super) feature: &'a Feature,
}

/// A MeasuredCubic holds information about the cubic itself and the outline progress values (start and end) for the
/// cubic. This information is used to match cubics between shapes that lie at similar outline progress positions
/// along their respective shapes (after matching features and shifting).
///
/// Outline progress is a value in [0..1) that represents the distance traveled along the overall outline path of the
/// shape.
#[derive(Clone, Copy, Debug)]
pub(super) struct MeasuredCubic {
    pub(super) cubic: Cubic,
    pub(super) start_outline_progress: f32,
    pub(super) end_outline_progress: f32,
    measured_size: f32,
}

impl MeasuredCubic {
    fn new(cubic: Cubic, start_outline_progress: f32, end_outline_progress: f32) -> Self {
        Self {
            cubic,
            start_outline_progress,
            end_outline_progress,
            measured_size: measure_cubic(&cubic),
        }
    }

    /// Cut this MeasuredCubic into two MeasuredCubics at the given outline progress value.
    pub(super) fn cut_at_progress(
        &self,
        cut_outline_progress: f32,
    ) -> (MeasuredCubic, MeasuredCubic) {
        // Floating point errors further up can cause cutOutlineProgress to land just slightly outside of the start/end
        // progress for this cubic, so we limit it to those bounds to avoid further errors later
        let bounded_cut_outline_progress =
            cut_outline_progress.clamp(self.start_outline_progress, self.end_outline_progress);
        let outline_progress_size = self.end_outline_progress - self.start_outline_progress;
        let progress_from_start = bounded_cut_outline_progress - self.start_outline_progress;

        // Note that in earlier parts of the computation, we have empty MeasuredCubics (cubics with progressSize ==
        // 0f), but those cubics are filtered out before this method is called.
        let relative_progress = progress_from_start / outline_progress_size;
        let t = find_cubic_cut_point(&self.cubic, relative_progress * self.measured_size);

        // c1/c2 are the two new cubics, then we return MeasuredCubics created from them
        let (c1, c2) = self.cubic.split(t);
        (
            MeasuredCubic::new(
                c1,
                self.start_outline_progress,
                bounded_cut_outline_progress,
            ),
            MeasuredCubic::new(c2, bounded_cut_outline_progress, self.end_outline_progress),
        )
    }
}

/// A polygon's cubics, measured along its outline.
#[derive(Clone, Debug)]
pub(super) struct MeasuredPolygon {
    pub(super) cubics: Vec<MeasuredCubic>,
}

impl MeasuredPolygon {
    /// `outline_progress` has one more value than `cubics`: 0, each cubic's end, 1.
    fn new(cubics: &[Cubic], outline_progress: &[f32]) -> Self {
        let mut measured_cubics = Vec::new();
        let mut start_outline_progress = 0.;
        for (index, cubic) in cubics.iter().enumerate() {
            // Filter out "empty" cubics
            if outline_progress[index + 1] - outline_progress[index] > DISTANCE_EPSILON {
                measured_cubics.push(MeasuredCubic::new(
                    *cubic,
                    start_outline_progress,
                    outline_progress[index + 1],
                ));
                // The next measured cubic will start exactly where this one ends.
                start_outline_progress = outline_progress[index + 1];
            }
        }
        // We could have removed empty cubics at the end. Ensure the last measured cubic ends at 1f
        if let Some(last) = measured_cubics.last_mut() {
            last.end_outline_progress = 1.;
        }
        Self {
            cubics: measured_cubics,
        }
    }

    /// Finds the point in the input list of measured cubics that pass the given outline progress, and generates a new
    /// MeasuredPolygon (equivalent to this), that starts at that point. This usually means cutting the cubic that
    /// crosses the outline progress (unless the cut is at one of its ends) For example, given outline progress 0.4f
    /// and measured cubics on these outline progress ranges:
    ///
    /// c1 [0 -> 0.2] c2 [0.2 -> 0.5] c3 [0.5 -> 1.0]
    ///
    /// c2 will be cut in two, at the given outline progress, we can name these c2a [0.2 -> 0.4] and c2b [0.4 -> 0.5]
    ///
    /// The return then will have measured cubics [c2b, c3, c1, c2a], and they will have their outline progress ranges
    /// adjusted so the new list starts at 0. c2b [0 -> 0.1] c3 [0.1 -> 0.6] c1 [0.6 -> 0.8] c2a [0.8 -> 1.0]
    pub(super) fn cut_and_shift(&self, cutting_point: f32) -> MeasuredPolygon {
        if cutting_point < DISTANCE_EPSILON {
            return self.clone();
        }
        let cubics = &self.cubics;
        // Find the index of cubic we want to cut. The ranges cover 0..=1, so one is found.
        let target_index = cubics
            .iter()
            .position(|c| {
                (c.start_outline_progress..=c.end_outline_progress).contains(&cutting_point)
            })
            .unwrap_or(0);
        // Cut the target cubic.
        // b1, b2 are two resulting cubics after cut
        let (b1, b2) = cubics[target_index].cut_at_progress(cutting_point);

        // Construct the list of the cubics we need:
        // * The second part of the target cubic (after the cut)
        // * All cubics after the target, until the end + All cubics from the start, before the target cubic
        // * The first part of the target cubic (before the cut)
        let n = cubics.len();
        let ret_cubics: Vec<Cubic> = std::iter::once(b2.cubic)
            .chain((1..n).map(|i| cubics[(i + target_index) % n].cubic))
            .chain(std::iter::once(b1.cubic))
            .collect();

        // Construct the array of outline progress.
        // For example, if we have 3 cubics with outline progress [0 .. 0.3], [0.3 .. 0.8] & [0.8 .. 1.0], and we cut
        // + shift at 0.6:
        // 0.  0123456789
        //     |--|--/-|-|
        // The outline progresses will start at 0 (the cutting point, that shifs to 0.0), then 0.8 - 0.6 = 0.2, then
        // 1 - 0.6 = 0.4, then 0.3 - 0.6 + 1 = 0.7, then 1 (the cutting point again),
        // all together: (0.0, 0.2, 0.4, 0.7, 1.0)
        let ret_outline_progress: Vec<f32> = (0..n + 2)
            .map(|index| match index {
                0 => 0.,
                i if i == n + 1 => 1.,
                i => {
                    let cubic_index = (target_index + i - 1) % n;
                    positive_modulo(cubics[cubic_index].end_outline_progress - cutting_point, 1.)
                }
            })
            .collect();

        // Filter out all empty cubics (i.e. start and end anchor are (almost) the same point.)
        MeasuredPolygon::new(&ret_cubics, &ret_outline_progress)
    }
}

/// Measures `polygon`'s cubics along its outline, and each corner's progress at its middle cubic.
pub(super) fn measure_polygon(
    polygon: &RoundedPolygon,
) -> (MeasuredPolygon, Vec<ProgressableFeature<'_>>) {
    let mut cubics = Vec::new();
    let mut feature_to_cubic = Vec::new();

    // Get the cubics from the polygon, at the same time, extract the features and keep a reference to the
    // representative cubic we will use.
    for feature in &polygon.features {
        for (cubic_index, cubic) in feature.cubics().iter().enumerate() {
            match feature {
                Feature::Corner { cubics: c, .. } if cubic_index == c.len() / 2 => {
                    feature_to_cubic.push((feature, cubics.len()))
                }
                Feature::Corner { .. } | Feature::Edge(_) => {}
            }
            cubics.push(*cubic);
        }
    }
    let measures: Vec<f32> = std::iter::once(0.)
        .chain(cubics.iter().scan(0., |measure, cubic| {
            *measure += measure_cubic(cubic);
            Some(*measure)
        }))
        .collect();
    let total_measure = measures[measures.len() - 1];
    let outline_progress: Vec<f32> = measures.iter().map(|m| m / total_measure).collect();

    let features = feature_to_cubic
        .into_iter()
        .map(|(feature, ix)| ProgressableFeature {
            progress: positive_modulo((outline_progress[ix] + outline_progress[ix + 1]) / 2., 1.),
            feature,
        })
        .collect();

    (MeasuredPolygon::new(&cubics, &outline_progress), features)
}

/// Approximates the arc lengths of cubics by splitting the arc into segments and calculating their sizes. The more
/// segments, the more accurate the result will be to the true arc length. The default implementation has at least
/// 98.5% accuracy on the case of a circular arc, which is the worst case for our standard shapes.
///
/// The minimum number needed to achieve up to 98.5% accuracy from the true arc length. See
/// PolygonMeasureTest.measureCircle
const SEGMENTS: usize = 3;

/// `LengthMeasurer.measureCubic`: the size of the cubic (its approximate length).
pub(super) fn measure_cubic(c: &Cubic) -> f32 {
    closest_progress_to(c, f32::INFINITY).1
}

/// `LengthMeasurer.findCubicCutPoint`: given a measure between 0 and the cubic's size (if not, it is capped), the
/// parameter t of the cubic at which that measure is reached.
fn find_cubic_cut_point(c: &Cubic, m: f32) -> f32 {
    closest_progress_to(c, m).0
}

fn closest_progress_to(cubic: &Cubic, threshold: f32) -> (f32, f32) {
    let mut total = 0.;
    let mut remainder = threshold;
    let mut prev = point(cubic.points[0], cubic.points[1]);

    for i in 1..=SEGMENTS {
        let progress = i as f32 / SEGMENTS as f32;
        let p = cubic.point_on_curve(progress);
        let segment = get_distance(p - prev);

        if segment >= remainder {
            return (
                progress - (1. - remainder / segment) / SEGMENTS as f32,
                threshold,
            );
        }

        remainder -= segment;
        total += segment;
        prev = p;
    }

    (1., total)
}
