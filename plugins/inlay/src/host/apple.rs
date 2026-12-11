//! Stub until its lane lands: nothing is supported, so every inlay draws its fallback.

use std::ffi::c_void;
use std::ptr::NonNull;

use parallax::gpui::{App, Pixels, Size, Window};

use crate::Error;
use crate::host::{Constraint, Message};
use crate::kind::KindSpec;
use crate::wire::Id;

pub(crate) struct Host;

impl Host {
    pub fn new(_: async_channel::Sender<Message>) -> Self {
        Self
    }

    pub fn supports(&self, _: &KindSpec) -> bool {
        false
    }

    pub fn create(
        &self,
        spec: &KindSpec,
        _: Id,
        _generation: u32,
        _: &mut Window,
        _: &mut App,
    ) -> Result<Option<NonNull<c_void>>, Error> {
        Err(Error::Unsupported(spec.name))
    }

    pub fn apply(&self, _batch: &[u8]) {}

    pub fn measure(
        &self,
        _: &KindSpec,
        _props: &[u8],
        _: Constraint,
        _: &mut Window,
    ) -> Option<Size<Pixels>> {
        None
    }

    pub fn raw(&self, _: Id) -> Option<NonNull<c_void>> {
        None
    }
}
