//! The viewport's wgpu side: one instance, adapter and device per viewport, and the surface on its view, configured
//! for the element's size and handed to the renderer each frame.

use std::pin::pin;
use std::sync::Arc;
use std::task::{Context, Poll, Waker};
use std::time::Duration;

use web_time::Instant;

use crate::frame::{FrameClock, SurfaceSize};
use crate::host::{Drawable, Event, Host};
use crate::{Error, Next, Renderer};

/// Present modes in order of preference; every surface offers `Fifo`. Never `Immediate`: on Metal it turns display
/// sync off and the 3D tears. GPUI's frames already set the pace, so `Mailbox` (newest frame, no wait) comes first.
const PRESENT_MODES: [wgpu::PresentMode; 2] = [wgpu::PresentMode::Mailbox, wgpu::PresentMode::Fifo];

/// How long an occluded window waits before it draws again. GPUI tells no visibility change, so this is a cheap
/// backoff instead of a frame each vsync.
pub const OCCLUDED_RETRY: Duration = Duration::from_millis(250);

/// What one frame did, and so when the next comes.
#[derive(Debug)]
pub enum Drawn {
    Presented(Next),
    /// Nothing to draw into until the host's surface changes ([`Event::Surface`]): Android before layout or while
    /// hidden, or a surface wgpu refused.
    Waiting,
    /// The swap chain skipped this frame: draw on the next.
    Again,
    /// The window is occluded: try again after [`OCCLUDED_RETRY`].
    Later,
    Failed(Error),
}

/// The viewport's surface, shared with its host: Android's `surfaceDestroyed` must drop it before it returns.
/// `Empty → Made → Ready` (`Made`: start's surface, made before the device); `Ready → Empty` when it is lost or the
/// platform takes it; `Refused` when wgpu refuses it, until the platform's next surface.
pub enum Slot {
    Empty,
    Made(Drawable),
    Ready(Surface),
    Refused,
}

pub struct Surface {
    drawable: Drawable,
    config: wgpu::SurfaceConfiguration,
    /// The format the renderer draws in: `config.format`, or its sRGB view.
    format: wgpu::TextureFormat,
    /// The size `config` was last applied at; `None` until it is, and again when wgpu asks for a reconfigure.
    configured: Option<SurfaceSize>,
}

pub struct Gpu {
    instance: wgpu::Instance,
    adapter: wgpu::Adapter,
    info: wgpu::AdapterInfo,
    device: wgpu::Device,
    queue: wgpu::Queue,
    /// The format the renderer was set up for, once it was.
    format: Option<wgpu::TextureFormat>,
}

/// An instance for `backends`: WebGPU only where the browser really has it (else WebGL2), as gpui_web does.
pub async fn instance(backends: wgpu::Backends) -> wgpu::Instance {
    #[cfg(all(target_os = "ios", target_abi = "sim"))]
    if let Some(instance) = simulator_instance() {
        return instance;
    }
    wgpu::util::new_instance_with_webgpu_detection(wgpu::InstanceDescriptor {
        backends,
        ..wgpu::InstanceDescriptor::new_without_display_handle()
    })
    .await
}

/// Metal in the iOS simulator. wgpu 31 tries indirect command buffers on every device it opens, which aborts there; only
/// this flag skips that, set on wgpu-hal's instance alone: wgpu itself would then refuse the simulator's GPU.
#[cfg(all(target_os = "ios", target_abi = "sim"))]
fn simulator_instance() -> Option<wgpu::Instance> {
    use wgpu::hal::{self, Instance as _, api::Metal};
    let descriptor = hal::InstanceDescriptor {
        name: "parallax-3d",
        flags: wgpu::InstanceFlags::STRICT_WEBGPU_COMPLIANCE,
        memory_budget_thresholds: Default::default(),
        backend_options: Default::default(),
        telemetry: None,
        display: None,
    };
    // SAFETY: a Metal instance holds nothing but its flags, and wgpu owns it from here on.
    unsafe {
        hal::metal::Instance::init(&descriptor).map(|made| wgpu::Instance::from_hal::<Metal>(made))
    }
    .inspect_err(|error| log::error!("3d: {error}"))
    .ok()
}

