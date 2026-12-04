//! The viewport's wgpu side: one instance, adapter and device per viewport, and the surface on its view, configured
//! for the element's size and handed to the renderer each frame.

use web_time::Instant;

use crate::frame::{FrameClock, SurfaceSize};
use crate::host::Host;
use crate::{Error, Next, Renderer};

/// Present modes in order of preference; every surface offers `Fifo`. Never `Immediate`: on Metal it turns display
/// sync off and the 3D tears. GPUI's frames already set the pace, so `Mailbox` (newest frame, no wait) comes first.
const PRESENT_MODES: [wgpu::PresentMode; 2] = [wgpu::PresentMode::Mailbox, wgpu::PresentMode::Fifo];

/// What one frame did.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum Drawn {
    Presented(Next),
    /// Nothing presented: no surface yet (Android before layout), or the swap chain skipped this frame.
    Waiting,
}

pub struct Gpu {
    instance: wgpu::Instance,
    adapter: wgpu::Adapter,
    info: wgpu::AdapterInfo,
    device: wgpu::Device,
    queue: wgpu::Queue,
    /// The view's surface, while the platform has one.
    surface: Option<Surface>,
    /// The format the renderer was set up for, once it was.
    format: Option<wgpu::TextureFormat>,
}

struct Surface {
    surface: wgpu::Surface<'static>,
    config: wgpu::SurfaceConfiguration,
    /// The size `config` was last applied at; `None` until the first frame configures it.
    configured: Option<SurfaceSize>,
}

/// An instance for `backends`: WebGPU only where the browser really has it (else WebGL2), as gpui_web does.
pub async fn instance(backends: wgpu::Backends) -> wgpu::Instance {
    wgpu::util::new_instance_with_webgpu_detection(wgpu::InstanceDescriptor {
        backends,
        ..wgpu::InstanceDescriptor::new_without_display_handle()
    })
    .await
}

impl Gpu {
    /// An adapter that can present to `surface` (any adapter while the platform has none yet) and its device, with
    /// wgpu's portable limits raised to what the adapter allows for texture sizes, as wgpu's examples ask.
    pub async fn open(
        instance: wgpu::Instance,
        surface: Option<wgpu::Surface<'static>>,
    ) -> Result<Self, Error> {
        let adapter = instance
            .request_adapter(&wgpu::RequestAdapterOptions {
                power_preference: wgpu::PowerPreference::HighPerformance,
                compatible_surface: surface.as_ref(),
                ..Default::default()
            })
            .await?;
        let (device, queue) = adapter
            .request_device(&wgpu::DeviceDescriptor {
                label: Some("parallax-3d"),
                required_limits: wgpu::Limits::downlevel_webgl2_defaults()
                    .using_resolution(adapter.limits()),
                ..Default::default()
            })
            .await?;
        let mut gpu = Self {
            instance,
            info: adapter.get_info(),
            adapter,
            device,
            queue,
            surface: None,
            format: None,
        };
        if let Some(surface) = surface {
            gpu.surface = Some(gpu.configuration(surface)?);
        }
        Ok(gpu)
    }

    pub fn adapter_info(&self) -> &wgpu::AdapterInfo {
        &self.info
    }

    /// The largest surface side the device takes.
    pub fn max_size(&self) -> u32 {
        self.device.limits().max_texture_dimension_2d
    }

    /// One frame at `size`: the surface follows the platform's (made, kept or dropped), is configured for the size,
    /// and the renderer draws into it.
    pub fn draw(
        &mut self,
        host: &mut Host,
        size: SurfaceSize,
        renderer: &mut dyn Renderer,
        clock: &mut FrameClock,
    ) -> Drawn {
        // (surface, platform surface live) → what to do. Android takes its surface away while hidden.
        match (self.surface.is_some(), host.poll()) {
            (true, false) => self.surface = None,
            (false, true) => match host
                .create_surface(&self.instance)
                .and_then(|surface| self.configuration(surface))
            {
                Ok(surface) => self.surface = Some(surface),
                Err(error) => log::error!("3d: {error}"),
            },
            (true, true) | (false, false) => {}
        }
        let Some(surface) = &mut self.surface else {
            return Drawn::Waiting;
        };
        let format = surface
            .config
            .view_formats
            .first()
            .copied()
            .unwrap_or(surface.config.format);
        if self.format != Some(format) {
            renderer.init(&self.device, &self.queue, format);
            self.format = Some(format);
            surface.configured = None;
        }
        if surface.configured != Some(size) {
            surface.config.width = size.width;
            surface.config.height = size.height;
            surface.surface.configure(&self.device, &surface.config);
            surface.configured = Some(size);
            log::debug!(
                "3d: surface {}x{} {:?}",
                size.width,
                size.height,
                surface.config.present_mode
            );
            renderer.resize(size);
        }
        // texture → what this frame does (wgpu's CurrentSurfaceTexture docs say how to handle each).
        let texture = match surface.surface.get_current_texture() {
            wgpu::CurrentSurfaceTexture::Success(texture)
            | wgpu::CurrentSurfaceTexture::Suboptimal(texture) => texture,
            wgpu::CurrentSurfaceTexture::Timeout | wgpu::CurrentSurfaceTexture::Occluded => {
                return Drawn::Waiting;
            }
            wgpu::CurrentSurfaceTexture::Outdated => {
                surface.configured = None;
                return Drawn::Waiting;
            }
            wgpu::CurrentSurfaceTexture::Lost => {
                self.surface = None;
                return Drawn::Waiting;
            }
            wgpu::CurrentSurfaceTexture::Validation => {
                log::error!("3d: the surface texture failed validation");
                return Drawn::Waiting;
            }
        };
        let view = texture.texture.create_view(&wgpu::TextureViewDescriptor {
            format: Some(format),
            ..Default::default()
        });
        let (time, next_clock) = clock.tick(Instant::now());
        *clock = next_clock;
        let next = renderer.render(&view, time);
        self.queue.present(texture);
        Drawn::Presented(next)
    }

    /// `surface`'s configuration: the adapter's preferred format, viewed as sRGB where the adapter can view a surface
    /// in another format (as wgpu's examples do; WebGL2 may not), presented in the first of `PRESENT_MODES` it offers.
    fn configuration(&self, surface: wgpu::Surface<'static>) -> Result<Surface, Error> {
        let mut config = surface
            .get_default_config(&self.adapter, 1, 1)
            .ok_or_else(|| {
                Error::Surface(format!(
                    "{:?} cannot present to it",
                    self.adapter_info().name
                ))
            })?;
        let srgb = config.format.add_srgb_suffix();
        let views = self
            .adapter
            .get_downlevel_capabilities()
            .flags
            .contains(wgpu::DownlevelFlags::SURFACE_VIEW_FORMATS);
        config.view_formats = if views && srgb != config.format {
            vec![srgb]
        } else {
            vec![]
        };
        let offered = surface.get_capabilities(&self.adapter).present_modes;
        config.present_mode = PRESENT_MODES
            .into_iter()
            .find(|mode| offered.contains(mode))
            .unwrap_or(wgpu::PresentMode::Fifo);
        Ok(Surface {
            surface,
            config,
            configured: None,
        })
    }
}
