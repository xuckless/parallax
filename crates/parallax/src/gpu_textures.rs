//! Frames drawn with wgpu on GPUI's own device, shown as [live images](gpui::LiveImage) without a copy
//! (docs/gpu-textures.md, behind the `gpu-textures` feature): in paint order, with rounded corners, clips, transforms and
//! opacity, and with glass over them.
//!
//! ```no_run
//! use parallax::gpu_textures::{GpuRing, GpuTarget, gpu_share, wgpu};
//! use parallax::gpui::{LiveImage, LiveImageTexels, Window};
//!
//! # fn draw(_: &wgpu::Device, _: &GpuTarget) -> [wgpu::CommandBuffer; 0] { [] }
//! fn start(picture: LiveImage, window: &Window) -> Result<(), Box<dyn std::error::Error>> {
//!     let Some(share) = gpu_share(window) else { return Ok(()) }; // Direct3D 11, or no device just now
//!     let mut ring = GpuRing::new(share.clone(), picture, LiveImageTexels::Encoded)?;
//!     ring.show([640, 400], |target| draw(share.device(), target))?; // once per new frame, on any thread
//!     Ok(())
//! }
//! ```
//!
//! A frame shows only in windows that draw with the device it was made for: every window on Linux, Android and WebGPU,
//! **only the share's own window on macOS, iOS and WebGL2**. Elsewhere it draws nothing and the log says so once.

#[cfg_attr(
    any(target_os = "linux", target_os = "android", target_family = "wasm"),
    path = "gpu_textures/wgpu_targets.rs"
)]
#[cfg_attr(
    any(target_os = "macos", target_os = "ios"),
    path = "gpu_textures/apple.rs"
)]
#[cfg_attr(target_os = "windows", path = "gpu_textures/none.rs")]
mod host;

use std::{
    sync::Arc,
    task::{Context, Poll, Waker},
};

use gpui::{LiveImage, LiveImageError, LiveImageFrame, LiveImageTexels, Window};
pub use host::wgpu;

/// The GPU a window draws with, as wgpu has it. Clones are the same device, and any thread may use one.
///
/// The device is GPUI's. Never call `Device::destroy`, `set_device_lost_callback` or `on_uncaptured_error` on it, nor wait
/// for the GPU (`poll` with `Wait`) on the window's thread. Work done outside [`GpuRing::show`] that fails counts as GPUI's
/// own error, and a shader that hangs resets the GPU for the whole app (docs/gpu-textures.md).
#[derive(Clone)]
pub struct GpuShare {
    adapter: wgpu::Adapter,
    device: wgpu::Device,
    queue: wgpu::Queue,
    host: host::Host,
}

/// The GPU `window` draws with now. `None` on Direct3D 11, and for a moment on any target: after the device was lost, or
/// while the window has no surface. [`Window::on_gpu_share_changed`] calls when the answer changes: drop what was made with
/// the old share and ask again.
///
/// On macOS and iOS this wraps GPUI's Metal device, a few milliseconds of work: keep the answer.
pub fn gpu_share(window: &Window) -> Option<GpuShare> {
    host::share(window)
}

impl GpuShare {
    pub fn adapter(&self) -> &wgpu::Adapter {
        &self.adapter
    }

    pub fn device(&self) -> &wgpu::Device {
        &self.device
    }

    pub fn queue(&self) -> &wgpu::Queue {
        &self.queue
    }
}

