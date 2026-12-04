// Ported from androidx/androidx compose/material3/material3/src/commonMain/kotlin/androidx/compose/material3/
// LoadingIndicator.kt and tokens/LoadingIndicatorTokens.kt @ 5086ec67fb0ed9263046241f1efff502af9cf5ba, with
// compose/animation/animation-core/src/commonMain/kotlin/androidx/compose/animation/core/SpringEstimation.kt's
// `estimateUnderDamped` (when the morph's spring ends: `FloatSpringSpec.getDurationNanos`). Copyright 2020 - 2024 The
// Android Open Source Project. Apache-2.0, see third_party/androidx/LICENSE.
//
// Changed: the indeterminate indicator's two coroutines (a spring every `MorphIntervalMillis`, a linear turn every
// `GlobalRotationDurationMillis`) are one pure function of the time since the loop began, so the spinner paints it as
// a GPUI paint animation; the spring is GPUI's analytic `SpringConfig::step`. Dropped: the composables, the
// `LruCache` (a spinner keeps the sequence it builds), custom polygon lists, `InfiniteAnimationPolicy` (reduced motion
// shows the first frame still, spinner.rs), the container shape (always round).

use std::time::Duration;

use gpui::{Point, SpringConfig, SpringState, point};

use crate::shapes::{
    Cubic, Morph, RoundedPolygon,
    material::{MaterialShape, rotate_z},
};

/// `LoadingIndicatorTokens`: the container's side and the active indicator's size inside it.
const CONTAINER_SIZE: f32 = 48.;
const ACTIVE_SIZE: f32 = 38.;

/// A percentage value of the LoadingIndicator's active indicator scale when rendered within the bounds of the
/// container size.
const ACTIVE_INDICATOR_SCALE: f32 = ACTIVE_SIZE / CONTAINER_SIZE;

const GLOBAL_ROTATION_DURATION_MILLIS: u64 = 4666;
const MORPH_INTERVAL_MILLIS: u64 = 650;
const FULL_ROTATION: f32 = 360.;
const QUARTER_ROTATION: f32 = FULL_ROTATION / 4.;

/// The sequence of shapes that the indeterminate LoadingIndicator will morph between when animating
/// (`IndeterminateIndicatorPolygons`).
const INDETERMINATE_INDICATOR_POLYGONS: [MaterialShape; 7] = [
    MaterialShape::SoftBurst,
    MaterialShape::Cookie9Sided,
    MaterialShape::Pentagon,
    MaterialShape::Pill,
    MaterialShape::Sunny,
    MaterialShape::Cookie4Sided,
    MaterialShape::Oval,
];

/// The indeterminate loop: it repeats once the shape sequence, the quarter turns (one per morph, four to a turn) and
/// the global turn all start over together: 7 × 4 morphs of 650 ms, 9100 turns of 4666 ms (about 11.8 hours).
pub(crate) const INDETERMINATE_PERIOD: Duration = Duration::from_millis(
    INDETERMINATE_INDICATOR_POLYGONS.len() as u64 * 4 * MORPH_INTERVAL_MILLIS * 2333,
);

/// `spring(dampingRatio = 0.6f, stiffness = 200f, visibilityThreshold = 0.1f)`. Note that we up the
/// visibilityThreshold here to 0.1, which is x10 than the default threshold, and ends the low-damping spring in a
/// shorter time.
const MORPH_DAMPING_RATIO: f64 = 0.6;
const MORPH_STIFFNESS: f64 = 200.;
const MORPH_VISIBILITY_THRESHOLD: f64 = 0.1;

/// A morph sequence and the scale its shapes are drawn at.
pub(crate) struct MorphSequence {
    pub(crate) morphs: Vec<Morph>,
    /// The shapes scale factor that will be applied to the morphed path as it's scaled into the available size.
    pub(crate) scale_factor: f32,
}

impl MorphSequence {
    /// The indeterminate indicator's seven shapes, the last morphing back to the first.
    pub(crate) fn indeterminate() -> Self {
        let polygons = INDETERMINATE_INDICATOR_POLYGONS.map(MaterialShape::polygon);
        Self::new(&polygons, true)
    }

    /// The determinate indicator's two shapes (`DeterminateIndicatorPolygons`). Rotating the circle gets us a
    /// smoother morphing to the soft-burst shapes, which is also being rotated at the same angle.
    pub(crate) fn determinate() -> Self {
        let circle = MaterialShape::Circle
            .polygon()
            .transformed(&rotate_z(360. / 20.));
        Self::new(&[circle, MaterialShape::SoftBurst.polygon()], false)
    }

    /// `buildMorphSequence` and the scale factor: a morph between each consecutive shape (each normalized), and,
    /// with `circular_sequence`, from the last shape to the first.
    fn new(polygons: &[RoundedPolygon], circular_sequence: bool) -> Self {
        let n = polygons.len();
        let morphs = (0..n)
            .filter(|i| i + 1 < n || circular_sequence)
            .map(|i| {
                Morph::new(
                    &polygons[i].normalized(),
                    &polygons[(i + 1) % n].normalized(),
                )
            })
            .collect();
        Self {
            morphs,
            scale_factor: calculate_scale_factor(polygons) * ACTIVE_INDICATOR_SCALE,
        }
    }
}

