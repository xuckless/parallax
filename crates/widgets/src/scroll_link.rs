//! Bars linked to a scroll position: an app bar collapsing its large title or leaving as content scrolls, a tab bar
//! hiding. Behaviour after Material 3's `TopAppBarScrollBehavior` (pinned, enterAlways, exitUntilCollapsed), Flutter's
//! `SliverAppBar` (pinned, floating) and UIKit's `prefersLargeTitles` and `hidesBarsOnSwipe`; written here, as three
//! clamps on the scroll offset, rather than ported (each source ties it to its own scroll machinery). See
//! docs/widgets-navigation.md.

use gpui::{Pixels, ScrollHandle, px};

/// How a bar answers the scroll it is linked to.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ScrollBehavior {
    /// Stays put; only its scrolled-under look follows the scroll (Material's `pinnedScrollBehavior`).
    Pinned,
    /// Leaves as the content scrolls forward and comes back on any scroll back (Material's
    /// `enterAlwaysScrollBehavior`, Flutter's floating `SliverAppBar`, UIKit's `hidesBarsOnSwipe`).
    EnterAlways,
    /// Collapses its large title as the content scrolls forward and expands it only back at the top; the toolbar
    /// stays (Material's `exitUntilCollapsedScrollBehavior`, UIKit's large titles).
    ExitUntilCollapsed,
}

/// Where a bar reads the scroll from.
#[derive(Clone, Debug, Default)]
pub(crate) enum ScrollSource {
    /// Not linked: the bar rests expanded.
    #[default]
    None,
    /// A GPUI scroll handle (`div().overflow_y_scroll().track_scroll(&handle)`, a uniform list's `base_handle`).
    Handle(ScrollHandle),
    /// An offset the app reads from any other scroller (a `ListState`), distance scrolled from the top.
    Offset(Pixels),
}

impl ScrollSource {
    /// How far the content has scrolled forward from its start; never negative (an overscroll at the top is 0).
    pub(crate) fn offset(&self) -> Pixels {
        let offset = match self {
            ScrollSource::None => px(0.),
            // GPUI's scroll offset grows negative as content scrolls down.
            ScrollSource::Handle(handle) => -handle.offset().y,
            ScrollSource::Offset(offset) => *offset,
        };
        offset.max(px(0.))
    }

    /// How far the content can still scroll forward: what is under a bottom bar. 0 when unknown (an app's offset
    /// carries no end).
    pub(crate) fn remaining(&self) -> Pixels {
        match self {
            ScrollSource::Handle(handle) => (handle.max_offset().y + handle.offset().y).max(px(0.)),
            ScrollSource::None | ScrollSource::Offset(_) => px(0.),
        }
    }
}

/// A linked bar's state: the offset it saw last and how far it has collapsed (0 = fully shown).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(crate) struct ScrollLink {
    pub last: Pixels,
    pub collapsed: Pixels,
}

impl ScrollLink {
    /// The state after the content moved to `offset` (from [`ScrollSource::offset`]), the bar able to collapse by at
    /// most `limit`. At the top the bar always shows in full.
    pub(crate) fn step(self, behavior: ScrollBehavior, offset: Pixels, limit: Pixels) -> Self {
        let collapsed = match behavior {
            ScrollBehavior::Pinned => px(0.),
            ScrollBehavior::EnterAlways if offset <= px(0.) => px(0.),
            ScrollBehavior::EnterAlways => self.collapsed + (offset - self.last),
            ScrollBehavior::ExitUntilCollapsed => offset,
        };
        ScrollLink {
            last: offset,
            collapsed: collapsed.clamp(px(0.), limit.max(px(0.))),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Each behaviour over a scroll sequence: (name, behaviour, offsets in order, collapsed after each). The limit
    /// is 50 px.
    #[test]
    fn behaviours_collapse_by_the_scroll() {
        let rows: [(&str, ScrollBehavior, &[f32], &[f32]); 6] = [
            (
                "pinned never moves",
                ScrollBehavior::Pinned,
                &[0., 80., 20.],
                &[0., 0., 0.],
            ),
            (
                "exit until collapsed follows the offset up to the limit",
                ScrollBehavior::ExitUntilCollapsed,
                &[10., 30., 120., 40., 0.],
                &[10., 30., 50., 40., 0.],
            ),
            (
                "enter always leaves with the content",
                ScrollBehavior::EnterAlways,
                &[20., 60., 200.],
                &[20., 50., 50.],
            ),
            (
                "enter always comes back on any scroll back, far from the top",
                ScrollBehavior::EnterAlways,
                &[200., 400., 380., 360.],
                &[50., 50., 30., 10.],
            ),
            (
                "enter always shows in full at the top",
                ScrollBehavior::EnterAlways,
                &[40., 0.],
                &[40., 0.],
            ),
            (
                "an overscroll at the top counts as the top",
                ScrollBehavior::ExitUntilCollapsed,
                &[-30.],
                &[0.],
            ),
        ];
        for (name, behavior, offsets, expected) in rows {
            let mut link = ScrollLink::default();
            let seen: Vec<f32> = offsets
                .iter()
                .map(|&offset| {
                    let offset = ScrollSource::Offset(px(offset)).offset();
                    link = link.step(behavior, offset, px(50.));
                    link.collapsed.as_f32()
                })
                .collect();
            assert_eq!(seen, expected, "{name}");
        }
    }

    #[test]
    fn a_scroll_handle_offset_reads_as_distance_from_the_top() {
        let handle = ScrollHandle::new();
        handle.set_offset(gpui::point(px(0.), px(-75.)));
        assert_eq!(ScrollSource::Handle(handle).offset(), px(75.));
        assert_eq!(ScrollSource::None.offset(), px(0.));
    }
}
