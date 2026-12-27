//! `--gpu`: a triangle the app draws with wgpu on GPUI's own device, shown as a live image (docs/gpu-textures.md): an
//! element and panes of glass lie over it, and a second element shows the same picture turned, clipped and see-through.
//! There is no native view here, and GPUI draws no frame of its own while the triangle turns.

use std::{cell::Cell, rc::Rc, time::Duration};

use parallax::{
    gpu_textures::{GpuRing, GpuShare, GpuTextureError, gpu_share, wgpu},
    gpui::{
        BackdropMaterial, Context, IntoElement, LiveImage, LiveImageTexels, Render, Subscription,
        Task, Window, canvas, div, live_image, prelude::*, px, radians, rgb, rgba,
    },
};
use web_time::Instant;

/// The picture's size, in pixels.
const PICTURE: [u32; 2] = [960, 600];
const FRAME: Duration = Duration::from_micros(16_667);

/// What draws the triangle: the pipelines and the ring, all of one share.
struct Triangle {
    share: GpuShare,
    ring: GpuRing,
    pipelines: [wgpu::RenderPipeline; 2],
    uniforms: wgpu::Buffer,
    group: wgpu::BindGroup,
}

impl Triangle {
    fn new(share: GpuShare, picture: LiveImage) -> Result<Self, GpuTextureError> {
        let ring = GpuRing::new(share.clone(), picture, LiveImageTexels::Encoded)?;
        let device = share.device();
        let shader = device.create_shader_module(wgpu::include_wgsl!("gpu.wgsl"));
        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("triangle"),
            entries: &[wgpu::BindGroupLayoutEntry {
                binding: 0,
                visibility: wgpu::ShaderStages::VERTEX_FRAGMENT,
                ty: wgpu::BindingType::Buffer {
                    ty: wgpu::BufferBindingType::Uniform,
                    has_dynamic_offset: false,
                    min_binding_size: None,
                },
                count: None,
            }],
        });
        let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("triangle"),
            bind_group_layouts: &[Some(&layout)],
            immediate_size: 0,
        });
        let pipelines = ["vs_background", "vs_triangle"].map(|vertex| {
            device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                label: Some(vertex),
                layout: Some(&pipeline_layout),
                vertex: wgpu::VertexState {
                    module: &shader,
                    entry_point: Some(vertex),
                    compilation_options: Default::default(),
                    buffers: &[],
                },
                fragment: Some(wgpu::FragmentState {
                    module: &shader,
                    entry_point: Some("fs_main"),
                    compilation_options: Default::default(),
                    targets: &[Some(ring.format().into())],
                }),
                primitive: Default::default(),
                depth_stencil: None,
                multisample: Default::default(),
                multiview_mask: None,
                cache: None,
            })
        });
        let uniforms = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("triangle"),
            size: 16,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        Ok(Self {
            group: device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("triangle"),
                layout: &layout,
                entries: &[wgpu::BindGroupEntry {
                    binding: 0,
                    resource: uniforms.as_entire_binding(),
                }],
            }),
            share,
            ring,
            pipelines,
            uniforms,
        })
    }

    /// Shows the frame at `time`.
    fn show(&mut self, time: Duration) -> Result<(), GpuTextureError> {
        let [width, height] = PICTURE;
        let encode = f32::from(!self.ring.takes_linear_light());
        let uniforms = [time.as_secs_f32(), width as f32 / height as f32, encode, 0.];
        self.ring.show(PICTURE, |target| {
            let bytes: Vec<u8> = uniforms
                .iter()
                .flat_map(|value| value.to_ne_bytes())
                .collect();
            self.share.queue().write_buffer(&self.uniforms, 0, &bytes);
            let mut encoder = self
                .share
                .device()
                .create_command_encoder(&Default::default());
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("triangle"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: target.view,
                    depth_slice: None,
                    resolve_target: None,
                    ops: Default::default(),
                })],
                ..Default::default()
            });
            for pipeline in &self.pipelines {
                pass.set_pipeline(pipeline);
                pass.set_bind_group(0, &self.group, &[]);
                pass.draw(0..3, 0..1);
            }
            drop(pass);
            [encoder.finish()]
        })
    }
}

pub struct GpuScene {
    picture: LiveImage,
    /// `None` where the window shares no GPU, now or at all.
    triangle: Option<Triangle>,
    start: Instant,
    gpui_frames: Rc<Cell<u64>>,
    _share_changed: Subscription,
    _frames: Task<()>,
}

