//! CSS- and Tailwind-like styling and motion for Parallax apps (docs/plugin-style.md): write end states and let the
//! plugin animate between them, as `transition`, Framer Motion's `layout`/`layoutId` and Tailwind's variants do on the
//! web. Built on parallax-motion and parallax-widgets through the facade only.

pub mod aliases;
pub mod choreo;
pub mod layout_id;
pub mod scroll;
pub mod transition;
pub mod variants;
