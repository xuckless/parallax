// Ported from androidx/androidx graphics/graphics-shapes/src/commonTest/kotlin/androidx/graphics/shapes/{CubicTest,
// FloatMappingTest,PolygonMeasureTest,FeatureMappingTest,ShapesTest,PolygonTest,RoundedPolygonTest,MorphTest}.kt @
// 5086ec67fb0ed9263046241f1efff502af9cf5ba. Copyright 2022 - 2024 The Android Open Source Project. Apache-2.0, see
// third_party/androidx/LICENSE.

//! androidx's graphics-shapes tests, one row per case (named after the source test), plus the Material shapes' rows.

use gpui::{Point, point};

use super::{
    CornerRounding, Cubic, Morph, RoundedPolygon, get_distance,
    mapping::{DoubleMapper, corners, do_mapping, feature_dist_squared},
    material::MaterialShape,
    measure::{MeasuredPolygon, measure_cubic, measure_polygon},
    polygon::Feature,
};

/// TestUtils.kt's `Epsilon`.
const EPSILON: f32 = 1e-4;

fn equalish(expected: f32, actual: f32, epsilon: f32) -> bool {
    (expected - actual).abs() < epsilon
}

fn points_equalish(p0: Point<f32>, p1: Point<f32>) -> bool {
    equalish(p0.x, p1.x, EPSILON) && equalish(p0.y, p1.y, EPSILON)
}

fn cubics_equalish(c0: &Cubic, c1: &Cubic) -> bool {
    (0..8).all(|i| equalish(c0.points[i], c1.points[i], EPSILON))
}

/// `assertInBounds`: every anchor and control of `cubics` within `min..=max` (plus epsilon).
fn in_bounds(cubics: &[Cubic], min: Point<f32>, max: Point<f32>) -> bool {
    cubics.iter().all(|c| {
        c.points.chunks(2).all(|p| {
            p[0] >= min.x - EPSILON
                && p[1] >= min.y - EPSILON
                && p[0] <= max.x + EPSILON
                && p[1] <= max.y + EPSILON
        })
    })
}

fn between(end0: Point<f32>, end1: Point<f32>, actual: Point<f32>) -> bool {
    end0.x.min(end1.x) <= actual.x
        && end0.y.min(end1.y) <= actual.y
        && end0.x.max(end1.x) >= actual.x
        && end0.y.max(end1.y) >= actual.y
}

fn unrounded(points: &[Point<f32>]) -> RoundedPolygon {
    RoundedPolygon::from_vertices(points, CornerRounding::UNROUNDED, None, None)
}

fn regular(sides: usize, radius: f32, rounding: f32) -> RoundedPolygon {
    RoundedPolygon::regular(sides, radius, point(0., 0.), CornerRounding::new(rounding))
}

