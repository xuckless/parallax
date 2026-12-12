//! What the Linux kinds share (docs/inlay-linux.md): a Wayland view they commit pictures to, a thread for what
//! blocks, and the system's GStreamer. For kinds' own crates; apps have no use for it.

pub mod gst;
mod hub;
pub mod library;
mod view;
mod worker;

pub use hub::{DmabufFormat, Gpu, gpu, shows};
pub use view::{Alpha, Dmabuf, Frames, Hold, Plane, Told, View};
pub use worker::Worker;
