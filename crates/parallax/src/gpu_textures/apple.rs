//! macOS and iOS: GPUI draws with Metal itself, so its device and queue are wrapped as wgpu ones. One queue takes both
//! sides' work, so a frame is drawn before the window reads it, with no fence.

use std::sync::Arc;

use gpui::{LiveImageError, LiveImageFrame, LiveImageTexels, Window};
use gpui_metal::MetalShare;
pub use gpui_metal::SharedTexture as Shared;
use objc2_metal::MTLDevice as _;
pub use wgpu;
use wgpu::hal::{self, Adapter as _, Instance as _, api::Metal};

use super::{GpuShare, GpuTextureError};

/// wgpu 31 tries indirect command buffers on every device it opens, which aborts in the iOS simulator; only this flag
/// skips that. It is set on wgpu-hal's instance alone: wgpu itself would then refuse the simulator's GPU.
const FLAGS: wgpu::InstanceFlags = if cfg!(target_abi = "sim") {
    wgpu::InstanceFlags::STRICT_WEBGPU_COMPLIANCE
} else {
    wgpu::InstanceFlags::empty()
};

#[derive(Clone)]
pub struct Host(MetalShare);

pub fn share(window: &Window) -> Option<GpuShare> {
    let share = window.gpu_share()?.downcast_ref::<MetalShare>()?.clone();
    wrap(share)
        .inspect_err(|error| log::error!("wgpu can't use the window's Metal device: {error}"))
        .ok()
}

fn wrap(share: MetalShare) -> Result<GpuShare, String> {
    let descriptor = hal::InstanceDescriptor {
        name: "GPUI",
        flags: FLAGS,
        memory_budget_thresholds: Default::default(),
        backend_options: Default::default(),
        telemetry: None,
        display: None,
    };
    // SAFETY: a Metal instance holds nothing but its flags.
    let instance =
        unsafe { hal::metal::Instance::init(&descriptor) }.map_err(|error| error.to_string())?;
    let id = share.device.registryID();
    // SAFETY: as above.
    let adapter = unsafe { instance.enumerate_adapters(None) }
        .into_iter()
        .find(|exposed| exposed.adapter.raw_device().registryID() == id)
        .ok_or("no wgpu adapter of that device")?;
    // SAFETY: the adapter is of the very instance the wgpu one is made of.
    let adapter = unsafe {
        wgpu::Instance::from_hal::<Metal>(instance).create_adapter_from_hal::<Metal>(adapter)
    };
    let limits = wgpu::Limits::downlevel_defaults().using_resolution(adapter.limits());
    let features = wgpu::Features::empty();
    // SAFETY: the adapter's Metal device is the window's (the same registry id), `queue` is a queue of it, no feature is
    // claimed and the limits are the adapter's or lower. Metal reference counts both, so neither side frees the other's.
    let (device, queue) = unsafe {
        let mut open = adapter
            .as_hal::<Metal>()
            .ok_or("the adapter is not Metal's")?
            .open(features, &limits, &wgpu::MemoryHints::default())
            .map_err(|error| error.to_string())?;
        open.queue = hal::metal::Queue::queue_from_raw(share.queue.clone(), 1.);
        adapter.create_device_from_hal::<Metal>(
            open,
            &wgpu::DeviceDescriptor {
                label: Some("GPUI's Metal device"),
                required_features: features,
                required_limits: limits,
                ..Default::default()
            },
        )
    }
    .map_err(|error| error.to_string())?;
    // wgpu's own default panics. GPUI draws nothing with this device, so an error outside `GpuRing::show` is only logged.
    device.on_uncaptured_error(Arc::new(|error| {
        log::error!("GPU error of a texture's maker: {error}")
    }));
    Ok(GpuShare {
        adapter,
        device,
        queue,
        host: Host(share),
    })
}

impl Host {
    /// Metal tells of no lost device.
    pub fn device_lost(&self) -> bool {
        false
    }

    pub fn shared(&self, texture: &wgpu::Texture) -> Result<Shared, GpuTextureError> {
        // SAFETY: the Metal texture is only retained, by GPUI, which reads it.
        let raw = unsafe { texture.as_hal::<Metal>() }
            .ok_or_else(|| GpuTextureError::Unusable("it is not Metal's".into()))?;
        self.0
            .texture(raw.raw_handle())
            .map_err(|error| GpuTextureError::Unusable(error.to_string()))
    }
}

pub fn frame(
    texture: &Arc<Shared>,
    texels: LiveImageTexels,
) -> Result<LiveImageFrame, LiveImageError> {
    texture.frame(texels)
}
