//! What is behind a scene: a colour, or six pictures around it.

use std::sync::Arc;

use image::{Rgba, RgbaImage, imageops};
use parallax::gpui::{Hsla, Rgba as Colour};

use crate::model::{ModelError, picture};

/// What is behind a [`Scene`](crate::Scene).
#[derive(Clone, Debug)]
pub enum Sky {
    /// Opaque: a viewport shows nothing of the window behind it.
    Color(Hsla),
    Cube(SkyCube),
}

/// A skybox: six square pictures of one size, seen from inside the cube they make. Clones share them.
#[derive(Clone)]
pub struct SkyCube(Arc<[RgbaImage; 6]>);

/// The most pixels the six have together.
const MAX_PIXELS: u64 = 6 * 4096 * 4096;

/// The side of a gradient's pictures: the GPU blends between their pixels.
const GRADIENT_SIDE: u32 = 64;

impl SkyCube {
    /// The skybox of six PNG or JPEG files, in the order skyboxes come in: right (+x), left, up (+y), down, front (-z,
    /// where a glTF camera looks) and back. Each as seen from the middle.
    pub fn from_images(files: [&[u8]; 6]) -> Result<Self, ModelError> {
        let mut faces = Vec::with_capacity(6);
        let mut taken = 0;
        for (index, file) in files.into_iter().enumerate() {
            let face = picture(index, file, taken, MAX_PIXELS)?;
            taken += u64::from(face.width()) * u64::from(face.height());
            faces.push(face);
        }
        let side = faces.first().map_or(0, RgbaImage::width);
        let square = |face: &RgbaImage| face.dimensions() == (side, side);
        match <[RgbaImage; 6]>::try_from(faces) {
            Ok(faces) if faces.iter().all(square) => Ok(Self(Arc::new(faces))),
            _ => Err(ModelError::Invalid(
                "a skybox needs six square pictures of one size".into(),
            )),
        }
    }

    /// A plain sky: `up` overhead, `horizon` all round and `down` below.
    pub fn gradient(up: impl Into<Hsla>, horizon: impl Into<Hsla>, down: impl Into<Hsla>) -> Self {
        let [up, horizon, down] = [up.into(), horizon.into(), down.into()].map(Colour::from);
        // The direction of a pixel (x, y from -1 to 1, y down) of each face: how far up it points, before it is made a
        // length of 1 by `1 / sqrt(x² + y² + 1)`.
        let heights: [fn(f32, f32) -> f32; 6] = [
            |_, y| -y,
            |_, y| -y,
            |_, _| 1.,
            |_, _| -1.,
            |_, y| -y,
            |_, y| -y,
        ];
        Self(Arc::new(heights.map(|height| {
            RgbaImage::from_fn(GRADIENT_SIDE, GRADIENT_SIDE, |x, y| {
                let at = |pixel: u32| (pixel as f32 + 0.5) / GRADIENT_SIDE as f32 * 2. - 1.;
                let (x, y) = (at(x), at(y));
                let height = height(x, y) / (x * x + y * y + 1.).sqrt();
                let to = if height > 0. { up } else { down };
                // Most of the change is near the horizon, as in a real sky.
                let share = height.abs().sqrt();
                let mix = |from: f32, to: f32| ((from + (to - from) * share) * 255.).round() as u8;
                Rgba([
                    mix(horizon.r, to.r),
                    mix(horizon.g, to.g),
                    mix(horizon.b, to.b),
                    255,
                ])
            })
        })))
    }

    /// The faces at most `max` pixels a side.
    pub(crate) fn within(&self, max: u32) -> [RgbaImage; 6] {
        self.0.each_ref().map(|face| match face.width() <= max {
            true => face.clone(),
            false => imageops::thumbnail(face, max, max),
        })
    }
}

impl std::fmt::Debug for SkyCube {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "SkyCube({} px)", self.0[0].width())
    }
}
