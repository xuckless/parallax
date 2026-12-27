//! A 3D model in memory, checked: every index in range, every number finite. [`Scene`](crate::Scene) draws it and picks in
//! it. It comes from a glTF file (model/gltf.rs).

mod gltf;
mod read;

pub(crate) use gltf::picture;

use std::{fmt, ops::Range, sync::Arc};

use bytemuck::{Pod, Zeroable};
use glam::{Mat4, Vec3};
use image::RgbaImage;

use crate::camera::{Ball, Camera};

/// A model: meshes, where each stands, their base colours and textures, and the file's cameras. Clones share it.
#[derive(Clone)]
pub struct Model(Arc<Parts>);

/// Why a file is no model. The file is at fault, never the app: show it and go on.
#[derive(Clone, Debug, PartialEq, thiserror::Error)]
#[non_exhaustive]
pub enum ModelError {
    /// No glTF 2.0, or one whose own rules it breaks.
    #[error("not a valid glTF file: {0}")]
    Invalid(String),
    /// It needs what this crate does not read.
    #[error("the model needs {0}, which is not supported")]
    Unsupported(String),
    /// It is over one of the [`ModelLimits`].
    #[error("the model has {count} {what}; at most {max} are read")]
    TooLarge {
        what: &'static str,
        count: u64,
        max: u64,
    },
    /// It names a file that was not given to [`Model::with_files`].
    #[error("the model needs the file {0:?}")]
    MissingFile(String),
    #[error("image {index} of the model can't be read: {reason}")]
    Image { index: usize, reason: String },
}

/// The most a file may hold; more than fits one buffer of any GPU (256 MB) never does, whatever is written here: 2^23
/// vertices, 2^26 indices, 2^20 draws. A model over it is a [`ModelError::TooLarge`], found before the memory is taken.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub struct ModelLimits {
    /// Vertices of all meshes together.
    pub vertices: u64,
    /// Corners of all triangles together: three each.
    pub indices: u64,
    pub nodes: u64,
    /// Primitives drawn: each mesh's, once for each node that shows it.
    pub draws: u64,
    /// Pixels of all textures together.
    pub texels: u64,
}

impl Default for ModelLimits {
    fn default() -> Self {
        Self {
            vertices: 4_000_000,
            indices: 12_000_000,
            nodes: 100_000,
            draws: 20_000,
            texels: 64 * 1024 * 1024,
        }
    }
}

#[repr(C)]
#[derive(Copy, Clone, Debug, Pod, Zeroable)]
pub(crate) struct Vertex {
    pub position: [f32; 3],
    pub normal: [f32; 3],
    pub uv: [f32; 2],
}

/// Triangles of one material.
pub(crate) struct Primitive {
    /// Into [`Parts::indices`], a multiple of three long.
    pub indices: Range<u32>,
    pub material: usize,
    pub min: Vec3,
    pub max: Vec3,
}

/// A mesh where a node puts it.
pub(crate) struct Placed {
    pub node: usize,
    pub world: Mat4,
    /// Into [`Parts::primitives`].
    pub primitives: Range<usize>,
}

#[derive(Copy, Clone, Debug, PartialEq)]
pub(crate) enum Alpha {
    Opaque,
    /// Seen where alpha is this or more.
    Mask(f32),
    Blend,
}

pub(crate) struct Material {
    /// Linear, straight alpha; multiplies the texture.
    pub color: [f32; 4],
    pub texture: Option<Texture>,
    pub alpha: Alpha,
    pub double_sided: bool,
}

#[derive(Copy, Clone, Debug)]
pub(crate) struct Texture {
    /// Into [`Parts::images`].
    pub image: usize,
    pub wrap: [wgpu::AddressMode; 2],
    pub smooth: bool,
}

pub(crate) struct Parts {
    pub vertices: Vec<Vertex>,
    /// Into `vertices`, whole triangles.
    pub indices: Vec<u32>,
    pub primitives: Vec<Primitive>,
    pub placed: Vec<Placed>,
    /// The last is for primitives with none.
    pub materials: Vec<Material>,
    /// sRGB, straight alpha: each with its smaller ones after it, down to a pixel. Empty for one no material uses.
    pub images: Vec<Vec<RgbaImage>>,
    pub names: Vec<Option<Arc<str>>>,
    pub cameras: Vec<Camera>,
    pub ball: Ball,
}

impl Model {
    /// The model in a `.glb` file, or in a `.gltf` one with its buffers and images inside. Nothing is ever fetched: one
    /// that names other files is a [`ModelError::MissingFile`]. It decodes every image: do it off the main thread.
    pub fn from_bytes(bytes: &[u8]) -> Result<Self, ModelError> {
        Self::with_files(bytes, ModelLimits::default(), |_| None)
    }

    /// The model in `bytes`, with the other files it names: `file` gets each name as it stands in the model and gives that
    /// file's bytes, if the app wants the model to have it. A name is the model's word and not to be trusted: look it up
    /// among the files that belong to the model, never as a path or an address.
    pub fn with_files(
        bytes: &[u8],
        limits: ModelLimits,
        file: impl FnMut(&str) -> Option<Vec<u8>>,
    ) -> Result<Self, ModelError> {
        gltf::parts(bytes, limits, file).map(|parts| Self(Arc::new(parts)))
    }

    /// The cameras the file has, in its order.
    pub fn cameras(&self) -> &[Camera] {
        &self.0.cameras
    }

    /// The name of node `node`, as a [`Hit`](crate::Hit) numbers it.
    pub fn node_name(&self, node: usize) -> Option<&str> {
        self.0.names.get(node)?.as_deref()
    }

    /// The centre of all that is shown, and how far it reaches from there.
    pub fn bounds(&self) -> ([f32; 3], f32) {
        let Ball { center, radius } = self.0.ball;
        (center.into(), radius)
    }

    pub(crate) fn ball(&self) -> Ball {
        self.0.ball
    }

    pub(crate) fn parts(&self) -> &Parts {
        &self.0
    }
}

impl fmt::Debug for Model {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Model")
            .field("vertices", &self.0.vertices.len())
            .field("triangles", &(self.0.indices.len() / 3))
            .field("nodes", &self.0.names.len())
            .field("cameras", &self.0.cameras.len())
            .finish_non_exhaustive()
    }
}
