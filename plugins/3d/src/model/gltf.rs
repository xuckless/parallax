//! A [`Model`](super::Model)'s parts from a glTF 2.0 file. The file is not trusted: the `gltf` crate checks its JSON, and
//! what that leaves open (sizes, counts, cycles, numbers, images) is checked here before it is used.

use std::{io::Cursor, sync::Arc};

use base64::Engine as _;
use glam::{Mat4, Vec3};
use gltf::{accessor::Dimensions, buffer, json, material::AlphaMode, mesh::Mode, texture};
use image::{ImageFormat, ImageReader, RgbaImage};

use super::{
    Alpha, Material, ModelError, ModelLimits, Parts, Placed, Primitive, Texture, Vertex,
    read::Buffers,
};
use crate::camera::{Ball, Camera, Lens};

type Result<T> = std::result::Result<T, ModelError>;

fn invalid(what: impl Into<String>) -> ModelError {
    ModelError::Invalid(what.into())
}

/// `count` if it is at most `max`.
fn within(what: &'static str, count: u64, max: u64) -> Result<u64> {
    match count <= max {
        true => Ok(count),
        false => Err(ModelError::TooLarge { what, count, max }),
    }
}

pub fn parts(
    bytes: &[u8],
    limits: ModelLimits,
    mut file: impl FnMut(&str) -> Option<Vec<u8>>,
) -> Result<Parts> {
    // A binary file shorter than its own header: the crate subtracts the one from the other unchecked.
    if let Some(length) = bytes.strip_prefix(b"glTF").and_then(|rest| rest.get(4..8))
        && u32::from_le_bytes([length[0], length[1], length[2], length[3]]) < 12
    {
        return Err(invalid("its header gives a length under the header's own"));
    }
    let limits = ModelLimits {
        vertices: limits.vertices.min(1 << 23),
        indices: limits.indices.min(1 << 26),
        draws: limits.draws.min(1 << 20),
        ..limits
    };
    let refused = |error| match error {
        gltf::Error::Validation(errors) => {
            let unsupported = errors.iter().find_map(|(path, error)| {
                (*error == json::validation::Error::Unsupported).then(|| path.to_string())
            });
            match (unsupported, errors.first()) {
                (Some(path), _) => ModelError::Unsupported(path),
                (None, Some((path, error))) => invalid(format!("{path}: {error}")),
                (None, None) => invalid("no reason given"),
            }
        }
        error => invalid(error.to_string()),
    };
    let gltf::Gltf { document, blob } =
        gltf::Gltf::from_slice_without_validation(bytes).map_err(refused)?;
    let root = document.into_json();
    // The crate's validation looks at a mesh's positions before it knows they are there, and panics.
    let positions = json::validation::Checked::Valid(gltf::Semantic::Positions);
    let primitives = root.meshes.iter().flat_map(|mesh| &mesh.primitives);
    for index in primitives.filter_map(|primitive| primitive.attributes.get(&positions)) {
        if index.value() >= root.accessors.len() {
            return Err(invalid(format!("there is no accessor {}", index.value())));
        }
    }
    let document = &gltf::Document::from_json(root).map_err(refused)?;
    // Only the first buffer may be the file's own binary part: it is given away once.
    let mut blob = blob;
    let root = document.as_json();
    within("nodes", root.nodes.len() as u64, limits.nodes)?;

    let buffers = Buffers(
        document
            .buffers()
            .map(|buffer| {
                let data = match buffer.source() {
                    buffer::Source::Bin => blob.take().unwrap_or_default(),
                    buffer::Source::Uri(uri) => content(uri, &mut file)?,
                };
                match data.len() >= buffer.length() {
                    true => Ok(data),
                    false => Err(invalid(format!(
                        "buffer {} has {} bytes of its {}",
                        buffer.index(),
                        data.len(),
                        buffer.length()
                    ))),
                }
            })
            .collect::<Result<_>>()?,
    );

    let materials: Vec<Material> = document
        .materials()
        .map(|from| material(&from))
        .chain([Material {
            color: [1.; 4],
            texture: None,
            alpha: Alpha::Opaque,
            double_sided: false,
        }])
        .collect();
    let mut used = vec![false; root.images.len()];
    for texture in materials.iter().filter_map(|material| material.texture) {
        used[texture.image] = true;
    }

    let mut geometry = Geometry {
        vertices: Vec::new(),
        indices: Vec::new(),
        primitives: Vec::new(),
        limits,
    };
    let mut meshes = Vec::with_capacity(root.meshes.len());
    for mesh in document.meshes() {
        let start = geometry.primitives.len();
        for primitive in mesh.primitives() {
            let material = primitive.material();
            let uv_set = material
                .pbr_metallic_roughness()
                .base_color_texture()
                .map_or(0, |texture| texture.tex_coord());
            let material = material.index().unwrap_or(materials.len() - 1);
            geometry.add(&primitive, uv_set, material, &buffers)?;
        }
        meshes.push(start..geometry.primitives.len());
    }

    let mut placed = Vec::new();
    let mut cameras = Vec::new();
    let mut draws = 0;
    for (node, world) in nodes(document)? {
        if let Some(mesh) = node.mesh() {
            let primitives = meshes[mesh.index()].clone();
            draws += primitives.len() as u64;
            within("draws", draws, limits.draws)?;
            placed.push(Placed {
                node: node.index(),
                world,
                primitives,
            });
        }
        if let Some(from) = node.camera() {
            cameras.extend(camera(&root.cameras[from.index()], world));
        }
    }

    let mut texels = 0;
    let images = root
        .images
        .iter()
        .zip(used)
        .enumerate()
        .map(|(index, (image, used))| match used {
            true => {
                let data = match (&image.buffer_view, &image.uri) {
                    (Some(view), _) => document
                        .views()
                        .nth(view.value())
                        .ok_or_else(|| invalid(format!("image {index} has no buffer view")))
                        .and_then(|view| buffers.view(&view).map(<[u8]>::to_vec)),
                    (None, Some(uri)) => content(uri, &mut file),
                    (None, None) => Err(invalid(format!("image {index} has no data"))),
                }?;
                let image = picture(index, &data, texels, limits.texels)?;
                texels += pixels(&image);
                Ok(smaller(image))
            }
            false => Ok(Vec::new()),
        })
        .collect::<Result<_>>()?;

    let Geometry {
        vertices,
        indices,
        primitives,
        ..
    } = geometry;
    Ok(Parts {
        ball: ball(&placed, &primitives)?,
        vertices,
        indices,
        primitives,
        placed,
        materials,
        images,
        names: root
            .nodes
            .iter()
            .map(|node| node.name.as_deref().map(Arc::from))
            .collect(),
        cameras,
    })
}