/// Calculates a scale factor that will be used when scaling the provided [RoundedPolygon]s into a specified sized
/// container.
///
/// Since the polygons may rotate, a simple [RoundedPolygon::calculate_bounds] is not enough to determine the size the
/// polygon will occupy as it rotates. Using the simple bounds calculation may result in a clipped shape. This compares
/// [RoundedPolygon::calculate_max_bounds] to [RoundedPolygon::calculate_bounds].
fn calculate_scale_factor(indicator_polygons: &[RoundedPolygon]) -> f32 {
    indicator_polygons
        .iter()
        .fold(1f32, |scale_factor, polygon| {
            let [l, t, r, b] = polygon.calculate_bounds();
            let [ml, mt, mr, mb] = polygon.calculate_max_bounds();
            let scale_x = (r - l) / (mr - ml);
            let scale_y = (b - t) / (mb - mt);
            // We use max(scaleX, scaleY) to handle cases like a pill-shape that can throw off the entire calculation.
            scale_factor.min(scale_x.max(scale_y))
        })
}

/// What a frame draws: the active morph, its progress and the rotation, in degrees clockwise.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct MorphFrame {
    pub(crate) morph: usize,
    pub(crate) progress: f32,
    pub(crate) rotation: f32,
}

/// The determinate indicator at `progress` (0..=1) over `morph_count` morphs: adjust the active morph index according
/// to the progress, and rotate counterclockwise.
pub(crate) fn determinate_frame(progress: f32, morph_count: usize) -> MorphFrame {
    debug_assert!(morph_count > 0, "a morph sequence holds at least one morph");
    let count = morph_count as f32;
    let active_morph_index = ((count * progress) as usize).min(morph_count - 1);
    // Prevents a zero when the progress is one and we are at the last shape morph.
    let adjusted_progress_value = match progress == 1. && active_morph_index == morph_count - 1 {
        true => 1.,
        false => (progress * count) % 1.,
    };
    MorphFrame {
        morph: active_morph_index,
        progress: adjusted_progress_value,
        rotation: -progress * 180.,
    }
}

/// The indeterminate indicator `elapsed` into its loop, over `morph_count` morphs. Every `MorphIntervalMillis` a
/// spring takes the morph from 0 to 1; once it ends (sooner), the next morph starts at 0 a quarter turn on, which
/// draws the same shape. It rotates clockwise: the morph's quarter turn, the quarter turns so far, the global turn.
pub(crate) fn indeterminate_frame(elapsed: Duration, morph_count: usize) -> MorphFrame {
    debug_assert!(morph_count > 0, "a morph sequence holds at least one morph");
    let interval = Duration::from_millis(MORPH_INTERVAL_MILLIS);
    let step = (elapsed.as_millis() / interval.as_millis()) as usize;
    let into_step = elapsed.saturating_sub(interval * step as u32);
    let progress = match into_step.as_secs_f64() < morph_settle_seconds() {
        true => {
            morph_spring()
                .step(SpringState::default(), 1., into_step.as_secs_f32())
                .position
        }
        false => 1.,
    };
    // morphRotationTargetAngle starts at a quarter turn and adds one as each morph ends.
    let morph_rotation_target_angle = ((step + 1) % 4) as f32 * QUARTER_ROTATION;
    let global = (elapsed.as_millis() % u128::from(GLOBAL_ROTATION_DURATION_MILLIS)) as f32
        / GLOBAL_ROTATION_DURATION_MILLIS as f32
        * FULL_ROTATION;
    MorphFrame {
        morph: step % morph_count,
        progress,
        rotation: progress * 90. + morph_rotation_target_angle + global,
    }
}

/// The morph spring's damping coefficient at mass 1: `2ζ√k`.
fn morph_damping() -> f64 {
    2. * MORPH_DAMPING_RATIO * MORPH_STIFFNESS.sqrt()
}

/// The morph's spring as GPUI's physical spring (mass 1).
fn morph_spring() -> SpringConfig {
    SpringConfig::new(MORPH_STIFFNESS as f32, morph_damping() as f32, 1.)
}

/// When Compose ends the spring from 0 to 1 and snaps it to 1: `estimateAnimationDurationSeconds` with the initial
/// displacement and velocity over the visibility threshold and a delta of 1. The spring is under-damped, so this is
/// `estimateUnderDamped`: the envelope of x(t) = c*e^(r*t)*cos(...) falling to delta.
fn morph_settle_seconds() -> f64 {
    let damping_coefficient = morph_damping();
    // Compute the roots of the polynomial [a]x^2+[b]x+[c]=0, here complex.
    let partial_root = damping_coefficient * damping_coefficient - 4.0 * MORPH_STIFFNESS;
    let first_root_real = -damping_coefficient * 0.5;
    let first_root_imaginary = partial_root.abs().sqrt() * 0.5;
    let (p0, v0, delta) = ((0. - 1.) / MORPH_VISIBILITY_THRESHOLD, 0., 1.);
    let r = first_root_real;
    let c1 = p0;
    let c2 = (v0 - r * c1) / first_root_imaginary;
    let c = (c1 * c1 + c2 * c2).sqrt();
    (delta / c).ln() / r
}

/// `processPath` and the rotation: the normalized morph's cubics scaled to `side × scale_factor`, centred on `centre`
/// (by their control points' bounds, as a path's bounds are), then turned `rotation` degrees clockwise about it.
pub(crate) fn place(
    cubics: &[Cubic],
    side: f32,
    scale_factor: f32,
    rotation: f32,
    centre: Point<f32>,
) -> Vec<Cubic> {
    let scale = side * scale_factor;
    let [l, t, r, b] = cubics.iter().fold(
        [f32::MAX, f32::MAX, f32::MIN, f32::MIN],
        |[l, t, r, b], cubic| {
            let [cl, ct, cr, cb] = cubic.calculate_bounds();
            [l.min(cl), t.min(ct), r.max(cr), b.max(cb)]
        },
    );
    let path_centre = point((l + r) / 2., (t + b) / 2.) * scale;
    let turn = rotate_z(rotation);
    cubics
        .iter()
        .map(|cubic| cubic.transformed(&|p| turn(p * scale - path_centre) + centre))
        .collect()
}
