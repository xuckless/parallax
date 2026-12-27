//! Ported from gfx-rs/wgpu examples/features/src/shadow/mod.rs and examples/features/src/skybox/mod.rs
//! @ c1581b33f57e9fa48a2fa9dcaa2f7d367abd4951 (v31.0.1). Copyright (c) 2025 The gfx-rs developers.
//! MIT OR Apache-2.0, used under Apache-2.0; see NOTICE and third_party/wgpu/PORTED.md.
//!
//! Modified for parallax-3d: shadow's bake pass and forward pass and skybox's sky, over a [`Model`] instead of a plane and
//! cubes: one directional light fitted to the model, textures, blending, a pipeline for each kind of surface the model
//! has, four samples a pixel. Behind the [`Renderer`] trait instead of the examples' framework.

use std::{collections::BTreeMap, num::NonZeroU64};

use bytemuck::{Pod, Zeroable};
use glam::{Mat4, Vec3, camera::rh::proj::directx, camera::rh::view};
use image::RgbaImage;
use parallax::gpui::Rgba;
use wgpu::util::DeviceExt as _;

use crate::{
    Camera, FrameTime, Hit, Model, Next, OrbitCamera, Renderer, Sky, SurfaceSize,
    camera::{Ball, Matrices},
    model::{Alpha, Texture, Vertex},
    pick,
};

/// The one light of a [`Scene`]: from far away, all in one direction, as the sun's.
#[derive(Copy, Clone, Debug, PartialEq)]
pub struct Light {
    /// Where it shines to.
    pub direction: [f32; 3],
    /// Linear; 1 lights a white surface that faces it to white.
    pub color: [f32; 3],
    /// The light that comes from everywhere, also into shadows.
    pub ambient: [f32; 3],
    /// The side of the shadow map in pixels, sharper with more; 0 for no shadows.
    pub shadow: u32,
}

impl Default for Light {
    fn default() -> Self {
        Self {
            direction: [0.65, -1., -0.3],
            color: [0.85, 0.83, 0.78],
            ambient: [0.22, 0.24, 0.28],
            shadow: 2048,
        }
    }
}

/// Draws a [`Model`] with one light, its shadows and a sky, and tells what a point of it shows ([`Renderer::pick`]). It
/// draws a frame when something changed and none otherwise.
pub struct Scene {
    model: Model,
    camera: Camera,
    light: Light,
    sky: Sky,
    size: Option<SurfaceSize>,
    ready: Option<Ready>,
}

impl Scene {
    /// `model` seen by its own first camera, or from where all of it shows.
    pub fn new(model: Model) -> Self {
        Self {
            camera: (model.cameras().first().copied())
                .unwrap_or_else(|| OrbitCamera::framing(&model).camera()),
            model,
            light: Light::default(),
            sky: Sky::Color(parallax::gpui::rgb(0x20242c).into()),
            size: None,
            ready: None,
        }
    }

    pub fn camera(mut self, camera: Camera) -> Self {
        self.camera = camera;
        self
    }

    pub fn light(mut self, light: Light) -> Self {
        self.light = light;
        self
    }

    pub fn sky(mut self, sky: Sky) -> Self {
        self.sky = sky;
        self
    }

    fn matrices(&self) -> Option<Matrices> {
        let SurfaceSize { width, height } = self.size?;
        let aspect = width as f32 / height as f32;
        Some(self.camera.matrices(aspect, self.model.ball()))
    }

