// Ported from androidx/androidx graphics/graphics-shapes/src/commonMain/kotlin/androidx/graphics/shapes/
// FloatMapping.kt and FeatureMapping.kt @ 5086ec67fb0ed9263046241f1efff502af9cf5ba. Copyright 2023 The Android Open
// Source Project. Apache-2.0, see third_party/androidx/LICENSE.
//
// Changed: used features are tracked by index; a second feature at a progress already mapped is skipped where
// androidx throws ("There can't be two features with the same progress"). Dropped: `validateProgress` and the other
// `require` checks, `DoubleMapper.Identity` (the identity mapping is `IDENTITY_MAPPING`), the debug logging.

use gpui::{Point, point};

use super::{DISTANCE_EPSILON, measure::ProgressableFeature, polygon::Feature, positive_modulo};

/// Checks if the given progress is in the given progress range, since progress is in the [0..1) interval, and wraps,
/// there is a special case when progressTo < progressFrom. For example, if the progress range is 0.7 to 0.2, both 0.8
/// and 0.1 are inside and 0.5 is outside.
fn progress_in_range(progress: f32, progress_from: f32, progress_to: f32) -> bool {
    match progress_to >= progress_from {
        true => (progress_from..=progress_to).contains(&progress),
        false => progress >= progress_from || progress <= progress_to,
    }
}

/// Maps from one set of progress values to another. This is used by DoubleMapper to retrieve the value on one shape
/// that maps to the appropriate value on the other.
fn linear_map(x_values: &[f32], y_values: &[f32], x: f32) -> f32 {
    let n = x_values.len();
    // The segments wrap around the whole 0..1 range, so one holds `x`.
    let segment_start_index = (0..n)
        .find(|&i| progress_in_range(x, x_values[i], x_values[(i + 1) % n]))
        .unwrap_or(0);
    let segment_end_index = (segment_start_index + 1) % n;
    let segment_size_x = positive_modulo(
        x_values[segment_end_index] - x_values[segment_start_index],
        1.,
    );
    let segment_size_y = positive_modulo(
        y_values[segment_end_index] - y_values[segment_start_index],
        1.,
    );
    let position_in_segment = match segment_size_x < 0.001 {
        true => 0.5,
        false => positive_modulo(x - x_values[segment_start_index], 1.) / segment_size_x,
    };
    positive_modulo(
        y_values[segment_start_index] + segment_size_y * position_in_segment,
        1.,
    )
}

/// DoubleMapper creates mappings from values in the [0..1) source space to values in the [0..1) target space, and
/// back. This mapping is created given a finite list of representative mappings, and this is extended to the whole
/// interval by linear interpolation, and wrapping around. For example, if we have mappings 0.2 to 0.5 and 0.4 to 0.6,
/// then 0.3 (which is in the middle of the source interval) will be mapped to 0.55 (the middle of the targets for the
/// interval), 0.21 will map to 0.505, and so on.
pub(super) struct DoubleMapper {
    source_values: Vec<f32>,
    target_values: Vec<f32>,
}

impl DoubleMapper {
    /// Both source values and target values should be monotonically increasing, with the exception of maybe one time
    /// (since progress wraps around).
    pub(super) fn new(mappings: &[(f32, f32)]) -> Self {
        Self {
            source_values: mappings.iter().map(|m| m.0).collect(),
            target_values: mappings.iter().map(|m| m.1).collect(),
        }
    }

    pub(super) fn map(&self, x: f32) -> f32 {
        linear_map(&self.source_values, &self.target_values, x)
    }

    pub(super) fn map_back(&self, x: f32) -> f32 {
        linear_map(&self.target_values, &self.source_values, x)
    }
}

/// Distance between two progress values. Since progress wraps around, we consider a difference of 0.99 as a distance
/// of 0.01
fn progress_distance(p1: f32, p2: f32) -> f32 {
    let d = (p1 - p2).abs();
    d.min(1. - d)
}

/// featureMapper creates a mapping between the "features" (rounded corners) of two shapes
pub(super) fn feature_mapper(
    features1: &[ProgressableFeature],
    features2: &[ProgressableFeature],
) -> DoubleMapper {
    DoubleMapper::new(&do_mapping(&corners(features1), &corners(features2)))
}

