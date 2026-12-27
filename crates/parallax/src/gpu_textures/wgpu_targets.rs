//! Linux, Android and the web: GPUI draws with wgpu, so its device is handed out as it is.

use std::sync::Arc;

use gpui::{LiveImageError, LiveImageFrame, LiveImageTexels, Window};
use gpui_wgpu::WgpuShare;
pub use gpui_wgpu::{SharedTexture as Shared, wgpu};

use super::{GpuShare, GpuTextureError};

#[derive(Clone)]
pub struct Host(WgpuShare);

pub fn share(window: &Window) -> Option<GpuShare> {
    let share = window.gpu_share()?.downcast_ref::<WgpuShare>()?.clone();
    Some(GpuShare {
        adapter: share.adapter.clone(),
        device: share.device.clone(),
        queue: share.queue.clone(),
        host: Host(share),
    })
}

impl Host {
    pub fn device_lost(&self) -> bool {
        self.0.device_lost()
    }

    pub fn shared(&self, texture: &wgpu::Texture) -> Result<Shared, GpuTextureError> {
        self.0
            .texture(texture.clone())
            .map_err(|error| GpuTextureError::Unusable(error.to_string()))
    }
}

pub fn frame(
    texture: &Arc<Shared>,
    texels: LiveImageTexels,
) -> Result<LiveImageFrame, LiveImageError> {
    texture.frame(texels)
}