impl GpuScene {
    /// `seconds`: quit after this many.
    pub fn new(seconds: Option<u64>, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let this = cx.weak_entity();
        let share_changed = window.on_gpu_share_changed(move |window, cx| {
            log::info!("gpu: the window's GPU changed");
            this.update(cx, |this, cx| {
                this.triangle = triangle(&this.picture, window);
                cx.notify();
            })
            .ok();
        });
        let gpui_frames = Rc::new(Cell::new(0));
        let picture = LiveImage::new();
        Self {
            triangle: triangle(&picture, window),
            picture,
            start: Instant::now(),
            _frames: Self::run(seconds, gpui_frames.clone(), cx),
            gpui_frames,
            _share_changed: share_changed,
        }
    }

    /// A new frame 60 times a second, and a line of counts each second.
    fn run(seconds: Option<u64>, gpui_frames: Rc<Cell<u64>>, cx: &mut Context<Self>) -> Task<()> {
        cx.spawn(async move |this, cx| {
            let (mut shown, mut gpui_before, mut second) = (0, 0, 0);
            loop {
                let drawn = this.update(cx, |this, _| {
                    let time = this.start.elapsed();
                    let triangle = this.triangle.as_mut()?;
                    match triangle.show(time) {
                        Ok(()) => shown += 1,
                        Err(error) => log::warn!("gpu: no frame: {error}"),
                    }
                    Some(())
                });
                let Ok(_) = drawn else { return };
                let Ok(elapsed) = this.update(cx, |this, _| this.start.elapsed().as_secs()) else {
                    return;
                };
                if elapsed > second {
                    second = elapsed;
                    let gpui = gpui_frames.get();
                    log::info!(
                        "gpu: frames/s {shown}, gpui frames/s {}",
                        gpui - gpui_before
                    );
                    (shown, gpui_before) = (0, gpui);
                    if seconds == Some(second) {
                        return cx.update(|cx| cx.quit());
                    }
                }
                cx.background_executor().timer(FRAME).await;
            }
        })
    }
}

fn triangle(picture: &LiveImage, window: &Window) -> Option<Triangle> {
    let share = gpu_share(window)?;
    log::info!("gpu: drawing with {:?}", share.adapter().get_info());
    Triangle::new(share, picture.clone())
        .inspect_err(|error| log::error!("gpu: {error}"))
        .ok()
}

impl Render for GpuScene {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let counted = self.gpui_frames.clone();
        let pane = |material: BackdropMaterial, label: &'static str| {
            div()
                .absolute()
                .w(px(150.))
                .h(px(100.))
                .rounded(px(24.))
                .p_3()
                .text_sm()
                .backdrop(material)
                .child(label)
        };
        let status = match self.triangle {
            Some(_) => "wgpu on GPUI's device",
            None => "this window shares no GPU",
        };
        div()
            .size_full()
            .bg(rgb(0x202020))
            .text_color(rgb(0xffffff))
            .p_4()
            .pt_12()
            .flex()
            .flex_col()
            .items_center()
            .gap_4()
            .child(status)
            .child(
                div()
                    .relative()
                    .w_full()
                    .max_w(px(640.))
                    .h(px(400.))
                    .child(live_image(&self.picture).size_full().rounded(px(28.)))
                    .child(
                        div()
                            .absolute()
                            .left(px(24.))
                            .top(px(24.))
                            .p_2()
                            .rounded(px(8.))
                            .bg(rgba(0x2050d0a0))
                            .child("GPUI over it"),
                    )
                    .child(
                        pane(
                            BackdropMaterial::clear().bezel(26.).depth(34.),
                            "clear glass",
                        )
                        .left(px(90.))
                        .top(px(150.)),
                    )
                    .child(
                        pane(BackdropMaterial::frosted(12.), "frosted glass")
                            .right(px(130.))
                            .bottom(px(60.)),
                    ),
            )
            .child(
                // The same picture again: cut by its parent's corners, turned and half see-through.
                div()
                    .w(px(240.))
                    .h(px(110.))
                    .rounded(px(40.))
                    .overflow_hidden()
                    .bg(rgb(0xffffff))
                    .child(
                        live_image(&self.picture)
                            .size_full()
                            .opacity(0.5)
                            .rotate(radians(0.12)),
                    ),
            )
            .child(
                canvas(
                    |_, _, _| {},
                    move |_, (), _, _| counted.set(counted.get() + 1),
                )
                .absolute()
                .size_0(),
            )
    }
}
