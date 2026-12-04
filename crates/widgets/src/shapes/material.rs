// Ported from androidx/androidx compose/material3/material3/src/commonMain/kotlin/androidx/compose/material3/
// MaterialShapes.kt and internal/ShapeUtil.kt (`RoundedPolygon.transformed(Matrix)`) @
// 5086ec67fb0ed9263046241f1efff502af9cf5ba. Copyright 2024 The Android Open Source Project. Apache-2.0, see
// third_party/androidx/LICENSE.
//
// Changed: the shapes the loading indicator morphs through are one enum, their `customPolygon` points one table row
// each; a Compose `Matrix` is the point function it maps with. Dropped: the other 27 shapes, the lazy caches (a
// spinner keeps the morphs it builds, spinner.rs), `toPath` and `toShape` (spinner.rs paints the cubics).

use std::f32::consts::PI;

use gpui::{Point, point};

use super::{CornerRounding, RoundedPolygon, get_distance};

/// The Material shapes the loading indicator uses (`MaterialShapes.Circle`, …). Each is normalized: inside the
/// (0, 0) -> (1, 1) square.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum MaterialShape {
    /// A circle shape.
    Circle,
    /// An oval shape.
    Oval,
    /// A pill shape.
    Pill,
    /// A pentagon shape.
    Pentagon,
    /// A sunny shape.
    Sunny,
    /// A 4-sided cookie shape.
    Cookie4Sided,
    /// A 9-sided cookie shape.
    Cookie9Sided,
    /// A soft-burst shape.
    SoftBurst,
}

/// A `customPolygon`'s points, each with its rounding radius (`PointNRound`), the repetitions and whether each repeat
/// is mirrored.
struct Custom {
    points: &'static [(f32, f32, f32)],
    reps: usize,
    mirroring: bool,
}

/// `pill()`.
const PILL: Custom = Custom {
    points: &[
        (0.961, 0.039, 0.426),
        (1.001, 0.428, 0.),
        (1.000, 0.609, 1.000),
    ],
    reps: 2,
    mirroring: true,
};
/// `pentagon()`.
const PENTAGON: Custom = Custom {
    points: &[
        (0.500, -0.009, 0.172),
        (1.030, 0.365, 0.164),
        (0.828, 0.970, 0.169),
    ],
    reps: 1,
    mirroring: true,
};
/// `cookie4()`.
const COOKIE4: Custom = Custom {
    points: &[(1.237, 1.236, 0.258), (0.500, 0.918, 0.233)],
    reps: 4,
    mirroring: false,
};
/// `softBurst()`.
const SOFT_BURST: Custom = Custom {
    points: &[(0.193, 0.277, 0.053), (0.176, 0.055, 0.053)],
    reps: 10,
    mirroring: false,
};

impl MaterialShape {
    /// The normalized polygon (`MaterialShapes.<Shape>`: `<shape>().normalized()`). Add a shape with a variant and
    /// its row here.
    pub(crate) fn polygon(self) -> RoundedPolygon {
        let origin = point(0., 0.);
        let shape = match self {
            MaterialShape::Circle => RoundedPolygon::circle(10, 1., origin),
            MaterialShape::Oval => RoundedPolygon::circle(8, 1., origin)
                .transformed(&scale(1., 0.64))
                .transformed(&rotate_z(-45.)),
            MaterialShape::Pill => custom_polygon(&PILL),
            MaterialShape::Pentagon => custom_polygon(&PENTAGON),
            MaterialShape::Sunny => RoundedPolygon::star(8, 1., 0.8, CornerRounding::new(0.15)),
            MaterialShape::Cookie4Sided => custom_polygon(&COOKIE4),
            MaterialShape::Cookie9Sided => {
                RoundedPolygon::star(9, 1., 0.8, CornerRounding::new(0.5))
                    .transformed(&rotate_z(-90.))
            }
            MaterialShape::SoftBurst => custom_polygon(&SOFT_BURST),
        };
        shape.normalized()
    }
}

/// Compose's `Matrix().apply { rotateZ(degrees) }`, as the point function `Matrix.map` applies.
pub(crate) fn rotate_z(degrees: f32) -> impl Fn(Point<f32>) -> Point<f32> {
    let r = f64::from(degrees).to_radians();
    let (s, c) = (r.sin() as f32, r.cos() as f32);
    move |p| point(c * p.x - s * p.y, s * p.x + c * p.y)
}

/// Compose's `Matrix().apply { scale(x, y) }`.
fn scale(x: f32, y: f32) -> impl Fn(Point<f32>) -> Point<f32> {
    move |p| point(p.x * x, p.y * y)
}

fn to_radians(degrees: f32) -> f32 {
    degrees / 360. * 2. * PI
}

fn angle_degrees(p: Point<f32>) -> f32 {
    p.y.atan2(p.x) * 180. / PI
}

fn rotate_degrees(p: Point<f32>, angle: f32, center: Point<f32>) -> Point<f32> {
    let a = to_radians(angle);
    let off = p - center;
    point(
        off.x * a.cos() - off.y * a.sin(),
        off.x * a.sin() + off.y * a.cos(),
    ) + center
}

/// `doRepeat`: the points repeated `reps` times around `center`, each repeat mirrored when asked.
fn do_repeat(custom: &Custom, center: Point<f32>) -> Vec<(Point<f32>, f32)> {
    let points: Vec<(Point<f32>, f32)> = custom
        .points
        .iter()
        .map(|&(x, y, r)| (point(x, y), r))
        .collect();
    let np = points.len();
    match custom.mirroring {
        true => {
            let angles: Vec<f32> = points
                .iter()
                .map(|(o, _)| angle_degrees(*o - center))
                .collect();
            let distances: Vec<f32> = points
                .iter()
                .map(|(o, _)| get_distance(*o - center))
                .collect();
            let actual_reps = custom.reps * 2;
            let section_angle = 360. / actual_reps as f32;
            (0..actual_reps)
                .flat_map(|it| (0..np).map(move |index| (it, index)))
                .filter_map(|(it, index)| {
                    let even = it % 2 == 0;
                    let i = if even { index } else { np - 1 - index };
                    (i > 0 || even).then(|| {
                        let a = to_radians(
                            section_angle * it as f32
                                + if even {
                                    angles[i]
                                } else {
                                    section_angle - angles[i] + 2. * angles[0]
                                },
                        );
                        (point(a.cos(), a.sin()) * distances[i] + center, points[i].1)
                    })
                })
                .collect()
        }
        false => (0..np * custom.reps)
            .map(|it| {
                let (o, r) = points[it % np];
                let angle = (it / np) as f32 * 360. / custom.reps as f32;
                (rotate_degrees(o, angle, center), r)
            })
            .collect(),
    }
}

/// `customPolygon`, around the centre (0.5, 0.5).
fn custom_polygon(custom: &Custom) -> RoundedPolygon {
    let center = point(0.5, 0.5);
    let (vertices, roundings): (Vec<Point<f32>>, Vec<CornerRounding>) = do_repeat(custom, center)
        .into_iter()
        .map(|(p, r)| (p, CornerRounding::new(r)))
        .unzip();
    RoundedPolygon::from_vertices(
        &vertices,
        CornerRounding::UNROUNDED,
        Some(&roundings),
        Some(center),
    )
}