    fn globals(&self, seen: &Matrices, linear_target: bool, shadow: u32) -> Globals {
        let Light {
            direction,
            color,
            ambient,
            ..
        } = self.light;
        let along = Vec3::from(direction).normalize_or(Vec3::NEG_Y);
        let Ball { center, radius } = self.model.ball();
        // The light sees all of the model, from just outside it.
        let reach = radius.max(1e-3) * 1.01;
        let up = along.any_orthonormal_vector();
        let light_view = view::look_to_mat4(center - along * reach, along, up);
        let light_proj = directx::orthographic(-reach, reach, -reach, reach, 0., reach * 2.);
        let turn = Mat4::from_mat3(glam::Mat3::from_mat4(seen.view).transpose());
        let flag = |on: bool| f32::from(u8::from(on));
        Globals {
            view_proj: (seen.proj * seen.view).to_cols_array_2d(),
            light_proj: (light_proj * light_view).to_cols_array_2d(),
            sky: (turn * seen.proj.inverse()).to_cols_array_2d(),
            light_from: (-along).extend(0.).into(),
            light_color: Vec3::from(color).extend(0.).into(),
            ambient: Vec3::from(ambient).extend(0.).into(),
            switches: [
                flag(!linear_target),
                flag(shadow > 0),
                1. / shadow.max(1) as f32,
                0.,
            ],
        }
    }
}

#[repr(C)]
#[derive(Copy, Clone, Pod, Zeroable)]
struct Globals {
    view_proj: [[f32; 4]; 4],
    light_proj: [[f32; 4]; 4],
    sky: [[f32; 4]; 4],
    light_from: [f32; 4],
    light_color: [f32; 4],
    ambient: [f32; 4],
    switches: [f32; 4],
}

#[repr(C)]
#[derive(Copy, Clone, Pod, Zeroable)]
struct Entity {
    world: [[f32; 4]; 4],
    normals: [[f32; 4]; 4],
    color: [f32; 4],
    cutoff: [f32; 4],
}

/// What a surface needs of its pipeline: one is made for each kind the model has.
#[derive(Copy, Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
struct Surface {
    blend: bool,
    double_sided: bool,
    /// The node mirrors it, so its triangles run the other way round.
    mirrored: bool,
}

/// One primitive where one node has it.
struct Draw {
    surface: Surface,
    indices: std::ops::Range<u32>,
    material: usize,
    /// Of its [`Entity`] in the buffer.
    offset: u32,
    /// The middle of it in the world, to draw what blends from back to front.
    middle: Vec3,
    casts_shadow: bool,
}

/// Everything made at `init`; the targets at `resize`.
struct Ready {
    device: wgpu::Device,
    queue: wgpu::Queue,
    format: wgpu::TextureFormat,
    vertices: wgpu::Buffer,
    indices: wgpu::Buffer,
    globals: wgpu::Buffer,
    bake_globals: wgpu::BindGroup,
    main_globals: wgpu::BindGroup,
    entities: wgpu::BindGroup,
    materials: Vec<wgpu::BindGroup>,
    /// What does not blend, then what does.
    draws: Vec<Draw>,
    bake: wgpu::RenderPipeline,
    main: BTreeMap<Surface, wgpu::RenderPipeline>,
    sky: Option<wgpu::RenderPipeline>,
    shadow: wgpu::TextureView,
    /// The shadow map's side, 0 for none, and whether it was drawn: nothing in it moves.
    shadow_side: u32,
    shadow_drawn: bool,
    copy: Option<Copy>,
    targets: Option<Targets>,
}

/// Textures of the picture's size.
struct Targets {
    /// The four samples of each pixel, and their depth.
    samples: wgpu::TextureView,
    depth: wgpu::TextureView,
    /// With [`Copy`]: what the samples become, and it as the copy reads it.
    picture: Option<(wgpu::TextureView, wgpu::BindGroup)>,
}

/// A browser's WebGPU canvas gives an sRGB view, but Chromium (on SwiftShader, 2026-12) writes the four samples' average
/// into it unencoded, too dark. So there they become a texture first, and one more pass copies that.
struct Copy {
    layout: wgpu::BindGroupLayout,
    pipeline: wgpu::RenderPipeline,
}

const DEPTH_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Depth24Plus;
const SHADOW_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Depth32Float;
const PICTURE_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba8UnormSrgb;
/// Every device draws this many into every format a surface has.
const SAMPLES: u32 = 4;