impl Gpu {
    /// An adapter that can present to `surface` (any adapter while the platform has none yet) and its device, with
    /// wgpu's portable limits raised to what the adapter allows for texture sizes, as wgpu's examples ask. Errors no
    /// scope catches are logged; a lost device is sent as [`Event::DeviceLost`].
    pub async fn open(
        instance: wgpu::Instance,
        surface: Option<&wgpu::Surface<'static>>,
        events: async_channel::Sender<Event>,
    ) -> Result<Self, Error> {
        let adapter = instance
            .request_adapter(&wgpu::RequestAdapterOptions {
                power_preference: wgpu::PowerPreference::HighPerformance,
                compatible_surface: surface,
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
        device.on_uncaptured_error(Arc::new(|error| log::error!("3d: {error}")));
        // reason → whether the viewport hears of it: `Destroyed` is the viewport dropping its own device.
        device.set_device_lost_callback(move |reason, message| match reason {
            wgpu::DeviceLostReason::Unknown => {
                events.try_send(Event::DeviceLost(message)).ok();
            }
            wgpu::DeviceLostReason::Destroyed => {}
        });
        Ok(Self {
            instance,
            info: adapter.get_info(),
            adapter,
            device,
            queue,
            format: None,
        })
    }

    pub fn adapter_info(&self) -> &wgpu::AdapterInfo {
        &self.info
    }

    /// The largest surface side the device takes.
    pub fn max_size(&self) -> u32 {
        self.device.limits().max_texture_dimension_2d
    }

    /// One frame at `size`: the slot follows the platform's surface (made, configured or refused), and the renderer
    /// draws into it.
    pub fn draw(
        &mut self,
        slot: &mut Slot,
        host: &mut Host,
        size: SurfaceSize,
        renderer: &mut dyn Renderer,
        clock: &mut FrameClock,
    ) -> Drawn {
        // slot × platform → the slot to draw with; one step at a time, so a new surface is drawn the frame it comes.
        *slot = match std::mem::replace(slot, Slot::Empty) {
            Slot::Empty if host.ready() => match host.create_surface(&self.instance) {
                Ok(drawable) => Slot::Made(drawable),
                Err(error) => {
                    log::error!("3d: {error}");
                    Slot::Refused
                }
            },
            same => same,
        };
        *slot = match std::mem::replace(slot, Slot::Empty) {
            Slot::Made(drawable) => match self.configuration(drawable) {
                Ok(surface) => Slot::Ready(surface),
                Err(error) => return Drawn::Failed(error),
            },
            same => same,
        };
        let Slot::Ready(surface) = slot else {
            return Drawn::Waiting;
        };
        if self.format != Some(surface.format) {
            renderer.init(&self.device, &self.queue, surface.format);
            self.format = Some(surface.format);
        }
        if surface.configured != Some(size) {
            let first = surface.configured.is_none();
            if let Err(error) = self.configure(surface, size) {
                log::error!("3d: {error}");
                *slot = Slot::Refused;
                return Drawn::Waiting;
            }
            if first {
                host.surface_configured();
            }
            renderer.resize(size);
        }
        // texture → this frame, and the size the surface stays configured at (wgpu's CurrentSurfaceTexture docs say
        // how to handle each).
        let (texture, keep) = match surface.drawable.surface.get_current_texture() {
            wgpu::CurrentSurfaceTexture::Success(texture) => (texture, Some(size)),
            wgpu::CurrentSurfaceTexture::Suboptimal(texture) => (texture, None),
            wgpu::CurrentSurfaceTexture::Timeout => return Drawn::Again,
            wgpu::CurrentSurfaceTexture::Occluded => return Drawn::Later,
            wgpu::CurrentSurfaceTexture::Outdated => {
                surface.configured = None;
                return Drawn::Again;
            }
            wgpu::CurrentSurfaceTexture::Lost => {
                *slot = Slot::Empty;
                return Drawn::Again;
            }
            wgpu::CurrentSurfaceTexture::Validation => {
                return Drawn::Failed(Error::Surface(
                    "the surface texture failed validation".into(),
                ));
            }
        };
        let view = texture.texture.create_view(&wgpu::TextureViewDescriptor {
            format: Some(surface.format),
            ..Default::default()
        });
        let (time, next_clock) = clock.tick(Instant::now());
        *clock = next_clock;
        let next = renderer.render(&view, time);
        self.queue.present(texture);
        surface.configured = keep;
        Drawn::Presented(next)
    }

    /// `drawable`'s configuration: the adapter's preferred format, viewed as sRGB where the adapter can view a surface
    /// in another format (as wgpu's examples do; WebGL2 may not), presented in the first of `PRESENT_MODES` it
    /// offers. An error when the adapter cannot present to it at all: the viewport fails.
    fn configuration(&self, drawable: Drawable) -> Result<Surface, Error> {
        let mut config = drawable
            .surface
            .get_default_config(&self.adapter, 1, 1)
            .ok_or_else(|| Error::Surface(format!("{:?} cannot present to it", self.info.name)))?;
        let srgb = config.format.add_srgb_suffix();
        let views = self
            .adapter
            .get_downlevel_capabilities()
            .flags
            .contains(wgpu::DownlevelFlags::SURFACE_VIEW_FORMATS);
        let format = if views && srgb != config.format {
            config.view_formats = vec![srgb];
            srgb
        } else {
            config.format
        };
        let offered = drawable
            .surface
            .get_capabilities(&self.adapter)
            .present_modes;
        config.present_mode = PRESENT_MODES
            .into_iter()
            .find(|mode| offered.contains(mode))
            .unwrap_or(wgpu::PresentMode::Fifo);
        Ok(Surface {
            drawable,
            config,
            format,
            configured: None,
        })
    }

    /// Applies `surface`'s configuration at `size`, in an error scope so a refusal is this surface's rather than an
    /// uncaught error. Native wgpu answers the scope at once; a browser's WebGPU answers later, in its console.
    fn configure(&self, surface: &mut Surface, size: SurfaceSize) -> Result<(), Error> {
        surface.config.width = size.width;
        surface.config.height = size.height;
        let scope = self.device.push_error_scope(wgpu::ErrorFilter::Validation);
        surface
            .drawable
            .surface
            .configure(&self.device, &surface.config);
        let popped = pin!(scope.pop()).poll(&mut Context::from_waker(Waker::noop()));
        surface.configured = Some(size);
        log::debug!(
            "3d: surface {}x{} {:?}",
            size.width,
            size.height,
            surface.config.present_mode
        );
        match popped {
            Poll::Ready(Some(error)) => Err(Error::Configure(error)),
            Poll::Ready(None) | Poll::Pending => Ok(()),
        }
    }
}