/// The corners of `features`, as the mapping reads them. We only use corners for this mapping.
pub(super) fn corners(features: &[ProgressableFeature<'_>]) -> Vec<Mappable> {
    features
        .iter()
        .filter_map(|f| match f.feature {
            Feature::Corner { convex, .. } => {
                Some((f.progress, feature_representative_point(f.feature), *convex))
            }
            Feature::Edge(_) => None,
        })
        .collect()
}

/// A measured corner as the mapping reads it: its progress, representative point and convexity.
pub(super) type Mappable = (f32, Point<f32>, bool);

/// Returns a mapping of the features between features1 and features2. The return is a list of pairs in which the first
/// element is the progress of a feature in features1 and the second element is the progress of the feature in
/// features2 that we mapped it to. The list is sorted by the first element. To do this:
/// 1) Compute the distance for all pairs of features in (features1 x features2),
/// 2) Sort ascending by by such distance
/// 3) Try to add them, from smallest distance to biggest, ensuring that: a) The features we are mapping haven't been
///    mapped yet. b) We are not adding a crossing in the mapping. Since the mapping is sorted by the first element of
///    each pair, this means that the second elements of each pair are monotonically increasing, except maybe one time
///    (Counting all pair of consecutive elements, and the last element to first element).
pub(super) fn do_mapping(features1: &[Mappable], features2: &[Mappable]) -> Vec<(f32, f32)> {
    let mut distance_vertex_list: Vec<(f32, usize, usize)> = features1
        .iter()
        .enumerate()
        .flat_map(|(i1, f1)| {
            features2.iter().enumerate().filter_map(move |(i2, f2)| {
                let d = feature_dist_squared(f1, f2);
                (d != f32::MAX).then_some((d, i1, i2))
            })
        })
        .collect();
    distance_vertex_list.sort_by(|a, b| a.0.total_cmp(&b.0));

    // Special cases.
    match distance_vertex_list.as_slice() {
        [] => IDENTITY_MAPPING.to_vec(),
        [(_, i1, i2)] => {
            let (f1, f2) = (features1[*i1].0, features2[*i2].0);
            vec![(f1, f2), ((f1 + 0.5) % 1., (f2 + 0.5) % 1.)]
        }
        list => {
            let mut helper = MappingHelper::default();
            for &(_, i1, i2) in list {
                helper.add_mapping((i1, features1[i1].0), (i2, features2[i2].0));
            }
            helper.mapping
        }
    }
}

const IDENTITY_MAPPING: [(f32, f32); 2] = [(0., 0.), (0.5, 0.5)];

#[derive(Default)]
struct MappingHelper {
    /// List of mappings from progress in the start shape to progress in the end shape. We keep this list sorted by
    /// the first element.
    mapping: Vec<(f32, f32)>,
    /// Which features in the start shape have we used and which in the end shape.
    used_f1: Vec<usize>,
    used_f2: Vec<usize>,
}

impl MappingHelper {
    /// Each feature as its index and progress.
    fn add_mapping(&mut self, (i1, p1): (usize, f32), (i2, p2): (usize, f32)) {
        // We don't want to map the same feature twice.
        if self.used_f1.contains(&i1) || self.used_f2.contains(&i2) {
            return;
        }

        // Ret is sorted, find where we need to insert this new mapping.
        let Err(insertion_index) = self.mapping.binary_search_by(|m| m.0.total_cmp(&p1)) else {
            return;
        };
        let n = self.mapping.len();

        // We can always add the first 1 element
        if n >= 1 {
            let (before1, before2) = self.mapping[(insertion_index + n - 1) % n];
            let (after1, after2) = self.mapping[insertion_index % n];

            // We don't want features that are way too close to each other, that will make the DoubleMapper unstable
            if progress_distance(p1, before1) < DISTANCE_EPSILON
                || progress_distance(p1, after1) < DISTANCE_EPSILON
                || progress_distance(p2, before2) < DISTANCE_EPSILON
                || progress_distance(p2, after2) < DISTANCE_EPSILON
            {
                return;
            }

            // When we have 2 or more elements, we need to ensure we are not adding extra crossings.
            if n > 1 && !progress_in_range(p2, before2, after2) {
                return;
            }
        }

        // All good, we can add the mapping.
        self.mapping.insert(insertion_index, (p1, p2));
        self.used_f1.push(i1);
        self.used_f2.push(i2);
    }
}

/// Returns distance along overall shape between two Features on the two different shapes. This information is used to
/// determine how to map features (and the curves that make up those features).
pub(super) fn feature_dist_squared(f1: &Mappable, f2: &Mappable) -> f32 {
    // TODO: We might want to enable concave-convex matching in some situations. If so, the approach below will not
    // work
    match f1.2 == f2.2 {
        true => {
            let d = f1.1 - f2.1;
            d.x * d.x + d.y * d.y
        }
        // Simple hack to force all features to map only to features of the same concavity, by returning an infinitely
        // large distance in that case
        false => f32::MAX,
    }
}

// TODO: b/378441547 - Move to explicit parameter / expose?
fn feature_representative_point(feature: &Feature) -> Point<f32> {
    let cubics = feature.cubics();
    let (first, last) = (cubics[0], cubics[cubics.len() - 1]);
    point(
        (first.points[0] + last.points[6]) / 2.,
        (first.points[1] + last.points[7]) / 2.,
    )
}