/// What is behind shows through, and the target itself stays opaque: a viewport shows no window behind it.
const BLEND: wgpu::BlendState = wgpu::BlendState {
    color: wgpu::BlendState::ALPHA_BLENDING.color,
    alpha: wgpu::BlendComponent::OVER,
};

impl Ready {
    fn new(
        scene: &Scene,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        format: wgpu::TextureFormat,
    ) -> Self {
        let parts = scene.model.parts();
        let limits = device.limits();
        let shader = device.create_shader_module(wgpu::include_wgsl!("scene.wgsl"));

        let buffer = |label, contents: &[u8], usage| {
            // A buffer of nothing is an error; a model of nothing is not.
            let contents = if contents.is_empty() {
                &[0; 32]
            } else {
                contents
            };
            device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
                label: Some(label),
                contents,
                usage,
            })
        };
        let vertices = buffer(
            "vertices",
            bytemuck::cast_slice(&parts.vertices),
            wgpu::BufferUsages::VERTEX,
        );
        let indices = buffer(
            "indices",
            bytemuck::cast_slice(&parts.indices),
            wgpu::BufferUsages::INDEX,
        );

        let stride = size_of::<Entity>()
            .next_multiple_of(limits.min_uniform_buffer_offset_alignment as usize);
        let mut entities = Vec::new();
        let mut draws = Vec::new();
        for placed in &parts.placed {
            for primitive in &parts.primitives[placed.primitives.clone()] {
                let material = &parts.materials[primitive.material];
                let normals = placed.world.inverse();
                let entity = Entity {
                    world: placed.world.to_cols_array_2d(),
                    normals: match normals.is_finite() {
                        true => normals.transpose(),
                        false => Mat4::IDENTITY,
                    }
                    .to_cols_array_2d(),
                    color: material.color,
                    cutoff: match material.alpha {
                        Alpha::Mask(cutoff) => [cutoff; 4],
                        Alpha::Opaque | Alpha::Blend => [0.; 4],
                    },
                };
                draws.push(Draw {
                    surface: Surface {
                        blend: material.alpha == Alpha::Blend,
                        double_sided: material.double_sided,
                        mirrored: placed.world.determinant() < 0.,
                    },
                    indices: primitive.indices.clone(),
                    material: primitive.material,
                    offset: entities.len() as u32,
                    middle: (placed.world).transform_point3((primitive.min + primitive.max) / 2.),
                    casts_shadow: material.alpha != Alpha::Blend,
                });
                entities.extend_from_slice(bytemuck::bytes_of(&entity));
                entities.resize(entities.len().next_multiple_of(stride), 0);
            }
        }
        draws.sort_by_key(|draw| draw.surface);
        let entity_size = NonZeroU64::new(size_of::<Entity>() as u64);
        entities.resize(entities.len().max(stride), 0);
        let entity_buffer = buffer("entities", &entities, wgpu::BufferUsages::UNIFORM);

        let entry = |binding, visibility, ty| wgpu::BindGroupLayoutEntry {
            binding,
            visibility,
            ty,
            count: None,
        };
        let uniform = |has_dynamic_offset, size| wgpu::BindingType::Buffer {
            ty: wgpu::BufferBindingType::Uniform,
            has_dynamic_offset,
            min_binding_size: size,
        };
        let picture = |view_dimension| wgpu::BindingType::Texture {
            sample_type: wgpu::TextureSampleType::Float { filterable: true },
            view_dimension,
            multisampled: false,
        };
        let layout = |label, entries: &[wgpu::BindGroupLayoutEntry]| {
            device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
                label: Some(label),
                entries,
            })
        };
        let both = wgpu::ShaderStages::VERTEX_FRAGMENT;
        let fragment = wgpu::ShaderStages::FRAGMENT;
        let filtering = wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering);
        let globals_entry = entry(
            0,
            both,
            uniform(false, NonZeroU64::new(size_of::<Globals>() as u64)),
        );
        let bake_layout = layout("bake globals", &[globals_entry]);
        let main_layout = layout(
            "globals",
            &[
                globals_entry,
                entry(
                    1,
                    fragment,
                    wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Depth,
                        view_dimension: wgpu::TextureViewDimension::D2,
                        multisampled: false,
                    },
                ),
                entry(
                    2,
                    fragment,
                    wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Comparison),
                ),
                entry(3, fragment, picture(wgpu::TextureViewDimension::Cube)),
                entry(4, fragment, filtering),
            ],
        );
        let entity_layout = layout("entity", &[entry(0, both, uniform(true, entity_size))]);
        let material_layout = layout(
            "material",
            &[
                entry(0, fragment, picture(wgpu::TextureViewDimension::D2)),
                entry(1, fragment, filtering),
            ],
        );

        // The globals, the shadow map and the sky.
        let globals = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("globals"),
            size: size_of::<Globals>() as u64,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let shadow_side = scene.light.shadow.min(limits.max_texture_dimension_2d);
        let shadow = device
            .create_texture(&wgpu::TextureDescriptor {
                label: Some("shadow map"),
                size: square(shadow_side.max(1), 1),
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format: SHADOW_FORMAT,
                usage: wgpu::TextureUsages::RENDER_ATTACHMENT
                    | wgpu::TextureUsages::TEXTURE_BINDING,
                view_formats: &[],
                texture_binding_view_dimension: None,
            })
            .create_view(&Default::default());
        let shadow_sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("shadow"),
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            compare: Some(wgpu::CompareFunction::LessEqual),
            ..Default::default()
        });
        let faces = match &scene.sky {
            Sky::Cube(cube) => cube.within(limits.max_texture_dimension_2d),
            Sky::Color(_) => std::array::from_fn(|_| RgbaImage::new(1, 1)),
        };
        let sky = device
            .create_texture_with_data(
                queue,
                &wgpu::TextureDescriptor {
                    label: Some("sky"),
                    size: square(faces[0].width(), 6),
                    mip_level_count: 1,
                    sample_count: 1,
                    dimension: wgpu::TextureDimension::D2,
                    format: PICTURE_FORMAT,
                    usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
                    view_formats: &[],
                    texture_binding_view_dimension: Some(wgpu::TextureViewDimension::Cube),
                },
                wgpu::util::TextureDataOrder::LayerMajor,
                &faces.map(RgbaImage::into_raw).concat(),
            )
            .create_view(&wgpu::TextureViewDescriptor {
                dimension: Some(wgpu::TextureViewDimension::Cube),
                ..Default::default()
            });
        let sky_sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("sky"),
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            ..Default::default()
        });
        let group =
            |label, layout: &wgpu::BindGroupLayout, entries: &[wgpu::BindGroupEntry<'_>]| {
                device.create_bind_group(&wgpu::BindGroupDescriptor {
                    label: Some(label),
                    layout,
                    entries,
                })
            };
        let bake_globals = group(
            "bake globals",
            &bake_layout,
            &[bound(0, globals.as_entire_binding())],
        );
        let main_globals = group(
            "globals",
            &main_layout,
            &[
                bound(0, globals.as_entire_binding()),
                bound(1, wgpu::BindingResource::TextureView(&shadow)),
                bound(2, wgpu::BindingResource::Sampler(&shadow_sampler)),
                bound(3, wgpu::BindingResource::TextureView(&sky)),
                bound(4, wgpu::BindingResource::Sampler(&sky_sampler)),
            ],
        );
        let entities = group(
            "entities",
            &entity_layout,
            &[bound(
                0,
                wgpu::BindingResource::Buffer(wgpu::BufferBinding {
                    buffer: &entity_buffer,
                    offset: 0,
                    size: entity_size,
                }),
            )],
        );

        // The pictures, and a white one for materials without.
        let white = [RgbaImage::from_pixel(1, 1, image::Rgba([255; 4]))];
        let upload = |levels: &[RgbaImage]| texture(device, queue, levels);
        let pictures: Vec<_> = parts
            .images
            .iter()
            .map(|levels| (!levels.is_empty()).then(|| upload(levels)))
            .collect();
        let white = upload(&white);
        let materials = parts
            .materials
            .iter()
            .map(|material| {
                let view = material
                    .texture
                    .and_then(|texture| pictures.get(texture.image)?.as_ref())
                    .unwrap_or(&white);
                let sampler = device.create_sampler(&sampler(material.texture));
                group(
                    "material",
                    &material_layout,
                    &[
                        bound(0, wgpu::BindingResource::TextureView(view)),
                        bound(1, wgpu::BindingResource::Sampler(&sampler)),
                    ],
                )
            })
            .collect();

        let attributes = wgpu::vertex_attr_array![0 => Float32x3, 1 => Float32x3, 2 => Float32x2];
        let vertex_buffers = [Some(wgpu::VertexBufferLayout {
            array_stride: size_of::<Vertex>() as wgpu::BufferAddress,
            step_mode: wgpu::VertexStepMode::Vertex,
            attributes: &attributes,
        })];
        let pipeline_layout = |label, groups: &[Option<&wgpu::BindGroupLayout>]| {
            device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
                label: Some(label),
                bind_group_layouts: groups,
                immediate_size: 0,
            })
        };
        let bake = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("shadow"),
            layout: Some(&pipeline_layout(
                "shadow",
                &[
                    Some(&bake_layout),
                    Some(&entity_layout),
                    Some(&material_layout),
                ],
            )),
            vertex: wgpu::VertexState {
                module: &shader,
                entry_point: Some("vs_bake"),
                compilation_options: Default::default(),
                buffers: &vertex_buffers,
            },
            fragment: Some(wgpu::FragmentState {
                module: &shader,
                entry_point: Some("fs_bake"),
                compilation_options: Default::default(),
                targets: &[],
            }),
            // Both sides cast one: an open mesh has no back.
            primitive: Default::default(),
            depth_stencil: Some(wgpu::DepthStencilState {
                format: SHADOW_FORMAT,
                depth_write_enabled: Some(true),
                depth_compare: Some(wgpu::CompareFunction::LessEqual),
                stencil: wgpu::StencilState::default(),
                bias: wgpu::DepthBiasState {
                    constant: 2, // corresponds to bilinear filtering
                    // wgpu's example has 2: reading nine points reaches further down a slope.
                    slope_scale: 4.0,
                    clamp: 0.0,
                },
            }),
            multisample: wgpu::MultisampleState::default(),
            multiview_mask: None,
            cache: None,
        });
        let multisample = wgpu::MultisampleState {
            count: SAMPLES,
            ..Default::default()
        };
        let main_pipeline_layout = pipeline_layout(
            "main",
            &[
                Some(&main_layout),
                Some(&entity_layout),
                Some(&material_layout),
            ],
        );
        let main = draws
            .iter()
            .map(|draw| draw.surface)
            .collect::<std::collections::BTreeSet<_>>()
            .into_iter()
            .map(|surface| {
                let pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                    label: Some("main"),
                    layout: Some(&main_pipeline_layout),
                    vertex: wgpu::VertexState {
                        module: &shader,
                        entry_point: Some("vs_main"),
                        compilation_options: Default::default(),
                        buffers: &vertex_buffers,
                    },
                    fragment: Some(wgpu::FragmentState {
                        module: &shader,
                        entry_point: Some("fs_main"),
                        compilation_options: Default::default(),
                        targets: &[Some(wgpu::ColorTargetState {
                            format,
                            blend: surface.blend.then_some(BLEND),
                            write_mask: wgpu::ColorWrites::ALL,
                        })],
                    }),
                    primitive: wgpu::PrimitiveState {
                        front_face: match surface.mirrored {
                            true => wgpu::FrontFace::Cw,
                            false => wgpu::FrontFace::Ccw,
                        },
                        cull_mode: (!surface.double_sided).then_some(wgpu::Face::Back),
                        ..Default::default()
                    },
                    depth_stencil: Some(wgpu::DepthStencilState {
                        format: DEPTH_FORMAT,
                        depth_write_enabled: Some(!surface.blend),
                        depth_compare: Some(wgpu::CompareFunction::Less),
                        stencil: wgpu::StencilState::default(),
                        bias: wgpu::DepthBiasState::default(),
                    }),
                    multisample,
                    multiview_mask: None,
                    cache: None,
                });
                (surface, pipeline)
            })
            .collect();
        let sky = matches!(scene.sky, Sky::Cube(_)).then(|| {
            device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                label: Some("sky"),
                layout: Some(&pipeline_layout("sky", &[Some(&main_layout)])),
                vertex: wgpu::VertexState {
                    module: &shader,
                    entry_point: Some("vs_sky"),
                    compilation_options: Default::default(),
                    buffers: &[],
                },
                fragment: Some(wgpu::FragmentState {
                    module: &shader,
                    entry_point: Some("fs_sky"),
                    compilation_options: Default::default(),
                    targets: &[Some(format.into())],
                }),
                primitive: Default::default(),
                depth_stencil: Some(wgpu::DepthStencilState {
                    format: DEPTH_FORMAT,
                    depth_write_enabled: Some(false),
                    depth_compare: Some(wgpu::CompareFunction::LessEqual),
                    stencil: wgpu::StencilState::default(),
                    bias: wgpu::DepthBiasState::default(),
                }),
                multisample,
                multiview_mask: None,
                cache: None,
            })
        });

        let encodes = format.remove_srgb_suffix() != format;
        let copy = (cfg!(target_family = "wasm") && encodes).then(|| {
            let layout = layout(
                "copy",
                &[entry(5, fragment, picture(wgpu::TextureViewDimension::D2))],
            );
            let pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                label: Some("copy"),
                layout: Some(&pipeline_layout("copy", &[Some(&layout)])),
                vertex: wgpu::VertexState {
                    module: &shader,
                    entry_point: Some("vs_copy"),
                    compilation_options: Default::default(),
                    buffers: &[],
                },
                fragment: Some(wgpu::FragmentState {
                    module: &shader,
                    entry_point: Some("fs_copy"),
                    compilation_options: Default::default(),
                    targets: &[Some(format.into())],
                }),
                primitive: Default::default(),
                depth_stencil: None,
                multisample: Default::default(),
                multiview_mask: None,
                cache: None,
            });
            Copy { layout, pipeline }
        });

        Self {
            device: device.clone(),
            queue: queue.clone(),
            format,
            vertices,
            indices,
            globals,
            bake_globals,
            main_globals,
            entities,
            materials,
            draws,
            bake,
            main,
            sky,
            shadow,
            shadow_side,
            shadow_drawn: false,
            copy,
            targets: None,
        }
    }

    fn draw<'a>(&'a self, pass: &mut wgpu::RenderPass<'a>, draws: impl Iterator<Item = &'a Draw>) {
        pass.set_vertex_buffer(0, self.vertices.slice(..));
        pass.set_index_buffer(self.indices.slice(..), wgpu::IndexFormat::Uint32);
        for draw in draws {
            pass.set_bind_group(1, &self.entities, &[draw.offset]);
            pass.set_bind_group(2, &self.materials[draw.material], &[]);
            pass.draw_indexed(draw.indices.clone(), 0, 0..1);
        }
    }
}