/// CubicTest: these points create a roughly circular arc in the upper-right quadrant around (0,0).
#[test]
fn cubic_test() {
    let (p0, p1, p2, p3) = (point(1., 0.), point(1., 0.5), point(0.5, 1.), point(0., 1.));
    let cubic = Cubic::from_points(p0, p1, p2, p3);
    let arc = Cubic::circular_arc(0., 0., p0.x, p0.y, p3.x, p3.y);
    let reverse = cubic.reverse();
    let line = Cubic::straight_line(p0.x, p0.y, p3.x, p3.y);
    let (split0, split1) = cubic.split(0.5);
    // (name, expected, actual)
    let equal_rows = [
        ("constructionTest anchor0", p0, cubic.anchor0()),
        ("constructionTest control0", p1, cubic.control0()),
        ("constructionTest control1", p2, cubic.control1()),
        ("constructionTest anchor1", p3, cubic.anchor1()),
        ("circularArcTest anchor0", p0, arc.anchor0()),
        ("circularArcTest anchor1", p3, arc.anchor1()),
        ("reverseTest anchor0", p3, reverse.anchor0()),
        ("reverseTest control0", p2, reverse.control0()),
        ("reverseTest control1", p1, reverse.control1()),
        ("reverseTest anchor1", p0, reverse.anchor1()),
        ("straightLineTest anchor0", p0, line.anchor0()),
        ("straightLineTest anchor1", p3, line.anchor1()),
        ("splitTest start", cubic.anchor0(), split0.anchor0()),
        ("splitTest end", cubic.anchor1(), split1.anchor1()),
        (
            "pointOnCurveTest straight line halfway",
            point(p0.x + 0.5 * (p3.x - p0.x), p0.y + 0.5 * (p3.y - p0.y)),
            line.point_on_curve(0.5),
        ),
        (
            "transformTest translated anchor0",
            p0 + point(200., 300.),
            cubic.transformed(&|p| p + point(200., 300.)).anchor0(),
        ),
        (
            "transformTest translated control1",
            p2 + point(200., 300.),
            cubic.transformed(&|p| p + point(200., 300.)).control1(),
        ),
    ];
    for (name, expected, actual) in equal_rows {
        assert!(
            points_equalish(expected, actual),
            "{name}: {expected:?} vs {actual:?}"
        );
    }
    // (name, one end, the other, a point between them)
    let between_rows = [
        ("straightLineTest control0", p0, p3, line.control0()),
        ("straightLineTest control1", p0, p3, line.control1()),
        ("splitTest split0 end", p0, p3, split0.anchor1()),
        ("splitTest split1 start", p0, p3, split1.anchor0()),
        (
            "pointOnCurveTest halfway",
            p0,
            p3,
            cubic.point_on_curve(0.5),
        ),
    ];
    for (name, end0, end1, actual) in between_rows {
        assert!(between(end0, end1, actual), "{name}: {actual:?}");
    }
    assert!(
        Cubic::straight_line(10., 10., 10., 10.).zero_length(),
        "emptyCubicHasZeroLength"
    );
}

/// FloatMappingTest: (name, mappings, the function they make). Every 1/10000 of the source maps to its target and
/// back.
#[test]
fn float_mapping_test() {
    /// (name, mappings, the function they make)
    type Row = (&'static str, &'static [(f32, f32)], fn(f32) -> f32);
    let rows: [Row; 6] = [
        ("identityMappingTest", &[(0., 0.), (0.5, 0.5)], |x| x),
        // Map the first half of the start source to the first quarter of the target.
        ("simpleMappingTest", &[(0., 0.), (0.5, 0.25)], |x| {
            match x < 0.5 {
                true => x / 2.,
                false => (3. * x - 1.) / 2.,
            }
        }),
        // mapping applies a "+ 0.5f"
        ("targetWrapsTest", &[(0., 0.5), (0.1, 0.6)], |x| {
            (x + 0.5) % 1.
        }),
        // Values on the source wrap (this is still the "+ 0.5f" function)
        ("sourceWrapsTest", &[(0.5, 0.), (0.1, 0.6)], |x| {
            (x + 0.5) % 1.
        }),
        // Just the identity function
        (
            "bothWrapTest",
            &[(0.5, 0.5), (0.75, 0.75), (0.1, 0.1), (0.49, 0.49)],
            |x| x,
        ),
        (
            "multiplePointTest",
            &[(0.4, 0.2), (0.5, 0.22), (0., 0.8)],
            |x| {
                if x < 0.4 {
                    (0.8 + x) % 1.
                } else if x < 0.5 {
                    0.2 + (x - 0.4) / 5.
                } else {
                    // maps a change of 0.5 in the source to a change 0.58 in the target, hence the 1.16
                    0.22 + (x - 0.5) * 1.16
                }
            },
        ),
    ];
    for (name, mappings, expected) in rows {
        let mapper = DoubleMapper::new(mappings);
        for i in 0..10000 {
            let source = i as f32 / 10000.;
            let target = expected(source);
            assert!(
                equalish(target, mapper.map(source), EPSILON),
                "{name}: map({source})"
            );
            assert!(
                equalish(source, mapper.map_back(target), EPSILON),
                "{name}: mapBack({target})"
            );
        }
    }
}

