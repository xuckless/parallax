//! One frame's changes as one batch, and the events that come back. The Swift and Kotlin hosts decode the same bytes.
//!
//! A batch is ops back to back, each a `u8` code and its fields (numbers little-endian, values as value.rs puts them):
//!
//! | Code | Op | Fields |
//! |---|---|---|
//! | 1 | props | id `u32`, mask `u64`, the values whose bits are set, in order |
//! | 2 | sight | id `u32`, `u8` (0 far, 1 near, 2 visible) |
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

use crate::life::Sight;
use crate::value::Value;

/// The ids views and objects are known by on both sides. Never reused.
pub type Id = u32;

#[derive(Default)]
pub struct Batch(Vec<u8>);

impl Batch {
    fn op(&mut self, code: u8, id: Id) -> &mut Vec<u8> {
        code.put(&mut self.0);
        id.put(&mut self.0);
        &mut self.0
    }

    /// The kind's [`put`](crate::Kind::put) writes the values.
    pub fn props(&mut self, id: Id, mask: u64, put: impl FnOnce(u64, &mut Vec<u8>)) {
        let out = self.op(1, id);
        mask.put(out);
        put(mask, out);
    }

    pub fn sight(&mut self, id: Id, sight: Sight) {
        (sight as u8).put(self.op(2, id));
    }

    pub fn command(&mut self, id: Id, index: u16, arguments: &[u8]) {
        let out = self.op(3, id);
        index.put(out);
        out.extend_from_slice(arguments);
    }

    pub fn renew(&mut self, id: Id, generation: u32) {
        generation.put(self.op(4, id));
    }

    pub fn destroy(&mut self, id: Id) {
        self.op(5, id);
    }

    pub fn background(&mut self, id: Id, color: Hsla) {
        color.put(self.op(6, id));
    }

    pub fn appearance(&mut self, id: Id, appearance: Appearance) {
        u8::from(appearance == Appearance::Dark).put(self.op(7, id));
    }

    /// The frame's bytes, or `None` when nothing changed, which costs no crossing.
    pub fn take(&mut self) -> Option<Vec<u8>> {
        (!self.0.is_empty()).then(|| std::mem::take(&mut self.0))
    }
}

/// An event from an OS view, sent from whatever thread it happened on.
pub struct Sent {
    pub id: Id,
    /// The view's generation when it happened: one from a past life is dropped.
    pub generation: u32,
    pub index: u16,
    pub bytes: Vec<u8>,
}

/// Event indexes every kind has, above its own.
pub mod event {
    /// The view has drawn its first frame. No bytes.
    pub const DRAWN: u16 = 0xff00;
    /// The view wants another size: width and height as `f64`, logical pixels.
    pub const RESIZED: u16 = 0xff01;
    /// The view cannot go on: why, as a string.
    pub const BROKE: u16 = 0xff02;
    /// What the view is composited with is gone (a lost GPU device): make it again. No bytes.
    pub const LOST: u16 = 0xff03;
}