fn bound(binding: u32, resource: wgpu::BindingResource<'_>) -> wgpu::BindGroupEntry<'_> {
    wgpu::BindGroupEntry { binding, resource }
}

fn square(side: u32, layers: u32) -> wgpu::Extent3d {
    wgpu::Extent3d {
        width: side,
        height: side,
        depth_or_array_layers: layers,
    }
}

/// A texture of a picture and its smaller ones, from the first the device takes on.
fn texture(device: &wgpu::Device, queue: &wgpu::Queue, levels: &[RgbaImage]) -> wgpu::TextureView {
    let max = device.limits().max_texture_dimension_2d;
    let fits = |image: &RgbaImage| image.width().max(image.height()) <= max;
    let levels = &levels[levels.iter().position(fits).unwrap_or(levels.len() - 1)..];
    let size = |image: &RgbaImage| wgpu::Extent3d {
        width: image.width(),
        height: image.height(),
        depth_or_array_layers: 1,
    };
    let texture = device.create_texture(&wgpu::TextureDescriptor {
        label: Some("model"),
        size: size(&levels[0]),
        mip_level_count: levels.len() as u32,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: PICTURE_FORMAT,
        usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
        view_formats: &[],
        texture_binding_view_dimension: None,
    });
    for (mip_level, image) in (0..).zip(levels) {
        queue.write_texture(
            wgpu::TexelCopyTextureInfo {
                mip_level,
                ..texture.as_image_copy()
            },
            image.as_raw(),
            wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(image.width() * 4),
                rows_per_image: None,
            },
            size(image),
        );
    }
    texture.create_view(&Default::default())
}