/// `irregularPolygonMeasure`: the measured cubics run from 0 to 1 without gaps, and every feature's progress is in
/// 0..1.
fn check_measure(name: &str, polygon: &RoundedPolygon) -> MeasuredPolygon {
    let (measured, features) = measure_polygon(polygon);
    let cubics = &measured.cubics;
    assert_eq!(cubics[0].start_outline_progress, 0., "{name}: starts at 0");
    assert_eq!(
        cubics[cubics.len() - 1].end_outline_progress,
        1.,
        "{name}: ends at 1"
    );
    for pair in cubics.windows(2) {
        assert_eq!(
            pair[0].end_outline_progress, pair[1].start_outline_progress,
            "{name}: contiguous"
        );
    }
    for c in cubics {
        assert!(
            c.end_outline_progress >= c.start_outline_progress,
            "{name}: ordered"
        );
    }
    for f in &features {
        assert!(
            (0. ..1.).contains(&f.progress),
            "{name}: feature progress {}",
            f.progress
        );
    }
    measured
}

/// PolygonMeasureTest: sharp regular polygons measure to equal sides; rounded and irregular ones measure without
/// gaps; a circle's length is within 1.5 %; the hour glass's diagonals count.
#[test]
fn polygon_measure_test() {
    for (name, sides) in [
        ("measureSharpTriangle", 3),
        ("measureSharpPentagon", 5),
        ("measureSharpOctagon", 8),
        ("measureSharpDodecagon", 12),
        ("measureSharpIcosagon", 20),
    ] {
        let measured = check_measure(name, &regular(sides, 1., 0.));
        assert_eq!(measured.cubics.len(), sides, "{name}");
        for (index, c) in measured.cubics.iter().enumerate() {
            assert!(
                equalish(
                    index as f32 / sides as f32,
                    c.start_outline_progress,
                    EPSILON
                ),
                "{name}: cubic {index}"
            );
        }
    }
    let rounded = |radius, smoothing| CornerRounding { radius, smoothing };
    let irregular = [
        ("measureSlightlyRoundedHexagon", regular(6, 1., 0.15)),
        ("measureMediumRoundedHexagon", regular(6, 1., 0.5)),
        ("measureMaximumRoundedHexagon", regular(6, 1., 1.)),
        (
            "irregularTriangleAngleMeasure",
            RoundedPolygon::from_vertices(
                &[
                    point(0., -1.),
                    point(1., 1.),
                    point(0., 0.5),
                    point(-1., 1.),
                ],
                CornerRounding::UNROUNDED,
                Some(&[
                    rounded(0.2, 0.5),
                    rounded(0.2, 0.5),
                    rounded(0.4, 0.),
                    rounded(0.2, 0.5),
                ]),
                None,
            ),
        ),
        (
            "quarterAngleMeasure",
            RoundedPolygon::from_vertices(
                &[
                    point(-1., -1.),
                    point(1., -1.),
                    point(1., 1.),
                    point(-1., 1.),
                ],
                CornerRounding::UNROUNDED,
                Some(&[
                    CornerRounding::UNROUNDED,
                    CornerRounding::UNROUNDED,
                    rounded(0.5, 0.5),
                    CornerRounding::UNROUNDED,
                ]),
                None,
            ),
        ),
    ];
    for (name, polygon) in &irregular {
        check_measure(name, polygon);
    }

    // measureCircle: As the length measurer approximates arcs by linear segments, this test validates if the chosen
    // segment count approximates the arc length up to an error of 1.5% from the true length
    let circle = RoundedPolygon::circle(4, 1., point(0., 0.));
    let length: f32 = circle.cubics.iter().map(measure_cubic).sum();
    let expected = std::f32::consts::TAU;
    assert!(
        (length - expected).abs() <= 0.015 * expected,
        "measureCircle: {length}"
    );

    // hourGlassMeasure: Regression test: Legacy measurer (AngleMeasurer) would skip the diagonal sides as they are 0
    // degrees from the center.
    let glass = unrounded(&[
        // lower glass
        point(0., 0.),
        point(1., 1.),
        point(-1., 1.),
        // upper glass
        point(0., 0.),
        point(-1., -1.),
        point(1., -1.),
    ]);
    let diagonal = 2f32.sqrt();
    let total = 4. * diagonal + 2. * 2.;
    let measured = check_measure("hourGlassMeasure", &glass);
    let expected = [diagonal, 2., diagonal, diagonal, 2., diagonal].map(|side| side / total);
    assert_eq!(measured.cubics.len(), expected.len(), "hourGlassMeasure");
    for (c, side) in measured.cubics.iter().zip(expected) {
        assert!(
            equalish(
                side,
                c.end_outline_progress - c.start_outline_progress,
                EPSILON
            ),
            "hourGlassMeasure"
        );
    }
}

