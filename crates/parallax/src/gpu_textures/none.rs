//! Windows: GPUI draws with Direct3D 11, whose device wgpu can't use. Nothing is shared (docs/known-gaps.md).

use std::{convert::Infallible, sync::Arc};

use gpui::{LiveImageError, LiveImageFrame, LiveImageTexels, Window};
pub use wgpu;

use super::{GpuShare, GpuTextureError};

/// There is never one.
#[derive(Clone)]
pub struct Host(Infallible);
pub struct Shared(Infallible);

pub fn share(_: &Window) -> Option<GpuShare> {
    None
}

impl Host {
    pub fn device_lost(&self) -> bool {
        match self.0 {}
    }

    pub fn shared(&self, _: &wgpu::Texture) -> Result<Shared, GpuTextureError> {
        match self.0 {}
    }
}

pub fn frame(texture: &Arc<Shared>, _: LiveImageTexels) -> Result<LiveImageFrame, LiveImageError> {
    match texture.0 {}
}