/// What a URI stands for: the data in it, or the file the app gives.
fn content(uri: &str, file: &mut impl FnMut(&str) -> Option<Vec<u8>>) -> Result<Vec<u8>> {
    match uri.strip_prefix("data:") {
        Some(data) => {
            let (_, data) = data
                .split_once(";base64,")
                .ok_or_else(|| ModelError::Unsupported("a data URI that is not base64".into()))?;
            base64::engine::general_purpose::STANDARD
                .decode(data)
                .map_err(|error| invalid(format!("a data URI: {error}")))
        }
        None => file(uri).ok_or_else(|| ModelError::MissingFile(uri.into())),
    }
}

fn material(from: &gltf::Material<'_>) -> Material {
    let base = from.pbr_metallic_roughness();
    Material {
        color: base.base_color_factor(),
        texture: base.base_color_texture().map(|info| {
            let texture = info.texture();
            let sampler = texture.sampler();
            let wrap = |mode| match mode {
                texture::WrappingMode::ClampToEdge => wgpu::AddressMode::ClampToEdge,
                texture::WrappingMode::MirroredRepeat => wgpu::AddressMode::MirrorRepeat,
                texture::WrappingMode::Repeat => wgpu::AddressMode::Repeat,
            };
            Texture {
                image: texture.source().index(),
                wrap: [wrap(sampler.wrap_s()), wrap(sampler.wrap_t())],
                smooth: sampler.mag_filter() != Some(texture::MagFilter::Nearest),
            }
        }),
        alpha: match from.alpha_mode() {
            AlphaMode::Opaque => Alpha::Opaque,
            AlphaMode::Mask => Alpha::Mask(from.alpha_cutoff().unwrap_or(0.5)),
            AlphaMode::Blend => Alpha::Blend,
        },
        double_sided: from.double_sided(),
    }
}

struct Geometry {
    vertices: Vec<Vertex>,
    indices: Vec<u32>,
    primitives: Vec<Primitive>,
    limits: ModelLimits,
}