/// FeatureMappingTest's `verifyMapping`: the squared distances between the features `p1` and `p2` map, largest first.
fn mapped_distances(p1: &RoundedPolygon, p2: &RoundedPolygon) -> Vec<f32> {
    let (f1, f2) = (
        corners(&measure_polygon(p1).1),
        corners(&measure_polygon(p2).1),
    );
    let mut distances: Vec<f32> = do_mapping(&f1, &f2)
        .iter()
        .filter_map(|&(progress1, progress2)| {
            let feature1 = f1.iter().find(|f| f.0 == progress1)?;
            let feature2 = f2.iter().find(|f| f.0 == progress2)?;
            Some(feature_dist_squared(feature1, feature2))
        })
        .collect();
    distances.sort_by(|a, b| b.total_cmp(a));
    distances
}

#[test]
fn feature_mapping_test() {
    let (triangle_with_roundings, triangle, square) =
        (regular(3, 1., 0.2), regular(3, 1., 0.), regular(4, 1., 0.));

    let distances = mapped_distances(&triangle_with_roundings, &triangle);
    assert!(
        distances.iter().all(|d| *d < 0.1),
        "featureMappingTriangles: {distances:?}"
    );

    // We have one exact match (both have points at 0 degrees), and 2 close ones
    for (name, p1, p2) in [
        ("featureMappingTriangleToSquare", &triangle, &square),
        ("featureMappingSquareToTriangle", &square, &triangle),
    ] {
        let distances = mapped_distances(p1, p2);
        assert_eq!(distances.len(), 3, "{name}");
        assert!(
            equalish(distances[0], distances[1], EPSILON),
            "{name}: {distances:?}"
        );
        assert!(distances[0] < 0.3, "{name}: {distances:?}");
        assert!(distances[2] < 1e-6, "{name}: {distances:?}");
    }
}

