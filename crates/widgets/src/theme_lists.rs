// Values from flutter/flutter packages/flutter/lib/src/material/refresh_indicator.dart,
// packages/flutter/lib/src/cupertino/refresh.dart, packages/flutter/lib/src/material/list_tile.dart and
// packages/flutter/lib/src/cupertino/list_section.dart @ 3.50.1. Copyright 2014 The Flutter Authors. BSD-3-Clause,
// see third_party/flutter/LICENSE.

//! The theme's list, scroll view, scrollbar, card and avatar tokens (docs/widgets-lists.md). Plain data like the other groups
//! in theme_tokens.rs; the one platform-dependent value, the pull-to-refresh style, comes from [`RefreshStyle::of`]'s
//! table.

use std::time::Duration;

use gpui::{Pixels, px};
use parallax_platform::Target;

use crate::swipe::Dismiss;

/// How a pull to refresh looks and when it fires: Flutter's `RefreshIndicator.adaptive` picks per platform.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum RefreshStyle {
    /// Material's `RefreshIndicator`: a spinner slides over the content; it fires when the finger lifts past the
    /// trigger distance (a quarter of the viewport).
    Material,
    /// iOS's `UIRefreshControl` (Flutter's `CupertinoSliverRefreshControl`): the content moves down to show the
    /// spinner; it fires as the pull reaches the trigger distance, before the finger lifts, with a haptic.
    Cupertino,
}

/// Where a refresh fires from, and how far the pull must go.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Trigger {
    /// When the finger lifts with the pull at or past this fraction of the viewport's height (Flutter's
    /// `_kDragContainerExtentPercentage`); armed (the indicator fully shown) from `armed` of it
    /// (`1 / _kDragSizeFactorLimit`).
    OnRelease {
        /// The fraction of the viewport's height the pull must reach.
        viewport_fraction: f32,
        /// The fraction of that distance from which the indicator is fully shown.
        armed: f32,
    },
    /// As soon as the pull reaches `distance` (`_defaultRefreshTriggerPullDistance`).
    OnReach {
        /// How far the pull must go.
        distance: Pixels,
    },
}

/// One row of [`RefreshStyle::rule`]: everything the refresh state machine and its indicator read.
#[derive(Debug, Clone, Copy, PartialEq)]
#[non_exhaustive]
pub struct RefreshRule {
    /// When the refresh fires.
    pub trigger: Trigger,
    /// Whether the content moves down by the indicator while refreshing (`Inset`, iOS) or the indicator floats over
    /// it (Material).
    pub inset: bool,
    /// How far from the top the indicator rests while refreshing: Material's `displacement` (40), Cupertino's
    /// `refreshIndicatorExtent` (60).
    pub extent: Pixels,
    /// The haptic when the refresh fires from a pull (Cupertino's `HapticFeedback.mediumImpact`).
    pub haptic: Option<gpui::Haptic>,
}

impl RefreshStyle {
    /// Target → style: Flutter's `RefreshIndicator.adaptive` (Cupertino on iOS and macOS, Material elsewhere). The web
    /// takes its host OS's row. To add a target: an arm here.
    pub fn of(target: Target) -> Self {
        match target {
            Target::Ios | Target::MacOs => RefreshStyle::Cupertino,
            Target::Android | Target::Windows | Target::Linux | Target::Web => {
                RefreshStyle::Material
            }
        }
    }

    /// Style → rule, Flutter's constants.
    pub fn rule(self) -> RefreshRule {
        match self {
            RefreshStyle::Material => RefreshRule {
                trigger: Trigger::OnRelease {
                    viewport_fraction: 0.25,
                    armed: 1. / 1.5,
                },
                inset: false,
                extent: px(40.),
                haptic: None,
            },
            RefreshStyle::Cupertino => RefreshRule {
                trigger: Trigger::OnReach { distance: px(100.) },
                inset: true,
                extent: px(60.),
                haptic: Some(gpui::Haptic::MediumImpact),
            },
        }
    }
}