fn sampler(texture: Option<Texture>) -> wgpu::SamplerDescriptor<'static> {
    let (wrap, smooth) = texture.map_or(([wgpu::AddressMode::Repeat; 2], true), |texture| {
        (texture.wrap, texture.smooth)
    });
    let filter = match smooth {
        true => wgpu::FilterMode::Linear,
        false => wgpu::FilterMode::Nearest,
    };
    wgpu::SamplerDescriptor {
        label: Some("model"),
        address_mode_u: wrap[0],
        address_mode_v: wrap[1],
        mag_filter: filter,
        min_filter: filter,
        mipmap_filter: wgpu::MipmapFilterMode::Linear,
        ..Default::default()
    }
}

impl Renderer for Scene {
    fn init(&mut self, device: &wgpu::Device, queue: &wgpu::Queue, format: wgpu::TextureFormat) {
        self.ready = Some(Ready::new(self, device, queue, format));
    }

    fn resize(&mut self, size: SurfaceSize) {
        self.size = Some(size);
        let Some(ready) = &mut self.ready else { return };
        let device = &ready.device;
        let target = |format, sample_count, usage| {
            device
                .create_texture(&wgpu::TextureDescriptor {
                    label: Some("target"),
                    size: wgpu::Extent3d {
                        width: size.width,
                        height: size.height,
                        depth_or_array_layers: 1,
                    },
                    mip_level_count: 1,
                    sample_count,
                    dimension: wgpu::TextureDimension::D2,
                    format,
                    usage: wgpu::TextureUsages::RENDER_ATTACHMENT | usage,
                    view_formats: &[],
                    texture_binding_view_dimension: None,
                })
                .create_view(&Default::default())
        };
        let transient = wgpu::TextureUsages::TRANSIENT_ATTACHMENT;
        ready.targets = Some(Targets {
            samples: target(ready.format, SAMPLES, transient),
            depth: target(DEPTH_FORMAT, SAMPLES, transient),
            picture: ready.copy.as_ref().map(|copy| {
                let picture = target(ready.format, 1, wgpu::TextureUsages::TEXTURE_BINDING);
                let group = device.create_bind_group(&wgpu::BindGroupDescriptor {
                    label: Some("copy"),
                    layout: &copy.layout,
                    entries: &[bound(5, wgpu::BindingResource::TextureView(&picture))],
                });
                (picture, group)
            }),
        });
    }