/// Why there is no frame.
#[derive(Debug, thiserror::Error)]
#[non_exhaustive]
pub enum GpuTextureError {
    /// Every texture is still shown or being drawn: leave this frame out, or give the ring one more texture for each further
    /// window that shows the picture ([`GpuRing::textures`]).
    #[error("all {textures} textures are in use")]
    NoTextureFree { textures: usize },
    /// The device was lost, and the picture is empty: [`Window::on_gpu_share_changed`] calls once there is another.
    #[error("the GPU device was lost")]
    DeviceLost,
    #[error("a texture of {width}x{height} pixels; each side takes 1 to {max}")]
    Size { width: u32, height: u32, max: u32 },
    /// The GPU can't draw into this format, or a live image can't read it.
    #[error("no live image texture of {0:?} here")]
    Format(wgpu::TextureFormat),
    /// What GPUI says of the texture.
    #[error("the texture can't be shown: {0}")]
    Unusable(String),
    #[error(transparent)]
    Frame(#[from] LiveImageError),
    /// wgpu refused what the frame's drawing did (validation, memory or an internal error).
    #[error("the GPU refused the frame: {0}")]
    Gpu(#[source] wgpu::Error),
}

/// The textures the frames of one picture are drawn into, one after the other: one is written again only once no window
/// shows it or reads it. It makes them as it needs them and never more than [`GpuRing::textures`].
///
/// A ring goes to any thread, and each draws on the one it is called from.
pub struct GpuRing {
    share: GpuShare,
    picture: LiveImage,
    texels: LiveImageTexels,
    storage: wgpu::TextureFormat,
    format: wgpu::TextureFormat,
    textures: usize,
    slots: Vec<Slot>,
}

struct Slot {
    texture: wgpu::Texture,
    view: wgpu::TextureView,
    /// Frames of it hold clones: it is free when this is the only one.
    shared: Arc<host::Shared>,
}

/// What a frame is drawn into.
pub struct GpuTarget<'a> {
    pub texture: &'a wgpu::Texture,
    /// All of it, in [`GpuRing::format`].
    pub view: &'a wgpu::TextureView,
    pub size: [u32; 2],
}

/// Enough for one window: the frame shown, the one the window still holds, and the one being drawn.
const TEXTURES: usize = 3;

impl GpuRing {
    /// A ring of RGBA textures on `share` for `picture`: 8 bits a channel for [`LiveImageTexels::Encoded`], half floats for
    /// [`LiveImageTexels::Linear`].
    pub fn new(
        share: GpuShare,
        picture: LiveImage,
        texels: LiveImageTexels,
    ) -> Result<Self, GpuTextureError> {
        let storage = match texels {
            LiveImageTexels::Encoded => wgpu::TextureFormat::Rgba8Unorm,
            LiveImageTexels::Linear { .. } => wgpu::TextureFormat::Rgba16Float,
        };
        let usages = share
            .adapter
            .get_texture_format_features(storage)
            .allowed_usages;
        if !usages.contains(USAGE) {
            return Err(GpuTextureError::Format(storage));
        }
        let views = share.adapter.get_downlevel_capabilities().flags;
        let format = match views.contains(wgpu::DownlevelFlags::VIEW_FORMATS) {
            true => storage.add_srgb_suffix(),
            false => storage,
        };
        Ok(Self {
            share,
            picture,
            texels,
            storage,
            format,
            textures: TEXTURES,
            slots: Vec::new(),
        })
    }

    /// How many textures it has at most, 2 or more; 3 to start with. A picture shown in several windows takes one more
    /// for each further window, as a hidden window keeps the frame it drew last.
    pub fn textures(mut self, textures: usize) -> Self {
        self.textures = textures.max(2);
        self
    }

    /// The format of [`GpuTarget::view`], for pipelines. With [`LiveImageTexels::Encoded`] an sRGB one, into which a shader
    /// writes linear light as usual; but WebGL2 has no such view, and there it is `Rgba8Unorm` and the shader encodes
    /// ([`GpuRing::takes_linear_light`] tells).
    pub fn format(&self) -> wgpu::TextureFormat {
        self.format
    }

    /// Whether a shader writes linear light into a target; if not, the sRGB encoded colour.
    pub fn takes_linear_light(&self) -> bool {
        self.format != wgpu::TextureFormat::Rgba8Unorm
    }