/// Sizes of lists, scroll views, cards and avatars.
#[derive(Debug, Clone, Copy, PartialEq)]
#[non_exhaustive]
pub struct ListTokens {
    /// A row's least height (also at least `size.min_touch_target`): Cupertino's 44, Material's one-line 56 is a
    /// preset away.
    pub row_min_height: Pixels,
    /// A row's padding at the start and end (Material's `contentPadding` 16, Cupertino's 20 minus 4).
    pub row_padding_x: Pixels,
    /// A row's padding above and below its text.
    pub row_padding_y: Pixels,
    /// Space between a row's leading, text, trailing and accessory.
    pub row_gap: Pixels,
    /// A leading icon's or avatar's box (Material's 40 avatar), which also sets where an inset separator starts.
    pub leading_size: Pixels,
    /// The line between rows.
    pub separator_width: Pixels,
    /// Space around an inset-grouped section (Cupertino's `_kInsetGroupedDefaultMargin`, 20 minus 4).
    pub inset_margin: Pixels,
    /// Space between grouped sections.
    pub section_gap: Pixels,
    /// A section header's and footer's padding.
    pub section_padding_y: Pixels,
    /// The width each swipe action takes (UIKit's contextual actions are about 74 pt).
    pub swipe_action_width: Pixels,
    /// When a drag past a row's actions runs the outermost one (a full swipe): Flutter's `Dismissible` rule, its
    /// threshold a fraction of the row's width.
    pub swipe_dismiss: Dismiss,
    /// The pull-to-refresh style; from the platform table, [`RefreshStyle::of`].
    pub refresh: RefreshStyle,
    /// The refresh spinner's diameter (Cupertino's activity indicator radius 14 × 2).
    pub spinner_size: Pixels,
    /// Avatar diameters, in [`AvatarSize`](crate::AvatarSize) order: extra small, small, medium, large (gpui-kit's
    /// 16, 24, 48, 80 with a 32 step added).
    pub avatar_sizes: [Pixels; 5],
    /// A card's inner padding.
    pub card_padding: Pixels,
    /// A scrollbar thumb's thickness at rest (gpui-kit's 6).
    pub scrollbar_thumb: Pixels,
    /// The thumb's thickness under the pointer or a drag (gpui-kit's 8).
    pub scrollbar_thumb_active: Pixels,
    /// The thumb's distance from the edge.
    pub scrollbar_inset: Pixels,
    /// The thumb's least length (gpui-kit's 48).
    pub scrollbar_min_thumb: Pixels,
    /// How long an auto-hiding bar stays after a scroll (2 s).
    pub scrollbar_idle: Duration,
}

impl ListTokens {
    /// The neutral preset at `sizing`: a row is one control tall, its paddings and leading box their share of it.
    pub fn sized(target: Target, sizing: &crate::Sizing) -> Self {
        let design = Self::neutral(target);
        ListTokens {
            row_min_height: sizing.share(design.row_min_height),
            row_padding_x: sizing.share(design.row_padding_x),
            // Three units: one line fits the row's least height.
            row_padding_y: sizing.share(px(6.)),
            row_gap: sizing.share(design.row_gap),
            leading_size: sizing.share(design.leading_size),
            inset_margin: sizing.share(design.inset_margin),
            section_gap: sizing.share(design.section_gap),
            card_padding: sizing.share(design.card_padding),
            section_padding_y: sizing.at_fit(design.section_padding_y),
            swipe_action_width: sizing.at_fit(design.swipe_action_width),
            spinner_size: sizing.at_fit(design.spinner_size),
            avatar_sizes: design.avatar_sizes.map(|size| sizing.at_fit(size)),
            scrollbar_min_thumb: sizing.at_fit(design.scrollbar_min_thumb),
            ..design
        }
    }

    /// The neutral preset; the refresh style from `target`'s row.
    pub fn neutral(target: Target) -> Self {
        ListTokens {
            row_min_height: px(44.),
            row_padding_x: px(16.),
            row_padding_y: px(8.),
            row_gap: px(12.),
            leading_size: px(32.),
            separator_width: px(1.),
            inset_margin: px(16.),
            section_gap: px(24.),
            section_padding_y: px(6.),
            swipe_action_width: px(74.),
            swipe_dismiss: Dismiss::DISMISSIBLE,

            refresh: RefreshStyle::of(target),
            spinner_size: px(28.),
            avatar_sizes: [px(16.), px(24.), px(32.), px(48.), px(80.)],
            card_padding: px(16.),
            scrollbar_thumb: px(6.),
            scrollbar_thumb_active: px(8.),
            scrollbar_inset: px(4.),
            scrollbar_min_thumb: px(48.),
            scrollbar_idle: Duration::from_secs(2),
        }
    }
}
