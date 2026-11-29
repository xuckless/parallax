//! Android accessibility: AccessKit's Android adapter (`accesskit_android` 0.7.5, ported here with the 0.25 line's
//! fixes, third_party/accesskit/PORTED.md) between GPUI's AccessKit tree and `ParallaxSurfaceView`'s
//! `AccessibilityNodeProvider`. How it fits together: docs/android-a11y.md.
//!
//! The ported files keep AccessKit's names and structure, so later AccessKit fixes diff in. `filters.rs` was one
//! re-export; it is the `filter` line below.

#![allow(
    clippy::collapsible_if,
    reason = "AccessKit's code, kept as written so its fixes diff in"
)]

mod action;
mod adapter;
mod event;
mod node;
mod util;

pub(crate) use accesskit_consumer::common_filter as filter;
pub(crate) use action::{PlatformAction, PlatformActionInner};
pub(crate) use adapter::Adapter;
pub(crate) use event::QueuedEvents;

#[cfg(test)]
mod tests;
