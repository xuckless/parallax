//! A target without native views: the viewport fails at once and shows nothing.

use parallax::gpui::{App, NativeView, Window};

use crate::Error;
use crate::host::{Drawable, Link};

pub fn backends() -> Vec<wgpu::Backends> {
    Vec::new()
}

pub type Keep = ();

pub enum Host {}

impl Host {
    pub fn attach(_: &mut Window, _: &mut App, _: Link) -> Result<(NativeView, Self), Error> {
        Err(Error::View("this target has no native views".into()))
    }

    pub fn ready(&mut self) -> bool {
        match *self {}
    }

    pub fn create_surface(&mut self, _: &wgpu::Instance) -> Result<Drawable, Error> {
        match *self {}
    }

    pub fn surface_configured(&mut self) {
        match *self {}
    }
}
