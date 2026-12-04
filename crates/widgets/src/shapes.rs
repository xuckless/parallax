// Ported from androidx/androidx graphics/graphics-shapes/src/commonMain/kotlin/androidx/graphics/shapes/Utils.kt and
// Point.kt @ 5086ec67fb0ed9263046241f1efff502af9cf5ba. Copyright 2022 - 2023 The Android Open Source Project.
// Apache-2.0, see third_party/androidx/LICENSE.
//
// Changed: `Point` is GPUI's `Point<f32>` (its `+`, `-`, `* f32`, `/ f32`), the Kotlin extension functions free
// functions on it. Dropped: `debugLog` and `DEBUG`, `Point.rem`, `Point.copy`, `findMinimum` and `collinearIsh` (no
// shape here uses them), `getDistanceSquared` (only `distanceSquared` is used).

//! Rounded polygons and morphs between them: androidx's graphics-shapes, the part Material 3's loading indicator
//! needs ([`material`] holds its shapes). Pure geometry, no GPUI types but `Point<f32>`. See
//! docs/widgets-loading.md.

mod cubic;
mod mapping;
pub(crate) mod material;
mod measure;
mod morph;
mod polygon;

pub(crate) use cubic::Cubic;
pub(crate) use morph::Morph;
pub(crate) use polygon::{CornerRounding, RoundedPolygon};

use gpui::{Point, point};

/// These epsilon values are used internally to determine when two points are the same, within some reasonable
/// roundoff error. The distance epsilon is smaller, with the intention that the roundoff should not be larger than a
/// pixel on any reasonable sized display.
const DISTANCE_EPSILON: f32 = 1e-4;
const ANGLE_EPSILON: f32 = 1e-6;

fn distance(x: f32, y: f32) -> f32 {
    (x * x + y * y).sqrt()
}

fn distance_squared(x: f32, y: f32) -> f32 {
    x * x + y * y
}

/// Returns unit vector representing the direction to this point from (0, 0). androidx requires a distance above
/// zero; a zero vector gives NaNs here, as Kotlin's division would.
fn direction_vector(x: f32, y: f32) -> Point<f32> {
    let d = distance(x, y);
    point(x / d, y / d)
}

fn radial_to_cartesian(radius: f32, angle_radians: f32, center: Point<f32>) -> Point<f32> {
    point(angle_radians.cos(), angle_radians.sin()) * radius + center
}

fn rotate90(p: Point<f32>) -> Point<f32> {
    point(-p.y, p.x)
}

/// The magnitude of the Point, which is the distance of this point from (0, 0).
fn get_distance(p: Point<f32>) -> f32 {
    distance(p.x, p.y)
}

fn dot_product(p: Point<f32>, other: Point<f32>) -> f32 {
    p.x * other.x + p.y * other.y
}

/// Compute the Z coordinate of the cross product of two vectors, to check if the second vector is going clockwise
/// ( > 0 ) or counterclockwise (< 0) compared with the first one. It could also be 0, if the vectors are co-linear.
fn clockwise(p: Point<f32>, other: Point<f32>) -> bool {
    p.x * other.y - p.y * other.x > 0.
}

/// Returns unit vector representing the direction to this point from (0, 0)
fn get_direction(p: Point<f32>) -> Point<f32> {
    p / get_distance(p)
}

/// Linearly interpolate between [start] and [stop] with [fraction] fraction between them.
fn interpolate(start: f32, stop: f32, fraction: f32) -> f32 {
    (1. - fraction) * start + fraction * stop
}

/// Linearly interpolate between two Points. The interpolation can be extrapolated beyond 0.0 and 1.0.
fn interpolate_point(start: Point<f32>, stop: Point<f32>, fraction: f32) -> Point<f32> {
    point(
        interpolate(start.x, stop.x, fraction),
        interpolate(start.y, stop.y, fraction),
    )
}

/// Similar to num % mod, but ensures the result is always positive. For example: 4 % 3 = positiveModulo(4, 3) = 1,
/// but: -4 % 3 = -1 positiveModulo(-4, 3) = 2
fn positive_modulo(num: f32, modulus: f32) -> f32 {
    (num % modulus + modulus) % modulus
}

/// Approximates whether corner at this vertex is concave or convex, based on the relationship of the
/// prev->curr/curr->next vectors.
fn convex(previous: Point<f32>, current: Point<f32>, next: Point<f32>) -> bool {
    // TODO: b/369320447 - This is a fast, but not reliable calculation.
    clockwise(current - previous, next - current)
}

#[cfg(test)]
mod tests;
