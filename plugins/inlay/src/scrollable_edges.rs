//! Which edges what a view shows can still scroll towards, kept where
//! `InlayImplementedInRust::can_scroll_towards` can answer from it.

use std::sync::Arc;
use std::sync::atomic::{AtomicU8, Ordering};

use parallax::gpui::ScrollTowards;

/// The edges a view's content can still scroll towards. Set where it scrolls (a viewer's thread, the messages of a web
/// page's script), read on the main thread. None until it is set.
#[derive(Clone, Default)]
pub struct ScrollableEdges(Arc<AtomicU8>);

impl ScrollableEdges {
    /// A bit per edge, from the lowest: top, bottom, left, right.
    pub fn set_bits(&self, edges: u8) {
        self.0.store(edges, Ordering::Relaxed);
    }

    pub fn contains(&self, edge: ScrollTowards) -> bool {
        let bit = match edge {
            ScrollTowards::Top => 1,
            ScrollTowards::Bottom => 2,
            ScrollTowards::Left => 4,
            ScrollTowards::Right => 8,
        };
        self.0.load(Ordering::Relaxed) & bit != 0
    }
}
