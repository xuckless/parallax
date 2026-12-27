//! Where a scene is seen from, as plain values, and the matrices they give.

use glam::{
    Mat4, Vec3,
    camera::rh::{proj::directx, view},
};

/// Where a scene is seen from. Right handed, as glTF: the camera looks from `eye` to `target`, with `up` up.
#[derive(Copy, Clone, Debug, PartialEq)]
pub struct Camera {
    pub eye: [f32; 3],
    pub target: [f32; 3],
    /// Not along the line of sight.
    pub up: [f32; 3],
    pub lens: Lens,
}

/// How much a [`Camera`] sees. The near and far planes follow from the model.
#[derive(Copy, Clone, Debug, PartialEq)]
pub enum Lens {
    /// Things get smaller with distance. `fov_y`: the angle seen from bottom to top, in radians.
    Perspective { fov_y: f32 },
    /// They don't. `height`: how much is seen from bottom to top, in the model's units.
    Orthographic { height: f32 },
}

impl Lens {
    /// 45 degrees, as bevy and wgpu's examples have it.
    pub const DEFAULT: Self = Self::Perspective {
        fov_y: std::f32::consts::FRAC_PI_4,
    };
}

/// A ball around something: its centre and radius.
#[derive(Copy, Clone, Debug, PartialEq)]
pub struct Ball {
    pub center: Vec3,
    pub radius: f32,
}

/// The matrices of a camera, for a picture `aspect` times as wide as high.
#[derive(Copy, Clone, Debug)]
pub struct Matrices {
    pub view: Mat4,
    pub proj: Mat4,
}

/// The nearest plane is this much of the farthest at least, or a 24-bit depth buffer flickers.
const NEAREST: f32 = 1e-4;

impl Camera {
    /// Its near and far planes take in all of `shown`.
    pub(crate) fn matrices(&self, aspect: f32, shown: Ball) -> Matrices {
        let eye = Vec3::from(self.eye);
        let ahead = (Vec3::from(self.target) - eye).normalize_or(Vec3::NEG_Z);
        let up = Vec3::from(self.up);
        // An up along the line of sight has no meaning: any other will do.
        let up = match ahead.cross(up).length_squared() > 1e-12 {
            true => up,
            false => ahead.any_orthogonal_vector(),
        };
        let middle = (shown.center - eye).dot(ahead);
        let reach = (shown.radius * 1.01).max(1e-3);
        let far = (middle + reach).max(reach * NEAREST);
        let near = (middle - reach).max(far * NEAREST);
        let proj = match self.lens {
            Lens::Perspective { fov_y } => {
                directx::perspective(fov_y.clamp(0.01, 3.1), aspect, near, far.max(near * 1.01))
            }
            Lens::Orthographic { height } => {
                let half = height.max(1e-6) / 2.;
                let (near, far) = (middle - reach, middle + reach);
                directx::orthographic(-half * aspect, half * aspect, -half, half, near, far)
            }
        };
        Matrices {
            view: view::look_to_mat4(eye, ahead, up),
            proj,
        }
    }
}