    /// Draws a frame of `size` pixels and shows it in the picture: `record` gives the commands that draw all of the target
    /// (or none, having submitted them itself), and they are submitted before the frame is shown. Colour is premultiplied by
    /// alpha. After an error the picture keeps the frame it has, but for a lost device, which leaves it none.
    ///
    /// What wgpu refuses in `record` and in the submit is the error here and never GPUI's. A browser's WebGPU answers
    /// later than this returns: there it is logged, and the frame shows what the texture held.
    pub fn show<Commands: IntoIterator<Item = wgpu::CommandBuffer>>(
        &mut self,
        size: [u32; 2],
        record: impl FnOnce(&GpuTarget<'_>) -> Commands,
    ) -> Result<(), GpuTextureError> {
        let drawn = match self.share.host.device_lost() {
            true => Err(GpuTextureError::DeviceLost),
            false => self.draw(size, record),
        };
        if self.share.host.device_lost() {
            // GPUI notices the loss as it presents, which may be only because of this picture: emptying it wakes its windows.
            self.picture.clear();
            return Err(GpuTextureError::DeviceLost);
        }
        self.picture.show(drawn?);
        Ok(())
    }

    fn draw<Commands: IntoIterator<Item = wgpu::CommandBuffer>>(
        &mut self,
        size: [u32; 2],
        record: impl FnOnce(&GpuTarget<'_>) -> Commands,
    ) -> Result<LiveImageFrame, GpuTextureError> {
        let device = &self.share.device;
        let max = device.limits().max_texture_dimension_2d;
        let [width, height] = size;
        if size.iter().any(|side| !(1..=max).contains(side)) {
            return Err(GpuTextureError::Size { width, height, max });
        }
        // Per thread and nested, so they are popped here, last first, whatever `record` does.
        let scopes = [
            wgpu::ErrorFilter::Internal,
            wgpu::ErrorFilter::OutOfMemory,
            wgpu::ErrorFilter::Validation,
        ]
        .map(|filter| device.push_error_scope(filter));
        let drawn = self.free_slot(size).map(|slot| {
            let slot = &self.slots[slot];
            let commands = record(&GpuTarget {
                texture: &slot.texture,
                view: &slot.view,
                size,
            });
            self.share.queue.submit(commands);
            slot
        });
        let mut refused = None;
        for scope in scopes.into_iter().rev() {
            refused = answer(scope.pop()).or(refused);
        }
        match (drawn, refused) {
            (Err(error), _) => Err(error),
            (_, Some(error)) => Err(GpuTextureError::Gpu(error)),
            (Ok(slot), None) => Ok(host::frame(&slot.shared, self.texels)?),
        }
    }

    /// The index of a texture of `size` nobody else holds: one it has, or a new one in place of a free one of another
    /// size or while there is room.
    fn free_slot(&mut self, size: [u32; 2]) -> Result<usize, GpuTextureError> {
        let mut other_size = None;
        for (index, slot) in self.slots.iter_mut().enumerate() {
            if Arc::get_mut(&mut slot.shared).is_some() {
                if [slot.texture.width(), slot.texture.height()] == size {
                    return Ok(index);
                }
                other_size = Some(index);
            }
        }
        if other_size.is_none() && self.slots.len() >= self.textures {
            return Err(GpuTextureError::NoTextureFree {
                textures: self.textures,
            });
        }
        let slot = self.new_slot(size)?;
        match other_size {
            Some(index) => {
                self.slots[index] = slot;
                Ok(index)
            }
            None => {
                self.slots.push(slot);
                Ok(self.slots.len() - 1)
            }
        }
    }

    fn new_slot(&self, [width, height]: [u32; 2]) -> Result<Slot, GpuTextureError> {
        let views = [self.format];
        let texture = self.share.device.create_texture(&wgpu::TextureDescriptor {
            label: Some("parallax gpu texture"),
            size: wgpu::Extent3d {
                width,
                height,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: self.storage,
            usage: USAGE,
            view_formats: match self.format == self.storage {
                true => &[],
                false => &views,
            },
            texture_binding_view_dimension: None,
        });
        let view = texture.create_view(&wgpu::TextureViewDescriptor {
            format: Some(self.format),
            ..Default::default()
        });
        Ok(Slot {
            shared: Arc::new(self.share.host.shared(&texture)?),
            texture,
            view,
        })
    }
}

/// Drawn into or copied into, and read by GPUI.
const USAGE: wgpu::TextureUsages = wgpu::TextureUsages::RENDER_ATTACHMENT
    .union(wgpu::TextureUsages::TEXTURE_BINDING)
    .union(wgpu::TextureUsages::COPY_DST);

/// What an error scope caught. wgpu itself answers at once; a browser's WebGPU does later, and then it is logged.
fn answer(scope: impl Future<Output = Option<wgpu::Error>> + 'static) -> Option<wgpu::Error> {
    #[cfg(not(target_family = "wasm"))]
    let mut scope = std::pin::pin!(scope);
    #[cfg(target_family = "wasm")]
    let mut scope = Box::pin(scope);
    match scope.as_mut().poll(&mut Context::from_waker(Waker::noop())) {
        Poll::Ready(error) => error,
        Poll::Pending => {
            #[cfg(target_family = "wasm")]
            wasm_bindgen_futures::spawn_local(async {
                if let Some(error) = scope.await {
                    log::error!("the GPU refused a frame: {error}");
                }
            });
            None
        }
    }
}