impl Geometry {
    fn add(
        &mut self,
        from: &gltf::Primitive<'_>,
        uv_set: u32,
        material: usize,
        buffers: &Buffers,
    ) -> Result<()> {
        let Some(positions) = from.get(&gltf::Semantic::Positions) else {
            return Ok(());
        };
        if matches!(
            from.mode(),
            Mode::Points | Mode::Lines | Mode::LineLoop | Mode::LineStrip
        ) {
            log::warn!("3d: the model's points and lines are not drawn");
            return Ok(());
        }
        // Counts first: nothing is read, and no memory taken, for more than the limits let in. Without normals every
        // corner becomes a vertex of its own.
        let count = |accessor: &gltf::Accessor<'_>| accessor.count() as u64;
        let corners = from.indices().as_ref().map_or(count(&positions), count);
        // A strip or a fan has a triangle for each corner after the second.
        let corners = match from.mode() {
            Mode::Triangles => corners,
            _ => corners.saturating_mul(3),
        };
        let normals = from.get(&gltf::Semantic::Normals);
        let vertices = match &normals {
            Some(_) => count(&positions),
            None => corners.max(count(&positions)),
        };
        let taken = (self.vertices.len() as u64, self.indices.len() as u64);
        within(
            "vertices",
            taken.0.saturating_add(vertices),
            self.limits.vertices,
        )?;
        within(
            "indices",
            taken.1.saturating_add(corners),
            self.limits.indices,
        )?;

        let positions = buffers.vectors::<3>(&positions, Dimensions::Vec3)?;
        let uvs = from
            .get(&gltf::Semantic::TexCoords(uv_set))
            .map(|uvs| buffers.vectors::<2>(&uvs, Dimensions::Vec2))
            .transpose()?;
        let normals = normals
            .map(|normals| buffers.vectors::<3>(&normals, Dimensions::Vec3))
            .transpose()?;
        let indices = match from.indices() {
            Some(indices) => buffers.indices(&indices)?,
            None => (0..positions.len() as u32).collect(),
        };
        let same_length = uvs.as_ref().is_none_or(|uvs| uvs.len() == positions.len())
            && (normals.as_ref()).is_none_or(|normals| normals.len() == positions.len());
        if !same_length
            || indices
                .iter()
                .any(|&index| index as usize >= positions.len())
        {
            return Err(invalid("a mesh whose vertices don't fit each other"));
        }
        let mut triangles = triangles(from.mode(), &indices);

        let vertex = |index: u32, normal: [f32; 3]| Vertex {
            position: positions[index as usize],
            normal,
            uv: uvs.as_ref().map_or([0.; 2], |uvs| uvs[index as usize]),
        };
        let first = self.vertices.len() as u32;
        match &normals {
            Some(normals) => {
                let vertices = (0..)
                    .zip(normals)
                    .map(|(index, normal)| vertex(index, *normal));
                self.vertices.extend(vertices);
            }
            // glTF's rule for a mesh without normals: flat triangles.
            None => {
                for triangle in &mut triangles {
                    let [a, b, c] = triangle.map(|index| Vec3::from(positions[index as usize]));
                    let normal = (b - a).cross(c - a).normalize_or(Vec3::Y).into();
                    for index in triangle {
                        let own = self.vertices.len() as u32 - first;
                        self.vertices.push(vertex(*index, normal));
                        *index = own;
                    }
                }
            }
        }
        let start = self.indices.len() as u32;
        self.indices
            .extend(triangles.iter().flatten().map(|index| first + index));
        let points = || positions.iter().map(|&position| Vec3::from(position));
        self.primitives.push(Primitive {
            indices: start..self.indices.len() as u32,
            material,
            min: points().fold(Vec3::INFINITY, Vec3::min),
            max: points().fold(Vec3::NEG_INFINITY, Vec3::max),
        });
        Ok(())
    }
}

/// The triangles `indices` make, all turned the same way.
fn triangles(mode: Mode, indices: &[u32]) -> Vec<[u32; 3]> {
    match mode {
        Mode::TriangleStrip => indices
            .windows(3)
            .enumerate()
            .map(|(at, corners)| match at % 2 {
                0 => [corners[0], corners[1], corners[2]],
                _ => [corners[0], corners[2], corners[1]],
            })
            .collect(),
        Mode::TriangleFan => indices
            .windows(2)
            .skip(1)
            .map(|corners| [corners[0], corners[1], indices[0]])
            .collect(),
        _ => indices.as_chunks().0.to_vec(),
    }
}