/// ShapesTest: a circle's curves stay on its radius (leniently: it is a cubic approximation), an unrounded star's
/// anchors lie on one of its radii, a rounded star stays in its bounds.
#[test]
fn shapes_test() {
    let origin = point(0., 0.);
    // circleTest: (name, circle, radius, center)
    let circles = [
        ("circle", RoundedPolygon::circle(8, 1., origin), 1., origin),
        (
            "simpleCircle",
            RoundedPolygon::circle(3, 1., origin),
            1.,
            origin,
        ),
        (
            "complexCircle",
            RoundedPolygon::circle(20, 1., origin),
            1.,
            origin,
        ),
        (
            "bigCircle",
            RoundedPolygon::circle(8, 3., origin),
            3.,
            origin,
        ),
        (
            "offsetCircle",
            RoundedPolygon::circle(8, 1., point(1., 2.)),
            1.,
            point(1., 2.),
        ),
    ];
    for (name, circle, radius, center) in &circles {
        for cubic in &circle.cubics {
            for step in 0..=10 {
                let d = get_distance(cubic.point_on_curve(step as f32 / 10.) - *center);
                assert!(equalish(*radius, d, 0.01), "circleTest {name}: {d}");
            }
        }
    }
    // starTest: (name, star, radius, inner radius)
    let stars = [
        (
            "star",
            RoundedPolygon::star(4, 1., 0.5, CornerRounding::UNROUNDED),
            1.,
            0.5,
        ),
        (
            "star radius 4",
            RoundedPolygon::star(4, 4., 2., CornerRounding::UNROUNDED),
            4.,
            2.,
        ),
    ];
    for (name, star, radius, inner) in &stars {
        for cubic in &star.cubics {
            for p in [cubic.anchor0(), cubic.anchor1()] {
                let d = get_distance(p);
                assert!(
                    equalish(*radius, d, 0.01) || equalish(*inner, d, 0.01),
                    "starTest {name}: {d}"
                );
            }
        }
    }
    let star = RoundedPolygon::star(4, 1., 0.5, CornerRounding::new(0.1));
    assert!(
        in_bounds(&star.cubics, point(-1., -1.), point(1., 1.)),
        "roundedStarTest"
    );
}

/// PolygonTest and RoundedPolygonTest: construction bounds, bounds, centres, transforms, features, empty polygons and
/// sides, and how rounding shares a side's space.
#[test]
fn polygon_test() {
    let square = regular(4, 1., 0.);
    // constructionTest: (name, polygon, min, max)
    let rows = [
        ("square", square.clone(), point(-1., -1.), point(1., 1.)),
        (
            "doubleSquare",
            regular(4, 2., 0.),
            point(-2., -2.),
            point(2., 2.),
        ),
        (
            "offsetSquare",
            RoundedPolygon::regular(4, 1., point(1., 2.), CornerRounding::UNROUNDED),
            point(0., 1.),
            point(2., 3.),
        ),
        (
            "squareRounded",
            regular(4, 1., 0.2),
            point(-1., -1.),
            point(1., 1.),
        ),
        (
            "manualSquare",
            unrounded(&[point(1., 0.), point(0., 1.), point(-1., 0.), point(0., -1.)]),
            point(-1., -1.),
            point(1., 1.),
        ),
    ];
    for (name, polygon, min, max) in &rows {
        assert!(
            in_bounds(&polygon.cubics, *min, *max),
            "constructionTest {name}"
        );
    }

    // boundsTest
    let bounds = square.calculate_bounds();
    for (side, expected) in bounds.iter().zip([-1., -1., 1., 1.]) {
        assert!(equalish(expected, *side, EPSILON), "boundsTest: {bounds:?}");
    }
    let pentagon = regular(5, 1., 0.);
    let (bounds, max_bounds) = (pentagon.calculate_bounds(), pentagon.calculate_max_bounds());
    assert!(
        max_bounds[2] - max_bounds[0] > bounds[2] - bounds[0],
        "boundsTest max bounds"
    );

    // centerTest, computeCenterTest
    assert!(points_equalish(point(0., 0.), square.center), "centerTest");
    let computed = unrounded(&[point(0., 0.), point(1., 0.), point(0., 1.), point(1., 1.)]);
    assert!(
        points_equalish(point(0.5, 0.5), computed.center),
        "computeCenterTest"
    );

    // transformTest: translating the shape translates every point
    let translated = square.transformed(&|p| p + point(1., 2.));
    assert_eq!(
        translated.cubics.len(),
        square.cubics.len(),
        "transformTest"
    );
    for (c, t) in square.cubics.iter().zip(&translated.cubics) {
        assert!(
            cubics_equalish(&c.transformed(&|p| p + point(1., 2.)), t),
            "transformTest"
        );
    }

    // featuresTest: the polygon's cubics are its features' nonzero cubics
    let nonzero: Vec<Cubic> = square
        .features
        .iter()
        .flat_map(Feature::cubics)
        .filter(|c| !c.zero_length())
        .copied()
        .collect();
    assert_eq!(nonzero.len(), square.cubics.len(), "featuresTest");
    for (a, b) in nonzero.iter().zip(&square.cubics) {
        assert!(cubics_equalish(a, b), "featuresTest");
    }

    // emptyPolygonTest
    let empty = regular(6, 0., 0.1);
    assert_eq!(empty.cubics.len(), 1, "emptyPolygonTest");
    let still_empty = empty.transformed(&|p| point(p.x * 10., p.y * 20.));
    assert_eq!(still_empty.cubics.len(), 1, "emptyPolygonTest scaled");
    assert!(
        still_empty.cubics[0].zero_length(),
        "emptyPolygonTest scaled"
    );

    // emptySideTest: a triangle with one point repeated is the triangle
    let poly1 = unrounded(&[point(0., 0.), point(1., 0.), point(1., 0.), point(0., 1.)]);
    let poly2 = unrounded(&[point(0., 0.), point(1., 0.), point(0., 1.)]);
    assert_eq!(poly1.cubics.len(), poly2.cubics.len(), "emptySideTest");
    for (a, b) in poly1.cubics.iter().zip(&poly2.cubics) {
        assert!(cubics_equalish(a, b), "emptySideTest");
    }

    // roundingSpaceUsageTest: Since there is not enough room in the p0 -> p1 side even for the roundings, we shouldn't
    // take smoothing into account, so the corners should end in the middle point.
    let polygon = RoundedPolygon::from_vertices(
        &[point(0., 0.), point(1., 0.), point(0.5, 1.)],
        CornerRounding::UNROUNDED,
        Some(&[
            CornerRounding::new(1.),
            CornerRounding {
                radius: 1.,
                smoothing: 1.,
            },
            CornerRounding::UNROUNDED,
        ]),
        None,
    );
    let lower_edge: Vec<&[Cubic]> = polygon
        .features
        .iter()
        .filter(|f| matches!(f, Feature::Edge(_)))
        .map(Feature::cubics)
        .collect();
    assert_eq!(lower_edge[0].len(), 1, "roundingSpaceUsageTest");
    for end in [lower_edge[0][0].anchor0(), lower_edge[0][0].anchor1()] {
        assert!(
            points_equalish(point(0.5, 0.), end),
            "roundingSpaceUsageTest: {end:?}"
        );
    }
}

