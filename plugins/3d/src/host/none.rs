//! A target without native views: the viewport fails at once and shows nothing.

use parallax::gpui::{App, NativeView, Window};

use crate::Error;

pub const BACKENDS: wgpu::Backends = wgpu::Backends::empty();

pub enum Host {}

impl Host {
    pub fn attach(_: &mut Window, _: &mut App) -> Result<(NativeView, Self), Error> {
        Err(Error::View("this target has no native views".into()))
    }

    pub fn poll(&mut self) -> bool {
        match *self {}
    }

    pub fn create_surface(&mut self, _: &wgpu::Instance) -> Result<wgpu::Surface<'static>, Error> {
        match *self {}
    }
}