/// The scene's nodes, each with where it stands in the world. A node under two others, or under itself, is an error: it
/// would never end.
fn nodes(document: &gltf::Document) -> Result<Vec<(gltf::Node<'_>, Mat4)>> {
    let Some(scene) = document
        .default_scene()
        .or_else(|| document.scenes().next())
    else {
        return Ok(Vec::new());
    };
    let mut seen = vec![false; document.nodes().len()];
    let mut open: Vec<_> = scene.nodes().map(|node| (node, Mat4::IDENTITY)).collect();
    let mut nodes = Vec::new();
    while let Some((node, parent)) = open.pop() {
        if std::mem::replace(&mut seen[node.index()], true) {
            return Err(invalid(format!("node {} has two parents", node.index())));
        }
        let world = parent * Mat4::from_cols_array_2d(&node.transform().matrix());
        if !world.is_finite() {
            return Err(invalid(format!("node {} stands nowhere", node.index())));
        }
        open.extend(node.children().map(|child| (child, world)));
        nodes.push((node, world));
    }
    Ok(nodes)
}

/// `None` for a camera whose numbers make no picture.
fn camera(from: &json::Camera, world: Mat4) -> Option<Camera> {
    let lens = match (&from.perspective, &from.orthographic) {
        (Some(lens), _) => Lens::Perspective { fov_y: lens.yfov },
        (None, Some(lens)) => Lens::Orthographic {
            height: lens.ymag * 2.,
        },
        (None, None) => return None,
    };
    let (Lens::Perspective { fov_y: seen } | Lens::Orthographic { height: seen }) = lens;
    let eye = world.w_axis.truncate();
    let ahead = world.transform_vector3(Vec3::NEG_Z).try_normalize()?;
    let up = world.transform_vector3(Vec3::Y).try_normalize()?;
    (seen.is_finite() && seen > 0.).then(|| Camera {
        eye: eye.into(),
        target: (eye + ahead).into(),
        up: up.into(),
        lens,
    })
}

fn pixels(image: &RgbaImage) -> u64 {
    u64::from(image.width()) * u64::from(image.height())
}

/// The PNG or JPEG in `data`, if with `taken` pixels before it there are at most `max`: its size is read, and checked,
/// before the rest.
pub fn picture(index: usize, data: &[u8], taken: u64, max: u64) -> Result<RgbaImage> {
    let bad = |reason: String| ModelError::Image { index, reason };
    let format = match image::guess_format(data) {
        Ok(format @ (ImageFormat::Png | ImageFormat::Jpeg)) => format,
        _ => return Err(bad("it is neither PNG nor JPEG".into())),
    };
    let reader = || ImageReader::with_format(Cursor::new(data), format);
    let (width, height) = (reader().into_dimensions()).map_err(|error| bad(error.to_string()))?;
    let pixels = u64::from(width) * u64::from(height);
    within("texture pixels", taken.saturating_add(pixels), max)?;
    if width == 0 || height == 0 {
        return Err(bad("it has no pixels".into()));
    }
    let image = reader().decode().map_err(|error| bad(error.to_string()))?;
    Ok(image.into_rgba8())
}

/// `image`, and it again at half its size until a pixel is left, for where it is seen small.
fn smaller(image: RgbaImage) -> Vec<RgbaImage> {
    let mut images = vec![image];
    while let Some(last) = images.last()
        && (last.width() > 1 || last.height() > 1)
    {
        let half = |side: u32| (side / 2).max(1);
        let next = image::imageops::thumbnail(last, half(last.width()), half(last.height()));
        images.push(next);
    }
    images
}

/// A ball around everything placed.
fn ball(placed: &[Placed], primitives: &[Primitive]) -> Result<Ball> {
    let mut min = Vec3::INFINITY;
    let mut max = Vec3::NEG_INFINITY;
    for placed in placed {
        for primitive in &primitives[placed.primitives.clone()] {
            for corner in 0..8 {
                let pick = |axis: usize| match corner >> axis & 1 {
                    0 => primitive.min[axis],
                    _ => primitive.max[axis],
                };
                let at = placed
                    .world
                    .transform_point3(Vec3::new(pick(0), pick(1), pick(2)));
                (min, max) = (min.min(at), max.max(at));
            }
        }
    }
    if min.x > max.x {
        return Ok(Ball {
            center: Vec3::ZERO,
            radius: 1.,
        });
    }
    let ball = Ball {
        center: (min + max) / 2.,
        radius: min.distance(max) / 2.,
    };
    match ball.center.is_finite() && ball.radius.is_finite() {
        true => Ok(ball),
        false => Err(invalid("it reaches further than numbers do")),
    }
}
