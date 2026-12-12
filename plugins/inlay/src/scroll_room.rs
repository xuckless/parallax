//! Which edges what a view shows can still scroll towards, kept where `RustInlay::can_scroll_towards` can answer from it.

use std::sync::Arc;
use std::sync::atomic::{AtomicU8, Ordering};

use parallax::gpui::ScrollTowards;

/// A bit per edge, from the lowest: top, bottom, left, right. Set where the content scrolls (a viewer's thread, the
/// messages of a web page's script), read on the main thread. None until it is set.
#[derive(Clone, Default)]
pub struct ScrollRoom(Arc<AtomicU8>);

impl ScrollRoom {
    pub fn set(&self, edges: u8) {
        self.0.store(edges, Ordering::Relaxed);
    }

    pub fn has(&self, towards: ScrollTowards) -> bool {
        let bit = match towards {
            ScrollTowards::Top => 1,
            ScrollTowards::Bottom => 2,
            ScrollTowards::Left => 4,
            ScrollTowards::Right => 8,
        };
        self.0.load(Ordering::Relaxed) & bit != 0
    }
}
