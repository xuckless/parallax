//! What a ray meets first in a model.

use glam::{Mat4, Vec3};

use crate::{camera::Matrices, model::Model};

/// What lies under a point of a viewport.
#[derive(Copy, Clone, Debug, PartialEq)]
#[non_exhaustive]
pub struct Hit {
    /// The model's node, by its number in the file ([`Model::node_name`]).
    pub node: usize,
    /// Where, in the model's space.
    pub position: [f32; 3],
    /// Which way the surface faces there, towards the viewer; its length is 1.
    pub normal: [f32; 3],
    /// How far from the camera's near plane.
    pub distance: f32,
}

/// The ray from the near plane through `at` (-1 to 1 from left to right and from bottom to top): where it starts and
/// which way it goes, a length of 1.
pub fn ray(matrices: &Matrices, at: [f32; 2]) -> Option<(Vec3, Vec3)> {
    let world = (matrices.proj * matrices.view).inverse();
    let [near, far] = [0., 1.].map(|depth| world.project_point3(Vec3::new(at[0], at[1], depth)));
    Some((near, (far - near).try_normalize()?)).filter(|(near, _)| near.is_finite())
}

/// The nearest triangle of `model` on the ray, from either side of it.
pub fn pick(model: &Model, from: Vec3, along: Vec3) -> Option<Hit> {
    let parts = model.parts();
    let mut nearest: Option<Hit> = None;
    for placed in &parts.placed {
        let back = placed.world.inverse();
        if !back.is_finite() {
            // Squashed flat: it shows nothing either.
            continue;
        }
        // Not made a length of 1 again: a distance along it is then the same in the world.
        let (start, way) = (back.transform_point3(from), back.transform_vector3(along));
        for primitive in &parts.primitives[placed.primitives.clone()] {
            let farthest = nearest.map_or(f32::INFINITY, |hit| hit.distance);
            if !meets_box(start, way, primitive.min, primitive.max, farthest) {
                continue;
            }
            let indices =
                &parts.indices[primitive.indices.start as usize..primitive.indices.end as usize];
            for corners in indices.as_chunks::<3>().0 {
                let triangle =
                    corners.map(|corner| Vec3::from(parts.vertices[corner as usize].position));
                let farthest = nearest.map_or(f32::INFINITY, |hit| hit.distance);
                if let Some(distance) =
                    meets_triangle(start, way, triangle).filter(|d| *d < farthest)
                {
                    nearest = Some(Hit {
                        node: placed.node,
                        position: (from + along * distance).into(),
                        normal: facing(back, triangle, along).into(),
                        distance,
                    });
                }
            }
        }
    }
    nearest
}

/// Whether the ray is in the box somewhere before `farthest` (the slab test).
fn meets_box(from: Vec3, along: Vec3, min: Vec3, max: Vec3, farthest: f32) -> bool {
    let inverse = along.recip();
    let (a, b) = ((min - from) * inverse, (max - from) * inverse);
    // A ray in the plane of a side gives NaN there, which `min` and `max` of a number pass over.
    let enter = [0, 1, 2]
        .map(|axis| a[axis].min(b[axis]))
        .into_iter()
        .fold(0_f32, f32::max);
    let leave = [0, 1, 2]
        .map(|axis| a[axis].max(b[axis]))
        .into_iter()
        .fold(farthest, f32::min);
    enter <= leave
}

/// Tomas Möller and Ben Trumbore, "Fast, Minimum Storage Ray/Triangle Intersection", 1997: the distance to the triangle.
fn meets_triangle(from: Vec3, along: Vec3, [a, b, c]: [Vec3; 3]) -> Option<f32> {
    let (ab, ac) = (b - a, c - a);
    let p = along.cross(ac);
    let determinant = ab.dot(p);
    if determinant == 0. {
        return None;
    }
    let t = from - a;
    let u = t.dot(p) / determinant;
    let q = t.cross(ab);
    let v = along.dot(q) / determinant;
    let distance = ac.dot(q) / determinant;
    (u >= 0. && v >= 0. && u + v <= 1. && distance >= 0.).then_some(distance)
}

/// The triangle's normal in the world, on the side the ray comes from.
fn facing(back: Mat4, [a, b, c]: [Vec3; 3], along: Vec3) -> Vec3 {
    let normal = back
        .transpose()
        .transform_vector3((b - a).cross(c - a))
        .normalize_or(-along);
    match normal.dot(along) > 0. {
        true => -normal,
        false => normal,
    }
}