/// RoundedPolygonTest's uneven smoothing tests: on a 5 × 1 rectangle, vertex 0 (top left, radius 0.4, smoothing from 0
/// to 1 in twentieths) and vertex 3 (bottom left) compete for the left side. Rows: (name, vertex 3's rounding, the
/// expected cut from vertex 0 along the top, from vertex 0 down the left and from vertex 3 up the left at a smoothing).
#[test]
fn uneven_smoothing_test() {
    let rounding = |radius, smoothing| CornerRounding { radius, smoothing };
    type Expected = fn(f32) -> (f32, f32, f32);
    let rows: [(&str, CornerRounding, Expected); 3] = [
        // Vertex 3 has the default 0.5 radius, 0 smoothing.
        ("unevenSmoothingTest", rounding(0.5, 0.), |smooth| {
            (0.4 * (1. + smooth), (0.4 * (1. + smooth)).min(0.5), 0.5)
        }),
        // Vertex 3 has 0.2f radius and 0.2f smoothing, so it takes at most 0.4f. Vertex 0 has 0.4f radius and
        // smoothing varies from 0 to 1, when it reaches 0.5 it starts competing with vertex 3 for space.
        ("unevenSmoothingTest2", rounding(0.2, 1.), |smooth| {
            let (wanted_v0, wanted_v3) = (0.4 * smooth, 0.2);
            // There is 0.4f room for smoothing
            let factor = (0.4 / (wanted_v0 + wanted_v3)).min(1.);
            (
                0.4 * (1. + smooth),
                0.4 + factor * wanted_v0,
                0.2 + factor * wanted_v3,
            )
        }),
        // Vertex 3 has 0.6f radius. There is no room for smoothing on the segment between these vertices, but vertex
        // 0 can still have smoothing on the top side.
        ("unevenSmoothingTest3", rounding(0.6, 0.), |smooth| {
            (0.4 * (1. + smooth), 0.4, 0.6)
        }),
    ];
    for (name, rounding3, expected) in rows {
        for step in 0..=20 {
            let smooth = step as f32 / 20.;
            let polygon = RoundedPolygon::from_vertices(
                &[point(0., 0.), point(5., 0.), point(5., 1.), point(0., 1.)],
                CornerRounding::UNROUNDED,
                Some(&[
                    rounding(0.4, smooth),
                    CornerRounding::UNROUNDED,
                    CornerRounding::UNROUNDED,
                    rounding3,
                ]),
                None,
            );
            let edges: Vec<&[Cubic]> = polygon
                .features
                .iter()
                .filter(|f| matches!(f, Feature::Edge(_)))
                .map(Feature::cubics)
                .collect();
            let (e01, e30) = (edges[0][0], edges[3][0]);
            let (v0_sx, v0_sy, v3_sy) = expected(smooth);
            assert!(
                equalish(v0_sx, e01.points[0], EPSILON),
                "{name} at {smooth}: top"
            );
            assert!(
                equalish(v0_sy, e30.points[7], EPSILON),
                "{name} at {smooth}: left from 0"
            );
            assert!(
                equalish(v3_sy, 1. - e30.points[1], EPSILON),
                "{name} at {smooth}: left from 3"
            );
        }
    }
}

