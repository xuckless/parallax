//! What the Linux kinds share (docs/inlay-linux.md): a Wayland view they commit pictures to. For kinds' own crates;
//! apps have no use for it.

mod hub;
mod view;

pub use hub::DmabufFormat;
pub use view::{Alpha, Dmabuf, Frames, Hold, Plane, Told, View};