    fn set_camera(&mut self, camera: &Camera) {
        self.camera = *camera;
    }

    fn pick(&self, at: [f32; 2]) -> Option<Hit> {
        let (from, along) = pick::ray(&self.matrices()?, at)?;
        pick::pick(&self.model, from, along)
    }

    fn render(&mut self, view: &wgpu::TextureView, _: FrameTime) -> Next {
        let (Some(seen), Some(ready)) = (self.matrices(), &self.ready) else {
            return Next::Idle;
        };
        let Some(targets) = &ready.targets else {
            return Next::Idle;
        };
        let picture = targets
            .picture
            .as_ref()
            .map_or(view, |(picture, _)| picture);
        // An sRGB format encodes what it is given.
        let linear = ready.format.remove_srgb_suffix() != ready.format;
        let globals = self.globals(&seen, linear, ready.shadow_side);
        ready
            .queue
            .write_buffer(&ready.globals, 0, bytemuck::bytes_of(&globals));

        let mut encoder = ready.device.create_command_encoder(&Default::default());
        if !ready.shadow_drawn && ready.shadow_side > 0 {
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("shadow"),
                color_attachments: &[],
                depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                    view: &ready.shadow,
                    depth_ops: Some(wgpu::Operations {
                        load: wgpu::LoadOp::Clear(1.0),
                        store: wgpu::StoreOp::Store,
                    }),
                    stencil_ops: None,
                }),
                ..Default::default()
            });
            pass.set_pipeline(&ready.bake);
            pass.set_bind_group(0, &ready.bake_globals, &[]);
            ready.draw(
                &mut pass,
                ready.draws.iter().filter(|draw| draw.casts_shadow),
            );
        }
        {
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("main"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: &targets.samples,
                    depth_slice: None,
                    resolve_target: Some(picture),
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Clear(clear_color(&self.sky, linear)),
                        store: wgpu::StoreOp::Discard,
                    },
                })],
                depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                    view: &targets.depth,
                    depth_ops: Some(wgpu::Operations {
                        load: wgpu::LoadOp::Clear(1.0),
                        store: wgpu::StoreOp::Discard,
                    }),
                    stencil_ops: None,
                }),
                ..Default::default()
            });
            pass.set_bind_group(0, &ready.main_globals, &[]);
            let blended = ready.draws.partition_point(|draw| !draw.surface.blend);
            let (solid, blended) = ready.draws.split_at(blended);
            for (surface, pipeline) in &ready.main {
                if !surface.blend {
                    pass.set_pipeline(pipeline);
                    ready.draw(
                        &mut pass,
                        solid.iter().filter(|draw| draw.surface == *surface),
                    );
                }
            }
            if let Some(sky) = &ready.sky {
                pass.set_pipeline(sky);
                pass.draw(0..3, 0..1);
            }
            // From back to front, each over what is behind it.
            let far = |draw: &&Draw| -seen.view.transform_point3(draw.middle).z;
            let mut blended: Vec<&Draw> = blended.iter().collect();
            blended.sort_by(|a, b| far(b).total_cmp(&far(a)));
            for draw in blended {
                if let Some(pipeline) = ready.main.get(&draw.surface) {
                    pass.set_pipeline(pipeline);
                    ready.draw(&mut pass, std::iter::once(draw));
                }
            }
        }
        if let (Some(copy), Some((_, group))) = (&ready.copy, &targets.picture) {
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("copy"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view,
                    depth_slice: None,
                    resolve_target: None,
                    ops: Default::default(),
                })],
                ..Default::default()
            });
            pass.set_pipeline(&copy.pipeline);
            pass.set_bind_group(0, group, &[]);
            pass.draw(0..3, 0..1);
        }
        ready.queue.submit(Some(encoder.finish()));
        if let Some(ready) = &mut self.ready {
            ready.shadow_drawn = true;
        }
        Next::Idle
    }
}

/// What the picture starts with, as its format has it.
fn clear_color(sky: &Sky, linear: bool) -> wgpu::Color {
    let Sky::Color(color) = sky else {
        return wgpu::Color::BLACK;
    };
    let color = Rgba::from(*color);
    let channel = |value: f32| {
        let value = f64::from(value);
        match (linear, value <= 0.04045) {
            (false, _) => value,
            (true, true) => value / 12.92,
            (true, false) => ((value + 0.055) / 1.055).powf(2.4),
        }
    };
    wgpu::Color {
        r: channel(color.r),
        g: channel(color.g),
        b: channel(color.b),
        a: 1.,
    }
}