/// MorphTest `cubicsTest`: a morph from a shape to itself has curves that exist in that shape.
#[test]
fn morph_test() {
    let poly1 = RoundedPolygon::regular(3, 1., point(0.5, 0.5), CornerRounding::UNROUNDED);
    let cubics11 = Morph::new(&poly1, &poly1).as_cubics(0.);
    assert!(!cubics11.is_empty(), "cubicsTest");
    for morph_cubic in &cubics11 {
        assert!(
            poly1.cubics.iter().any(|c| cubics_equalish(morph_cubic, c)),
            "cubicsTest: {morph_cubic:?}"
        );
    }
}

/// The Material shapes: each is normalized (in the unit square, its longer side 1), contiguous, and morphs to the next
/// within that square. A morph's controls may pass it by a little: it matches the features' curves, where the first is
/// whole, but a polygon is normalized on its cubics, where that curve is split in two.
#[test]
fn material_shapes_are_normalized_and_morph() {
    let shapes = [
        MaterialShape::Circle,
        MaterialShape::Oval,
        MaterialShape::Pill,
        MaterialShape::Pentagon,
        MaterialShape::Sunny,
        MaterialShape::Cookie4Sided,
        MaterialShape::Cookie9Sided,
        MaterialShape::SoftBurst,
    ];
    for (index, shape) in shapes.iter().enumerate() {
        let polygon = shape.polygon();
        let [l, t, r, b] = polygon.calculate_bounds();
        assert!(
            in_bounds(&polygon.cubics, point(0., 0.), point(1., 1.)),
            "{shape:?}: {l} {t} {r} {b}"
        );
        assert!(equalish((r - l).max(b - t), 1., EPSILON), "{shape:?}: side");
        for pair in polygon.cubics.windows(2) {
            assert!(
                points_equalish(pair[0].anchor1(), pair[1].anchor0()),
                "{shape:?}: contiguous"
            );
        }
        let next = shapes[(index + 1) % shapes.len()].polygon();
        let morph = Morph::new(&polygon, &next);
        for progress in [0., 0.5, 1.] {
            assert!(
                in_bounds(
                    &morph.as_cubics(progress),
                    point(-0.01, -0.01),
                    point(1.01, 1.01)
                ),
                "{shape:?} to {:?} at {progress}",
                shapes[(index + 1) % shapes.len()]
            );
        }
    }
}
