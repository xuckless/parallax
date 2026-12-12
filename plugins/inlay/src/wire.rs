//! One frame's changes as one batch, and the events that come back. The Swift and Kotlin hosts decode the same bytes.
//!
//! A batch is ops back to back, each a `u8` code and its fields (numbers little-endian, values as value.rs writes
//! them):
//!
//! | Code | Op | Fields |
//! |---|---|---|
//! | 1 | props | id `u32`, mask `u64`, the values whose bits are set, in order |
//! | 2 | proximity | id `u32`, `u8` (0 far, 1 near, 2 visible) |
//! | 3 | command | id `u32`, index `u16`, its arguments |
//! | 4 | renew | id `u32`, generation `u32`: from the pool to another inlay; forget scroll, focus, highlights |
//! | 5 | destroy | id `u32` |
//! | 6 | background | id `u32`, colour: painted by the view behind itself; transparent is none |
//! | 7 | appearance | id `u32`, `u8` (0 light, 1 dark): the app's, where it isn't the OS's |
//!
//! Props, commands and everything else of one id keep their order. Values are not length-prefixed: the kind's
//! generated decoder reads exactly its own.

use parallax::gpui::Hsla;
use parallax::widgets::Appearance;

use crate::life::ScreenProximity;
use crate::value::WireValue;

/// The ids views and objects are known by on both sides. Never reused.
pub type InlayId = u32;

#[derive(Default)]
pub struct Batch(Vec<u8>);

impl Batch {
    fn op(&mut self, code: u8, id: InlayId) -> &mut Vec<u8> {
        code.write_to(&mut self.0);
        id.write_to(&mut self.0);
        &mut self.0
    }

    /// The kind's [`write_props`](crate::InlayKind::write_props) writes the values.
    pub fn props(&mut self, id: InlayId, mask: u64, write: impl FnOnce(u64, &mut Vec<u8>)) {
        let out = self.op(1, id);
        mask.write_to(out);
        write(mask, out);
    }

    pub fn proximity(&mut self, id: InlayId, proximity: ScreenProximity) {
        (proximity as u8).write_to(self.op(2, id));
    }

    pub fn command(&mut self, id: InlayId, index: u16, arguments: &[u8]) {
        let out = self.op(3, id);
        index.write_to(out);
        out.extend_from_slice(arguments);
    }

    pub fn renew(&mut self, id: InlayId, generation: u32) {
        generation.write_to(self.op(4, id));
    }

    pub fn destroy(&mut self, id: InlayId) {
        self.op(5, id);
    }

    pub fn background(&mut self, id: InlayId, color: Hsla) {
        color.write_to(self.op(6, id));
    }

    pub fn appearance(&mut self, id: InlayId, appearance: Appearance) {
        u8::from(appearance == Appearance::Dark).write_to(self.op(7, id));
    }

    /// The frame's bytes, or `None` when nothing changed, which costs no crossing.
    pub fn take(&mut self) -> Option<Vec<u8>> {
        (!self.0.is_empty()).then(|| std::mem::take(&mut self.0))
    }
}

/// An event from an OS view, sent from whatever thread it happened on.
pub struct Sent {
    pub id: InlayId,
    /// The view's generation when it happened: one from a past life is dropped.
    pub generation: u32,
    pub index: u16,
    pub bytes: Vec<u8>,
}

/// Event indexes every kind has, above its own.
pub mod event {
    /// The view has drawn its first frame. No bytes.
    pub const FIRST_FRAME_DRAWN: u16 = 0xff00;
    /// The view wants another size: width and height as `f64`, logical pixels.
    pub const WANTS_SIZE: u16 = 0xff01;
    /// The view cannot go on: why, as a string.
    pub const FAILED: u16 = 0xff02;
    /// What the view is composited with is gone (a lost GPU device): make it again. No bytes.
    pub const GRAPHICS_DEVICE_LOST: u16 = 0xff03;
    /// Tab went past one of the view's ends, which a view with `NativeViewTabStops::PartsAreTabStops` says. A `bool`:
    /// whether past its last part, else before its first.
    pub const TAB_WENT_PAST_END: u16 = 0xff04;
}
