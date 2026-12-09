// Ported from flutter/flutter packages/flutter/lib/src/material/flexible_space_bar.dart (`_FlexibleSpaceBarState.build`:
// `t`, the title's scale) and app_bar.dart (`_SliverAppBarDelegate.build`: `currentExtent`) @ 3.50.1
// (ae9b586f34a8443573f82ef57c3bf914a908cbf7). Copyright 2014 The Flutter Authors. BSD-3-Clause, see
// third_party/flutter/LICENSE.
//
// Kept: `t` from the extents (0 expanded, 1 collapsed to the toolbar), the title scaled by
// `Tween(expandedTitleScale → 1.0)` about its bottom start (bottom centre with a centred title), `expandedTitleScale`'s
// default 1.5. Changed: the title is laid out in the toolbar's title slot, so its start is the toolbar title's (Flutter's
// default `titlePadding` start, 72, is the 56 leading box plus 16 spacing: the same place); its bottom inset is the
// collapsed title's, centred in the toolbar (Flutter's 16 does that for a 56 bar and `titleLarge`); the scale sets the
// font size rather than a paint transform, so the text stays sharp. Dropped: `background` and `CollapseMode`, the
// `StretchMode`s (no overscroll stretch on the bar), `toolbarOpacity` (a pinned bar keeps 1.0).

//! The app bar's flexible title: one title that shrinks from large to toolbar size and rises into the toolbar as the
//! content scrolls (Flutter's `SliverAppBar` with a `FlexibleSpaceBar` title). See docs/motion-layout-siblings.md.

use gpui::{Pixels, px};

/// An app bar title that scales down into the toolbar as the content scrolls ([`AppBar::flexible_title`]), in
/// place of the large title's cross-fade.
///
/// [`AppBar::flexible_title`]: crate::AppBar::flexible_title
#[derive(Clone, Copy, Debug, PartialEq)]
#[non_exhaustive]
pub struct FlexibleTitle {
    /// The title's size when expanded, as a multiple of the toolbar title's (Flutter's `expandedTitleScale`, 1.5;
    /// at least 1).
    pub expanded_scale: f32,
}

impl FlexibleTitle {
    /// Flutter's defaults.
    pub const DEFAULT: Self = Self {
        expanded_scale: 1.5,
    };

    /// The expanded title's size, as a multiple of the toolbar title's (clamped to at least 1, as Flutter asserts).
    pub fn expanded_scale(mut self, scale: f32) -> Self {
        self.expanded_scale = scale.max(1.);
        self
    }

    /// Where the title is with `shown` of the bar's flexible part (the large title's row, `delta` tall) showing: its
    /// font scale, and how far below its toolbar place its line box sits so its bottom stays `shown` below the
    /// collapsed title's bottom (`line` is the toolbar title's line height; the title is centred in the toolbar).
    pub(crate) fn place(&self, shown: Pixels, delta: Pixels, line: Pixels) -> (f32, Pixels) {
        // `t`: 0.0 expanded, 1.0 collapsed to the toolbar. Flutter's `currentExtent - minExtent` is what shows of the
        // flexible part.
        let t = match delta > px(0.) {
            true => (1. - shown / delta).clamp(0., 1.),
            false => 1.,
        };
        // `Tween<double>(begin: expandedTitleScale, end: 1.0).transform(t)`.
        let scale = self.expanded_scale + (1. - self.expanded_scale) * t;
        // Centred in the toolbar, a line `scale` times taller grows up and down by half its extra height each: move
        // it down by that half, plus what shows of the flexible part.
        (scale, shown + line * (1. - scale) / 2.)
    }
}

impl Default for FlexibleTitle {
    fn default() -> Self {
        Self::DEFAULT
    }
}
