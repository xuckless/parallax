// Ported from longbridge/gpui-kit crates/base/src/theme_tokens.rs @ 57db94a. Copyright 2024 - 2026 Longbridge.
// Apache-2.0, see third_party/gpui-kit/LICENSE.
//
// Dropped: serde/JsonSchema, the spacing scale (widgets read sizes per control instead; the type ramp is
// theme_text.rs), the font families (`.SystemUIFont`, a per-OS mono font: a platform default picked silently).
// Added: hover and active roles, danger, overlay scrim, control metrics, the touch-target minimum, motion and
// material rows.

//! The theme's token groups: plain data, read by every widget. How to add a token: docs/widgets-theme.md.

use std::time::Duration;

use gpui::{
    BackdropMaterial, BoxShadow, CornerShape, Corners, Hsla, PaintQuad, Pixels, Size, Styled,
    WindowAppearance, hsla, point, px, transparent_black,
};
use parallax_motion::{Curves, ReduceMotion, Spring, Timing, Transition, curves::Cubic};

use crate::{Appearance, glass::GlassTokens, glass_motion::GlassMotion, text_field::CursorBlink};

/// Colour roles. Widgets name a role, never a colour; a preset fills every role.
#[derive(Debug, Clone, Copy, PartialEq)]
#[non_exhaustive]
pub struct ColorTokens {
    /// The window's background.
    pub background: Hsla,
    /// Text and icons on `background`.
    pub foreground: Hsla,
    /// Raised surfaces: popovers, menus, dialogs, sheets.
    pub surface: Hsla,
    /// Text on `surface`.
    pub surface_foreground: Hsla,
    /// The main action.
    pub primary: Hsla,
    /// Text and icons on `primary`.
    pub primary_foreground: Hsla,
    /// `primary` under a hovering pointer.
    pub primary_hover: Hsla,
    /// `primary` while pressed.
    pub primary_active: Hsla,
    /// A quieter action.
    pub secondary: Hsla,
    /// Text and icons on `secondary`.
    pub secondary_foreground: Hsla,
    /// `secondary` under a hovering pointer.
    pub secondary_hover: Hsla,
    /// `secondary` while pressed.
    pub secondary_active: Hsla,
    /// Quiet backgrounds (disabled controls, tracks) and their text.
    pub muted: Hsla,
    /// Text on `muted`.
    pub muted_foreground: Hsla,
    /// Text of a tab or segment that is off: fainter than `muted_foreground`, still 3:1 on the page and the surface.
    pub disabled_foreground: Hsla,
    /// What a pointer or focus lights up (a ghost button's hover, a menu row).
    pub accent: Hsla,
    /// Text and icons on `accent`.
    pub accent_foreground: Hsla,
    /// Destructive actions and errors.
    pub danger: Hsla,
    /// Text and icons on `danger`.
    pub danger_foreground: Hsla,
    /// `danger` under a hovering pointer.
    pub danger_hover: Hsla,
    /// `danger` while pressed.
    pub danger_active: Hsla,
    /// Lines around controls and surfaces.
    pub border: Hsla,
    /// A field's outline and the off track of a switch: the only thing that shows where the control is, so 3:1 on the
    /// page (WCAG 1.4.11).
    pub input: Hsla,
    /// The unfilled part of a slider's track: quieter than `input`, as the thumb and the filled part show where the
    /// control is.
    pub slider_track: Hsla,
    /// The raised thumb on a control: a segmented control's, lighter than its `muted` track in light and dark, and the
    /// heart of a slider's.
    pub thumb: Hsla,
    /// The focus ring.
    pub ring: Hsla,
    /// The scrim behind a modal overlay (dialog, sheet).
    pub overlay: Hsla,
    /// Behind selected text: translucent, painted under the glyphs.
    pub selection: Hsla,
    /// The colour of drop shadows.
    pub shadow: Hsla,
}

impl ColorTokens {
    /// The neutral light palette: gpui-base's default light palette (itself gpui-component's Default Light), its danger,
    /// muted text and focus ring darkened until text has 4.5:1 on every fill it is drawn on and the ring 3:1 (WCAG
    /// 1.4.3 and 1.4.11).
    pub const NEUTRAL_LIGHT: ColorTokens = ColorTokens {
        background: hsla(0., 0., 1., 1.),
        foreground: hsla(0., 0., 0.039, 1.),
        surface: hsla(0., 0., 1., 1.),
        surface_foreground: hsla(0., 0., 0.039, 1.),
        primary: hsla(0., 0., 0.09, 1.),
        primary_foreground: hsla(0., 0., 0.98, 1.),
        primary_hover: hsla(0., 0., 0.2, 1.),
        primary_active: hsla(0., 0., 0.28, 1.),
        secondary: hsla(0., 0., 0.961, 1.),
        secondary_foreground: hsla(0., 0., 0.09, 1.),
        secondary_hover: hsla(0., 0., 0.92, 1.),
        secondary_active: hsla(0., 0., 0.898, 1.),
        muted: hsla(0., 0., 0.961, 1.),
        muted_foreground: hsla(0., 0., 0.4, 1.),
        disabled_foreground: hsla(0., 0., 0.55, 1.),
        accent: hsla(0., 0., 0.961, 1.),
        accent_foreground: hsla(0., 0., 0.09, 1.),
        danger: hsla(0., 0.842, 0.46, 1.),
        danger_foreground: hsla(0., 0., 0.98, 1.),
        danger_hover: hsla(0., 0.842, 0.42, 1.),
        danger_active: hsla(0., 0.842, 0.38, 1.),
        border: hsla(0., 0., 0.898, 1.),
        input: hsla(0., 0., 0.57, 1.),
        slider_track: hsla(0., 0., 0.84, 1.),
        thumb: hsla(0., 0., 1., 1.),
        ring: hsla(0., 0., 0.55, 1.),
        overlay: hsla(0., 0., 0., 0.5),
        // gpui-base's rgb(0x55a0fc) at 0.3.
        selection: hsla(0.5917, 0.968, 0.661, 0.3),
        shadow: hsla(0., 0., 0., 0.1),
    };

    /// The neutral dark palette: gpui-base's default dark palette.
    pub const NEUTRAL_DARK: ColorTokens = ColorTokens {
        background: hsla(0., 0., 0.039, 1.),
        foreground: hsla(0., 0., 0.98, 1.),
        surface: hsla(0., 0., 0.07, 1.),
        surface_foreground: hsla(0., 0., 0.98, 1.),
        primary: hsla(0., 0., 0.98, 1.),
        primary_foreground: hsla(0., 0., 0.09, 1.),
        primary_hover: hsla(0., 0., 0.88, 1.),
        primary_active: hsla(0., 0., 0.8, 1.),
        secondary: hsla(0., 0., 0.149, 1.),
        secondary_foreground: hsla(0., 0., 0.98, 1.),
        secondary_hover: hsla(0., 0., 0.2, 1.),
        secondary_active: hsla(0., 0., 0.24, 1.),
        muted: hsla(0., 0., 0.149, 1.),
        muted_foreground: hsla(0., 0., 0.639, 1.),
        disabled_foreground: hsla(0., 0., 0.4, 1.),
        accent: hsla(0., 0., 0.149, 1.),
        accent_foreground: hsla(0., 0., 0.98, 1.),
        danger: hsla(0., 0.906, 0.708, 1.),
        danger_foreground: hsla(0., 0., 0.09, 1.),
        danger_hover: hsla(0., 0.906, 0.65, 1.),
        danger_active: hsla(0., 0.906, 0.6, 1.),
        border: hsla(0., 0., 0.149, 1.),
        input: hsla(0., 0., 0.38, 1.),
        slider_track: hsla(0., 0., 0.24, 1.),
        thumb: hsla(0., 0., 0.24, 1.),
        ring: hsla(0., 0., 0.451, 1.),
        overlay: hsla(0., 0., 0., 0.6),
        // gpui-base's rgb(0x1d4ed8) at 0.3.
        selection: hsla(0.6215, 0.763, 0.48, 0.3),
        shadow: hsla(0., 0., 0., 0.4),
    };
}

/// How big a control is: one row of [`SizeTokens::controls`] each, in this order.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum ControlSize {
    /// The compact row.
    Small,
    /// The default row.
    #[default]
    Medium,
    /// The roomy row.
    Large,
}

/// A control size's metrics: its visible height, inner padding, gap between children and icon size (its label's text
/// is `theme.text.control(size)`). An app changes a copy of a preset's (`theme.size.control(size)`), so a new field is
/// not a break.
#[derive(Debug, Clone, Copy, PartialEq)]
#[non_exhaustive]
pub struct ControlMetrics {
    /// The control's visible height (its hit area is still at least `SizeTokens::min_touch_target`).
    pub height: Pixels,
    /// Space between the control's edge and its content, left and right.
    pub padding_x: Pixels,
    /// Space between the control's children (an icon and its label).
    pub gap: Pixels,
    /// The box of an icon beside the label (a button's `Icon` part, a select's caret).
    pub icon_size: Pixels,
}

/// Sizes: control metrics per [`ControlSize`], the touch-target minimum, lines and overlay spacing.
#[derive(Debug, Clone, Copy, PartialEq)]
#[non_exhaustive]
pub struct SizeTokens {
    /// Small, medium and large, in [`ControlSize`] order. Read with [`SizeTokens::control`].
    pub controls: [ControlMetrics; 3],
    /// The smallest box a control takes so a finger can hit it: crates/platform's behaviour table row
    /// (`Behaviour::min_touch_target`, Material's 48, Cupertino's 44, macOS's 36). The visible control may be smaller;
    /// the rest is transparent hit area, as Flutter's `MaterialTapTargetSize.padded`.
    pub min_touch_target: Pixels,
    /// Border width of outlined controls and surfaces.
    pub border_width: Pixels,
    /// The focus ring's width.
    pub focus_ring_width: Pixels,
    /// Gap between a trigger and the popup it opens.
    pub overlay_offset: Pixels,
    /// Distance a popup keeps from the window edge (gpui-base's `WINDOW_MARGIN`).
    pub overlay_margin: Pixels,
    /// The room round and between a page's and a bar's items.
    pub overlay_padding: Pixels,
    /// Inner padding of a popover: the generic popover's.
    pub popover_padding: Pixels,
    /// Inner padding of a dialog or sheet: the generic dialog's.
    pub dialog_padding: Pixels,
    /// Inner padding of a toast.
    pub toast_padding: Pixels,
    /// Check boxes, radios, switches and sliders: small, medium and large, in [`ControlSize`] order. Read with
    /// [`SizeTokens::toggle`].
    pub toggles: [ToggleMetrics; 3],
    /// The tallest a select's or combobox's list grows before it scrolls (gpui-kit's 20 rem menu).
    pub list_max_height: Pixels,
    /// The widest a menu grows before its labels truncate (gpui-kit's 31.25 rem).
    pub menu_max_width: Pixels,
    /// The tallest a menu grows before it scrolls, room allowing (gpui-kit's 28.125 rem).
    pub menu_max_height: Pixels,
    /// The widest a tooltip grows before its text wraps (gpui-kit's 200 px tooltip).
    pub tooltip_max_width: Pixels,
    /// Dialog and sheet sizes.
    pub dialogs: DialogMetrics,
    /// App bars, tab bars, tabs and segmented controls (docs/widgets-navigation.md).
    pub nav: NavMetrics,
}

/// Dialog and sheet sizes (dialog.rs); each still fits the window's visible area.
#[derive(Debug, Clone, Copy, PartialEq)]
#[non_exhaustive]
pub struct DialogMetrics {
    /// A centred dialog's width (gpui-kit component `Dialog`'s 448 px).
    pub width: Pixels,
    /// A side sheet's width (gpui-kit component `Sheet`'s 350 px).
    pub sheet_size: Pixels,
    /// The widest a top or bottom sheet grows, centred beyond it (Flutter Material 3 `BottomSheet`'s 640 px).
    pub sheet_max_width: Pixels,
}

/// How a bottom tab bar sits on the screen (tab_bar.rs); a rail is always docked. To add a shape: a variant and its
/// arm in the tab bar's layout.
#[derive(Debug, Clone, Copy, PartialEq)]
#[non_exhaustive]
pub enum TabBarShape {
    /// Edge to edge, down through the bottom safe area (Material's navigation bar, iOS before 26).
    Docked,
    /// A bar as wide as its items, centred, `margin` above the screen's bottom edge whatever the safe area
    /// (iOS 26's floating bar), over the content. Each item is `item_width` wide and sits `inset` inside the bar.
    /// With [`ItemMark::Filled`] (the neutral look) the bar also stands at the side of a wide window, shrinks as
    /// content scrolls ([`TabBar::shrink_on_scroll`](crate::TabBar::shrink_on_scroll)) and is made of
    /// [`MaterialTokens::tab_bar`].
    Floating {
        /// The gap to the screen's edges.
        margin: Pixels,
        /// Each item's width; narrower when the items would not fit.
        item_width: Pixels,
        /// The gap between the bar and its items.
        inset: Pixels,
    },
}

/// Where along the window's height a floating tab bar at the side stands.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum SideBarPlace {
    /// In the middle.
    Middle,
    /// At the top, its margin under an app bar.
    Top,
}

/// How a bottom tab bar and a narrow rail show which item is chosen. An expanded wide rail always marks the whole row.
#[derive(Debug, Clone, Copy, PartialEq)]
#[non_exhaustive]
pub enum ItemMark {
    /// Its icon's lines are `stroke` times as thick, and icon and label take the full ink. Nothing stands behind it.
    /// Only icons of the theme's set thicken by themselves; for a picture of your own see
    /// [`TabBarItem::selected_icon`](crate::TabBarItem::selected_icon).
    Icon {
        /// The chosen icon's stroke over the others'.
        stroke: f32,
    },
    /// Its icon is filled, and icon and label take the full ink. Nothing stands behind it. An icon of the theme's set
    /// with no filled form is drawn `stroke` times as thick instead (docs/icons.md); for a picture of your own see
    /// [`TabBarItem::selected_icon`](crate::TabBarItem::selected_icon).
    Filled {
        /// That icon's stroke over the others'.
        stroke: f32,
    },
    /// One pill behind its icon (`item_indicator_width` by `item_indicator_height`), which slides to the next item.
    Pill,
}

/// The sizes of the navigation chrome (app_bar.rs, tab_bar.rs, tabs.rs, segmented.rs). Heights are the visible bar,
/// without the safe area the bar adds below or above it; each item's hit area is still at least `min_touch_target`.
#[derive(Debug, Clone, Copy, PartialEq)]
#[non_exhaustive]
pub struct NavMetrics {
    /// An app bar's toolbar row (Material's 56 px small top app bar; iOS's is 44).
    pub app_bar_height: Pixels,
    /// The large title's row under it while expanded (iOS's 52 px `prefersLargeTitles` row).
    pub large_title_height: Pixels,
    /// Whether the toolbar title is centred (iOS) or sits at the start after the leading item (Material).
    pub center_title: bool,
    /// Where the title starts from the bar's edge when nothing stands before it, the large title too, so both line up
    /// with the rows below. None: `overlay_padding` for the large title, the bar's own padding for the toolbar's.
    pub title_inset: Option<Pixels>,
    /// A bottom tab bar's height (Material's 80 px navigation bar; iOS's is 49) and a navigation rail's width
    /// (Material's 80).
    pub tab_bar_height: Pixels,
    /// Whether the bottom tab bar is docked to the edge or floats as a capsule.
    pub tab_bar_shape: TabBarShape,
    /// The corners of a floating bar, shrunk too: `Circular` is round ends and a circle, `Continuous` a squircle.
    pub tab_bar_corners: CornerShape,
    /// Where along the window's height a floating bar at the side stands.
    pub side_bar_place: SideBarPlace,
    /// A navigation rail's width.
    pub rail_width: Pixels,
    /// A collapsed wide navigation rail's width (Material 3 Expressive's 96, `NavigationRailCollapsedTokens`).
    pub wide_rail_width: Pixels,
    /// An expanded wide navigation rail's width (Material 3 Expressive's 220 least width,
    /// `NavigationRailExpandedTokens.ContainerWidthMinimum`).
    pub wide_rail_expanded_width: Pixels,
    /// A tab bar item's icon box (Material's 24 px icons; its label is `theme.text.caption`).
    pub icon_size: Pixels,
    /// How the chosen item of a bottom bar or a narrow rail is shown.
    pub item_mark: ItemMark,
    /// The fill round a tab bar item's icon: the chosen item's pill with [`ItemMark::Pill`] (Material 3's 64 × 32
    /// active indicator), the item's the keyboard is on without.
    pub item_indicator_width: Pixels,
    /// That fill's height.
    pub item_indicator_height: Pixels,
    /// A tab bar item's badge: its height and least width (Material 3's 16 px large badge).
    pub badge_size: Pixels,
    /// A tab's height in a tab row (Material's 48) and the selected tab's underline thickness (Material 3's 3).
    pub tab_height: Pixels,
    /// The selected tab's underline thickness.
    pub tab_indicator_thickness: Pixels,
    /// A segmented control's height: a medium button's, so the two stand level in a row.
    pub segmented_height: Pixels,
    /// The gap between a segmented control's track and its thumb.
    pub segmented_inset: Pixels,
}

impl NavMetrics {
    /// The neutral preset: Material 3's sizes where it has one, iOS's large title and segmented control.
    pub const NEUTRAL: NavMetrics = NavMetrics {
        app_bar_height: px(56.),
        large_title_height: px(52.),
        center_title: false,
        title_inset: Some(px(16.)),
        tab_bar_height: px(80.),
        tab_bar_shape: TabBarShape::Floating {
            margin: px(20.),
            item_width: px(72.),
            inset: px(6.),
        },
        tab_bar_corners: CornerShape::Circular,
        side_bar_place: SideBarPlace::Middle,
        rail_width: px(80.),
        wide_rail_width: px(96.),
        wide_rail_expanded_width: px(220.),
        icon_size: px(24.),
        item_mark: ItemMark::Filled { stroke: 1.375 },
        item_indicator_width: px(64.),
        item_indicator_height: px(32.),
        badge_size: px(16.),
        tab_height: px(48.),
        tab_indicator_thickness: px(3.),
        segmented_height: px(36.),
        segmented_inset: px(2.),
    };
}

/// The visible sizes of the toggles (checkbox.rs, radio.rs, switch.rs, slider.rs); each control's hit area is still at
/// least `min_touch_target`.
#[derive(Debug, Clone, Copy, PartialEq)]
#[non_exhaustive]
pub struct ToggleMetrics {
    /// A check box's or radio's box.
    pub indicator: Pixels,
    /// A check box's mark and a radio's dot.
    pub mark: Pixels,
    /// The line width of a check box's tick and dash.
    pub mark_stroke: Pixels,
    /// A switch's track.
    pub switch_width: Pixels,
    /// A switch's track height.
    pub switch_height: Pixels,
    /// Gap between a switch's track and its thumb.
    pub switch_inset: Pixels,
    /// A slider's track thickness.
    pub slider_track: Pixels,
    /// A slider thumb's diameter.
    pub slider_thumb: Pixels,
}

impl SizeTokens {
    /// The metrics of `size`.
    pub fn control(&self, size: ControlSize) -> ControlMetrics {
        // The variants are the array's indices, in order.
        self.controls[size as usize]
    }

    /// The toggle sizes of `size`.
    pub fn toggle(&self, size: ControlSize) -> ToggleMetrics {
        // The variants are the array's indices, in order.
        self.toggles[size as usize]
    }

    /// The neutral preset's sizes at `sizing`: a medium control is never taller than [`crate::Sizing::target`], and
    /// toggles, bars, tabs and overlays keep their share of it.
    pub fn sized(sizing: &crate::Sizing) -> Self {
        let design = Self::neutral(px(sizing.hit));
        let medium = design.control(ControlSize::Medium).height;
        // The themed controls are drawn 36 px tall, inside a 44 px target.
        let k = (medium * sizing.fit).min(px(sizing.target)) / medium;
        let even = |size: Pixels| px(crate::slider::elastic::even(size.as_f32() * k));
        let nav = design.nav;
        // A tab bar is its icon over its label's line (4/3 of a caption), two units apart, with a unit more room above
        // and below than the fill round the icon takes.
        let u = crate::slider::elastic::ElasticBase::DEFAULT.u;
        let around = |steps: f32| crate::sizing::step(steps, u, sizing.target);
        let tab_icon = sizing.share(nav.icon_size);
        SizeTokens {
            controls: design.controls.map(|c| ControlMetrics {
                height: even(c.height),
                padding_x: even(c.padding_x),
                gap: even(c.gap),
                icon_size: even(c.icon_size),
            }),
            toggles: design.toggles.map(|t| ToggleMetrics {
                indicator: even(t.indicator),
                mark: even(t.mark),
                mark_stroke: t.mark_stroke,
                switch_width: even(t.switch_width),
                switch_height: even(t.switch_height),
                switch_inset: t.switch_inset,
                slider_track: even(t.slider_track),
                slider_thumb: even(t.slider_thumb),
            }),
            overlay_padding: sizing.share(design.overlay_padding),
            popover_padding: sizing.share(design.popover_padding),
            dialog_padding: sizing.share(design.dialog_padding),
            toast_padding: sizing.share(design.toast_padding),
            overlay_offset: sizing.at_fit(design.overlay_offset),
            overlay_margin: sizing.at_fit(design.overlay_margin),
            list_max_height: sizing.at_fit(design.list_max_height),
            menu_max_width: sizing.at_fit(design.menu_max_width),
            menu_max_height: sizing.at_fit(design.menu_max_height),
            tooltip_max_width: sizing.at_fit(design.tooltip_max_width),
            dialogs: DialogMetrics {
                width: sizing.at_fit(design.dialogs.width),
                sheet_size: sizing.at_fit(design.dialogs.sheet_size),
                sheet_max_width: sizing.at_fit(design.dialogs.sheet_max_width),
            },
            nav: NavMetrics {
                app_bar_height: sizing.share(nav.app_bar_height),
                large_title_height: sizing.share(nav.large_title_height),
                title_inset: nav.title_inset.map(|inset| sizing.share(inset)),
                tab_bar_height: tab_icon
                    + px(2. * u + (sizing.small * 4. / 3.).round() + 2. * around(4.)),
                tab_bar_shape: match nav.tab_bar_shape {
                    TabBarShape::Docked => TabBarShape::Docked,
                    TabBarShape::Floating {
                        margin,
                        item_width,
                        inset,
                    } => TabBarShape::Floating {
                        margin: sizing.share(margin),
                        item_width: sizing.share(item_width),
                        inset: sizing.share(inset),
                    },
                },
                rail_width: sizing.share(nav.rail_width),
                wide_rail_width: sizing.share(nav.wide_rail_width),
                icon_size: tab_icon,
                // Even room on all sides.
                item_indicator_width: tab_icon + px(2. * around(3.)),
                item_indicator_height: tab_icon + px(2. * around(3.)),
                tab_height: sizing.share(nav.tab_height),
                segmented_height: even(design.control(ControlSize::Medium).height),
                wide_rail_expanded_width: sizing.at_fit(nav.wide_rail_expanded_width),
                // Small beside the icon, and never smaller than its digits need.
                badge_size: sizing.share(px(14.)).max(px(sizing.small)),
                ..nav
            },
            ..design
        }
    }

    /// The neutral preset's sizes with `min_touch_target` from the platform behaviour row.
    pub const fn neutral(min_touch_target: Pixels) -> Self {
        SizeTokens {
            controls: [
                ControlMetrics {
                    height: px(28.),
                    padding_x: px(10.),
                    gap: px(6.),
                    icon_size: px(14.),
                },
                ControlMetrics {
                    height: px(36.),
                    padding_x: px(16.),
                    gap: px(8.),
                    icon_size: px(16.),
                },
                ControlMetrics {
                    height: px(44.),
                    padding_x: px(20.),
                    gap: px(8.),
                    icon_size: px(18.),
                },
            ],
            min_touch_target,
            border_width: px(1.),
            focus_ring_width: px(2.),
            overlay_offset: px(4.),
            overlay_margin: px(8.),
            overlay_padding: px(12.),
            popover_padding: px(16.),
            dialog_padding: px(24.),
            toast_padding: px(16.),
            // gpui-component's sizes (switch.rs:205-214): 28 × 16, 36 × 20 and 44 × 24 switches; boxes, marks and
            // slider parts scaled to match.
            toggles: [
                toggle(14., 6., 2., 28., 16., 2., 4., 12.),
                toggle(16., 8., 2., 36., 20., 2., 6., 16.),
                toggle(20., 10., 2.5, 44., 24., 2., 8., 20.),
            ],
            list_max_height: px(320.),
            menu_max_width: px(500.),
            menu_max_height: px(450.),
            tooltip_max_width: px(200.),
            dialogs: DialogMetrics {
                width: px(448.),
                sheet_size: px(350.),
                sheet_max_width: px(640.),
            },
            nav: NavMetrics::NEUTRAL,
        }
    }
}

#[allow(clippy::too_many_arguments)]
const fn toggle(
    indicator: f32,
    mark: f32,
    mark_stroke: f32,
    switch_width: f32,
    switch_height: f32,
    switch_inset: f32,
    slider_track: f32,
    slider_thumb: f32,
) -> ToggleMetrics {
    ToggleMetrics {
        indicator: px(indicator),
        mark: px(mark),
        mark_stroke: px(mark_stroke),
        switch_width: px(switch_width),
        switch_height: px(switch_height),
        switch_inset: px(switch_inset),
        slider_track: px(slider_track),
        slider_thumb: px(slider_thumb),
    }
}

/// A radius no box reaches: round ends, and a circle on a square.
const PILL: Pixels = px(9999.);

/// Whether `radius` asks for round ends rather than a corner: they are circular in every shape.
pub(crate) fn is_pill(radius: Pixels) -> bool {
    radius >= PILL / 2.
}

/// A generic widget's continuous corner over its circular one: the themed cards' and dialogs' step.
const SOFTER: f32 = 1.25;

/// The corners of every role: how round, and in which shape. Derived from a control's height ([`RadiusTokens::sized`])
/// as the generic widgets' are: a button, a menu and a dialog have one shape in both families. An app picks another set
/// with one line (`theme.radius = RadiusTokens::CIRCULAR`) or changes one role (`theme.radius.sign = None`).
#[derive(Debug, Clone, Copy, PartialEq)]
#[non_exhaustive]
pub struct RadiusTokens {
    /// Small parts: check boxes, tabs.
    pub sm: Pixels,
    /// Medium controls: buttons, text fields, tooltips, segmented controls. A small or large button keeps its
    /// proportion to its height.
    pub md: Pixels,
    /// Floating surfaces: menus, popovers, lists, toasts. The rows inside run parallel to it.
    pub lg: Pixels,
    /// Dialogs.
    pub dialog: Pixels,
    /// Cards.
    pub card: Pixels,
    /// Pills and circles: switches, slider thumbs, badges, avatars, progress bars.
    pub full: Pixels,
    /// The curve of every corner but a pill's and a circle's, whose ends stay round.
    pub shape: CornerShape,
    /// What holds one sign: an icon button, a stepper, a calendar day. `full` is a circle; `None`: the corner of the
    /// control it is.
    pub sign: Option<Pixels>,
    /// A tab's fill under the pointer; `None`: `sm`.
    pub tab: Option<Pixels>,
    /// The frame of a table, a code block or a description list; `None`: `md`.
    pub frame: Option<Pixels>,
    /// The outer corners of a connected button group and its chosen button; `None`: `full`.
    pub group: Option<Pixels>,
}

impl RadiusTokens {
    /// The neutral preset for a 44 px control: continuous corners, a step softer than [`CIRCULAR`](Self::CIRCULAR), and
    /// a circle round one sign. `md` is the largest whole number a control has room for: its curve reaches 1.53 times
    /// as far along each side, and 22 px is half the height.
    pub const NEUTRAL: RadiusTokens = RadiusTokens {
        sm: px(5.),
        md: px(14.),
        lg: px(18.),
        dialog: px(26.),
        card: px(30.),
        full: PILL,
        shape: CornerShape::Continuous,
        sign: Some(PILL),
        tab: Some(px(14.)),
        frame: Some(px(18.)),
        group: Some(px(14.)),
    };

    /// Quarter circles for a 44 px control, one corner for a button with words and one without: what the OS looks start
    /// from, and the neutral preset before 0.11.2.
    pub const CIRCULAR: RadiusTokens = RadiusTokens {
        sm: px(4.),
        md: px(12.),
        lg: px(14.),
        dialog: px(20.),
        card: px(24.),
        full: PILL,
        shape: CornerShape::Circular,
        sign: None,
        tab: None,
        frame: None,
        group: None,
    };

    /// The neutral preset's radii at `sizing`: the same share of a control's height.
    pub fn sized(sizing: &crate::Sizing) -> Self {
        Self::NEUTRAL.at(sizing)
    }

    /// This set, drawn for a 44 px control, at `sizing`: `theme.radius = RadiusTokens::CIRCULAR.at(sizing)`.
    pub fn at(self, sizing: &crate::Sizing) -> Self {
        let design = self;
        RadiusTokens {
            md: sizing.share(design.md),
            lg: sizing.share(design.lg),
            dialog: sizing.share(design.dialog),
            card: sizing.share(design.card),
            tab: design.tab.map(|radius| sizing.share(radius)),
            frame: design.frame.map(|radius| sizing.share(radius)),
            group: design.group.map(|radius| sizing.share(radius)),
            // A mark's corner: two grid units at every size.
            ..design
        }
    }

    /// The circular corner that runs parallel to `outer`'s, `inset` inside it.
    pub(crate) fn inside(outer: Pixels, inset: Pixels) -> Pixels {
        (outer - inset).max(Pixels::ZERO)
    }

    /// The corner of this set's shape that runs parallel to `outer`'s, `inset` inside it: the same distance at the
    /// middle of the curve as along the edges. A continuous corner's middle lies 0.344 times its radius from the square
    /// corner (a circular one's 0.414), so it loses 1.2 times the inset.
    pub fn within(&self, outer: Pixels, inset: Pixels) -> Pixels {
        match self.shape {
            CornerShape::Continuous => Self::inside(outer, inset * 1.2),
            _ => Self::inside(outer, inset),
        }
    }

    /// The corner of a table's or a code block's frame.
    pub fn framed(&self) -> Pixels {
        self.frame.unwrap_or(self.md)
    }

    /// The corner of a control that holds one sign and no words, `worded` being its corner with words.
    pub fn sign_or(&self, worded: Pixels) -> Pixels {
        self.sign.unwrap_or(worded)
    }

    /// [`sign_or`](Self::sign_or) for a generic widget's square `side` long whose own corner is `radius`.
    pub(crate) fn sign_on(&self, side: f32, radius: f32) -> f32 {
        self.sign
            .map_or(radius, |sign| sign.as_f32().min(side / 2.))
    }

    /// A generic widget's painted box in this set's shape. Its metrics give quarter circles; a continuous corner is
    /// drawn a step softer ([`NEUTRAL`](Self::NEUTRAL) over [`CIRCULAR`](Self::CIRCULAR)). Round ends stay round.
    pub(crate) fn shaped(&self, quad: PaintQuad) -> PaintQuad {
        let (radii, shape) = self.corners(quad.corner_radii, quad.bounds.size);
        quad.corner_radii(radii).corner_shape(shape)
    }

    /// [`shaped`](Self::shaped)'s corners for a box of `size`: for a shadow or a clip of the same box.
    pub(crate) fn corners(
        &self,
        radii: Corners<Pixels>,
        size: Size<Pixels>,
    ) -> (Corners<Pixels>, CornerShape) {
        let round_ends = radii.max() * 2. >= size.width.min(size.height) - px(0.5);
        match self.shape {
            CornerShape::Continuous if !round_ends => {
                (radii.map(|radius| self.softened(*radius)), self.shape)
            }
            _ => (radii, CornerShape::Circular),
        }
    }

    /// A generic widget's `radius` in this set's shape, as it draws it: what [`within`](Self::within) starts from for
    /// a picture or a well inside a generic card.
    pub fn softened(&self, radius: Pixels) -> Pixels {
        match self.shape {
            CornerShape::Continuous => radius * SOFTER,
            _ => radius,
        }
    }
}

/// Drop shadows by elevation.
#[derive(Debug, Clone, PartialEq)]
#[non_exhaustive]
pub struct ShadowTokens {
    /// Slightly raised: cards, tooltips, a segmented thumb.
    pub sm: Vec<BoxShadow>,
    /// Floating: menus, popovers, select lists.
    pub md: Vec<BoxShadow>,
    /// Above everything: dialogs, toasts.
    pub lg: Vec<BoxShadow>,
    /// Whether each elevation draws its surface's outline itself (a [`ShadowRecipe`]'s ring). Then a raised surface
    /// takes no border ([`Theme::raised`](crate::Theme::raised)): two edges beside each other read as a smudge.
    pub outline: bool,
}

impl ShadowTokens {
    /// gpui-base's three elevations in `color`, over a surface with a border: what the OS looks draw.
    pub fn elevations(color: Hsla) -> Self {
        Self {
            sm: vec![box_shadow(0., 1., 2., 0., color)],
            md: vec![box_shadow(0., 4., 8., -2., color)],
            lg: vec![box_shadow(0., 12., 24., -4., color)],
            outline: false,
        }
    }

    /// The three elevations of `recipe`: a ring round the surface, a contact shadow under the floating ones and a
    /// taper whose length is the height.
    pub fn from_recipe(recipe: &ShadowRecipe) -> Self {
        let ring = BoxShadow::new(px(0.), px(0.), recipe.ring).spread_radius(recipe.ring_width);
        let soft = |sigma: f32, color| {
            box_shadow(0., recipe.drop * sigma, sigma, recipe.spread * sigma, color)
        };
        let [sm, md, lg] = recipe.taper_sigma;
        // Painted in this order, so the ring lies over the soft layers.
        let floating = |sigma| {
            vec![
                soft(sigma, recipe.taper),
                soft(recipe.contact_sigma, recipe.contact),
                ring.clone(),
            ]
        };
        Self {
            sm: vec![soft(sm, recipe.taper), ring.clone()],
            md: floating(md),
            lg: floating(lg),
            outline: true,
        }
    }
}

/// What the neutral look's shadows are made of ([`ShadowTokens::from_recipe`]). Height only lengthens the taper: the
/// ring and the darkness at the surface's edge are the same at every elevation. Sigmas are the Gaussian's (GPUI's
/// `blur_radius`), half of a CSS blur.
///
/// ```ignore
/// let mut recipe = ShadowRecipe::neutral(Appearance::Light);
/// recipe.taper_sigma = [1.5, 6., 12.];
/// theme.shadow = ShadowTokens::from_recipe(&recipe);
/// ```
#[derive(Debug, Clone, Copy, PartialEq)]
#[non_exhaustive]
pub struct ShadowRecipe {
    /// The ring round the surface: its edge.
    pub ring: Hsla,
    /// How wide the ring is; at least one device pixel, whatever the scale.
    pub ring_width: Pixels,
    /// The tight shadow where a floating surface (`md`, `lg`) nearly touches the page.
    pub contact: Hsla,
    /// The contact shadow's blur.
    pub contact_sigma: f32,
    /// The soft shadow that fades out below.
    pub taper: Hsla,
    /// The taper's blur at `sm`, `md` and `lg`.
    pub taper_sigma: [f32; 3],
    /// How far a soft layer drops, in sigmas.
    pub drop: f32,
    /// How far a soft layer spreads past the surface, in sigmas: negative, so it stays under it.
    pub spread: f32,
}

impl ShadowRecipe {
    /// The neutral look's recipe. In dark the ring is light: a black shadow hardly shows on a near-black page, so the
    /// ring alone parts the surface from it (1.45 : 1 against the page).
    pub const fn neutral(appearance: Appearance) -> Self {
        let (ring, contact, taper) = match appearance {
            Appearance::Light => (hsla(0., 0., 0., 0.07), 0.06, 0.12),
            Appearance::Dark => (hsla(0., 0., 1., 0.16), 0.25, 0.5),
        };
        Self {
            ring,
            ring_width: px(0.5),
            contact: hsla(0., 0., 0., contact),
            contact_sigma: 1.,
            taper: hsla(0., 0., 0., taper),
            taper_sigma: [1.5, 4., 8.],
            drop: 0.75,
            spread: -0.25,
        }
    }
}

fn box_shadow(x: f32, y: f32, blur: f32, spread: f32, color: Hsla) -> BoxShadow {
    BoxShadow {
        color,
        offset: point(px(x), px(y)),
        blur_radius: px(blur),
        spread_radius: px(spread),
        inset: false,
    }
}

/// How widgets move: parallax-motion transitions for opening, closing and hover, and how they answer the OS
/// reduce-motion setting. Widgets animate with a `parallax_motion::Motion` (`MotionKind::Motion`), whose
/// reduce-motion row is `Reduced::Jump`: under reduced motion every open, close and hover lands at once.
#[derive(Clone)]
#[non_exhaustive]
pub struct MotionTokens {
    /// A popup, popover or dialog appearing.
    pub open: Transition,
    /// A popup, popover or dialog going away.
    pub close: Transition,
    /// A dialog's or sheet's appearing and going away, where it differs from a popup's: GNOME springs its dialogs but
    /// reveals popovers on a timed curve. `None`: dialogs use `open` and `close` like every popup, sheets `sheet` and
    /// `sheet_close`.
    pub dialog: Option<Transition>,
    /// A sheet opening, and a bottom sheet settling at a detent after a drag or `Modals::snap_to`, from the release
    /// velocity.
    pub sheet: Transition,
    /// A sheet going away.
    pub sheet_close: Transition,
    /// A control's colour following the pointer.
    pub hover: Transition,
    /// A switch's thumb moving to its new value (a drag follows the finger without it).
    pub toggle: Transition,
    /// A slider's thumb and fill travelling to where a press, a key or the app put the value: short, with no bounce. A
    /// drag moves them at once, on top of what is left of it.
    pub glide: Transition,
    /// A shape or size change that follows a press or a toggle at once: a button group's pressed item growing, a
    /// floating toolbar collapsing into its FAB (Material's `FastSpatial` spring, damping ratio 0.6, stiffness 800).
    pub fast_spatial: Transition,
    /// A time dial's hand turning to a picked value or the other mode (Flutter's `_kDialAnimateDuration`, 200 ms on
    /// `standardEasing`, time_picker.dart @ 3.50.1; no look changes it yet).
    pub dial: Transition,
    /// A selection indicator moving to the new item: a tab's underline, a segmented control's thumb, a tab bar's
    /// pill (Material's 300 ms emphasized tab indicator; iOS's segment thumb is a spring of about the same length).
    pub indicator: Transition,
    /// A tab bar's own movements. `None`: it follows `indicator`, `glide`, `hover` and `toggle`, as a look that sets
    /// those does.
    pub tab_bar: Option<TabBarTransitions>,
    /// An app bar's scrolled-under tint and its toolbar title fading in as the large title collapses.
    pub bar: Transition,
    /// Whether widgets follow the OS (`System`), always reduce or never do.
    pub reduce_motion: ReduceMotion,
    /// How long the pointer or keyboard focus rests on a trigger before its tooltip shows (gpui-base's
    /// `TooltipDefaults::show_delay`).
    pub tooltip_show_delay: Duration,
    /// How long a tooltip stays after the pointer leaves; entering another trigger meanwhile switches at once
    /// (gpui-base's `TooltipDefaults::grace_period`).
    pub tooltip_grace_period: Duration,
    /// How long a tooltip a long press showed stays after the finger lifts (Flutter's `Tooltip` show duration).
    pub tooltip_touch_duration: Duration,
    /// How long after a finger went down a mouse press still counts as that finger's tap (the emulated mouse events of a
    /// tap, a double tap included, arrive within twice GPUI's multi-tap interval).
    pub touch_press_memory: Duration,
    /// A swiped row settling open, closed or off its edge after the finger lifts (keeps the fling's velocity).
    pub swipe: Transition,
    /// A refresh indicator moving to where it rests while refreshing (Flutter's `_kIndicatorSnapDuration`).
    pub refresh_snap: Transition,
    /// A refresh indicator going away when the refresh is done or cancelled.
    pub refresh_dismiss: Transition,
    /// A scroll view going to its top when the status bar is tapped (iOS): Flutter's `Scaffold.handleStatusBarTap`.
    pub scroll_to_top: Transition,
    /// A focused text field's caret blink (gpui-base's `CursorBlink`): `CursorBlink::Steady` for none.
    pub caret_blink: CursorBlink,
}

/// A tab bar's movements ([`MotionTokens::tab_bar`]). On glass its pill and its shape take
/// [`GlassMotion::bar`](crate::GlassMotion::bar) instead.
#[derive(Clone)]
#[non_exhaustive]
pub struct TabBarTransitions {
    /// The pill's slide, a rail's width and a floating bar's shape.
    pub indicator: Transition,
    /// The chosen item's icon filling and its ink crossing over.
    pub mark: Transition,
    /// An item's answer to the pointer.
    pub hover: Transition,
    /// The pill answering a press.
    pub press: Transition,
}

impl TabBarTransitions {
    /// The neutral look's: approved by the owner as they are (2026-12-29).
    pub fn neutral() -> Self {
        Self {
            indicator: Timing::new(Duration::from_millis(250), Curves::EASE_OUT).into(),
            mark: Spring {
                overshoot_clamping: true,
                ..Spring::with_duration(Duration::from_millis(150), 1.)
            }
            .into(),
            hover: Timing::new(Duration::from_millis(100), Curves::EASE).into(),
            press: Timing::new(Duration::from_millis(150), Curves::EASE_OUT).into(),
        }
    }

    /// The bar's transitions in `motion`.
    pub(crate) fn of(motion: &MotionTokens) -> Self {
        motion.tab_bar.clone().unwrap_or_else(|| Self {
            indicator: motion.indicator.clone(),
            mark: motion.glide.clone(),
            hover: motion.hover.clone(),
            press: motion.toggle.clone(),
        })
    }
}

/// How long something takes to leave, over how long it took to come: exits run 20 % faster.
pub(crate) const EXIT: f32 = 0.8;

/// How long things take to settle, in milliseconds: the owner's own numbers, tuned in Scute (its `ui.json`).
pub(crate) struct Settles;

impl Settles {
    /// A popup beside its trigger.
    pub(crate) const OPEN: f32 = 180.;
    /// The same going away.
    pub(crate) const CLOSE: f32 = 140.;
    /// What slides inside a control: a tab's line, a segment's thumb, a calendar's month.
    pub(crate) const MOVE: f32 = 190.;
    /// What comes in from outside: a toast, a swiped row.
    pub(crate) const ARRIVE: f32 = 220.;
    /// What answers in place: a switch's thumb, a tick, a press. Shorter, a thumb is across in three frames.
    pub(crate) const ANSWER: f32 = 150.;
    /// A sheet, across a good part of the window: at `ARRIVE` it would jump 70 px a frame.
    pub(crate) const SHEET: f32 = 330.;
}

/// The one spring of the neutral look, 99 % of the way there after `ms`: critically damped, so it lands without passing
/// its place, and a spring, so sent elsewhere it goes on from the speed it has, as no curve does.
pub(crate) fn settle(ms: f32) -> Spring {
    // Critically damped, a hundredth of the way is left after 6.64 / pace seconds.
    let pace = 6640. / ms;
    Spring {
        overshoot_clamping: true,
        // A thousandth of the way is under a pixel anywhere: no frames are spent on what nobody sees.
        energy_threshold: 1e-6,
        ..Spring::from_ratio_stiffness(1., pace * pace)
    }
}

impl MotionTokens {
    /// The neutral preset: what moves is a spring without a bounce (`settle`) and leaves in about [`EXIT`] of the
    /// time it took to come; what only changes colour is a short curve. Following the OS; gpui-base's tooltip
    /// delays (500 ms to show, 300 ms grace), Flutter's 1.5 s touch tooltip and its 500 ms caret blink.
    pub fn neutral() -> Self {
        MotionTokens {
            open: settle(Settles::OPEN).into(),
            close: settle(Settles::CLOSE).into(),
            dialog: None,
            sheet: settle(Settles::SHEET).into(),
            sheet_close: settle(Settles::SHEET * EXIT).into(),
            // Scute's ease-out: the first frame already answers the pointer.
            hover: Timing::new(Duration::from_millis(90), Cubic::new(0.22, 1., 0.36, 1.)).into(),
            toggle: settle(Settles::ANSWER).into(),
            glide: settle(Settles::ANSWER).into(),
            fast_spatial: settle(Settles::MOVE).into(),
            // Flutter's dial turn: `_kDialAnimateDuration` on `standardEasing` (`Curves.fastOutSlowIn`).
            dial: Timing::new(Duration::from_millis(200), Curves::FAST_OUT_SLOW_IN).into(),
            indicator: settle(Settles::MOVE).into(),
            tab_bar: Some(TabBarTransitions::neutral()),
            bar: Timing::new(Duration::from_millis(150), Curves::EASE).into(),
            reduce_motion: ReduceMotion::System,
            tooltip_show_delay: Duration::from_millis(500),
            tooltip_grace_period: Duration::from_millis(300),
            tooltip_touch_duration: Duration::from_millis(1500),
            touch_press_memory: gpui::GestureTuning::default().multi_tap_interval * 2,
            swipe: settle(Settles::ARRIVE).into(),
            refresh_snap: settle(Settles::MOVE).into(),
            refresh_dismiss: settle(Settles::CLOSE).into(),
            // Flutter's scaffold.dart `handleStatusBarTap` @ 3.50.1: `animateTo(0.0, duration: 1000 ms, curve:
            // Curves.easeOutCirc)`: a long, fast-starting glide, so a long way up still reads as one move.
            scroll_to_top: Timing::new(Duration::from_millis(1000), Curves::EASE_OUT_CIRC).into(),
            caret_blink: CursorBlink::default(),
        }
    }
}

/// How much of its wash [`BackdropMaterial::busy`] glass shows.
const BUSY_WASH: f32 = BackdropMaterial::clear_glass(WindowAppearance::Light)
    .busy()
    .milk;

/// [`Material::smoke`]'s blur (5.8 px standard deviation: words behind it are no longer words) and how much of its wash it shows.
const SMOKE: (f32, f32) = (11., 0.58);

/// What a surface is made of.
#[derive(Debug, Clone, Copy, PartialEq)]
#[non_exhaustive]
#[allow(
    clippy::large_enum_variant,
    reason = "a plain copied value in every theme; a box would break its constructors"
)]
pub enum Material {
    /// One opaque or translucent colour.
    Solid(Hsla),
    /// Glass or frost drawn from what is behind the surface (fork patch 0150, docs/material.md). How much of it
    /// draws is the window's material tier; the Solid tier, a GPU that draws no backdrops and reduced transparency
    /// draw its `fallback` colour.
    Backdrop(BackdropMaterial),
}

impl Material {
    /// The colour the surface shows at its plainest: a solid's colour, a backdrop's fallback.
    pub fn fill(self) -> Hsla {
        match self {
            Material::Solid(tint) => tint,
            Material::Backdrop(material) => material.fallback,
        }
    }

    /// The colour painted as the surface's background: a solid's colour, none for a backdrop, which paints itself
    /// (an app bar's scrolled-under tint fades in over it from here).
    pub fn background(self) -> Hsla {
        match self {
            Material::Solid(tint) => tint,
            Material::Backdrop(_) => transparent_black(),
        }
    }

    /// The house finish over `colour`: a flat, evenly frosted pane ([`BackdropMaterial::frosted_glass`]) washed with
    /// `colour`, which is also what the Solid tier draws. A dark wash is never darker than the glass's own, so a pane
    /// stands off a near-black page.
    pub const fn frosted(colour: Hsla) -> Self {
        let glass = BackdropMaterial::frosted_glass(Self::page_of(colour));
        Material::Backdrop(glass.tint(Self::wash(colour)).fallback(colour))
    }

    /// Smoked glass over `colour`: clear glass, its rim bending the page, blurred only so far that shapes and colours
    /// behind it stay known and words do not, and washed with `colour` so icons read over anything.
    pub const fn smoke(colour: Hsla) -> Self {
        let glass = BackdropMaterial::clear_glass(Self::page_of(colour));
        Material::Backdrop(
            glass
                .frost(SMOKE.0)
                .milk(SMOKE.1)
                .tint(Self::wash(colour))
                .fallback(colour),
        )
    }

    /// What [`Material::frosted`] over `colour` shows on a plain `page`, as one opaque colour: no capture, so a
    /// long list of such surfaces costs nothing.
    const fn rested(colour: Hsla, page: Hsla) -> Self {
        let wash = Self::wash(colour);
        let milk = BackdropMaterial::frosted_glass(Self::page_of(colour)).milk;
        Material::Solid(Hsla {
            l: page.l + (wash.l - page.l) * milk,
            ..wash
        })
    }

    /// The page a surface of `colour` belongs to.
    const fn page_of(colour: Hsla) -> WindowAppearance {
        if colour.l < 0.5 {
            WindowAppearance::Dark
        } else {
            WindowAppearance::Light
        }
    }

    /// `colour` as frosted glass washes with it.
    pub(crate) const fn wash(colour: Hsla) -> Hsla {
        let least = BackdropMaterial::frosted_glass(WindowAppearance::Dark)
            .tint
            .l;
        if colour.l < least {
            Hsla { l: least, ..colour }
        } else {
            colour
        }
    }

    /// [`Material::frosted`] for a surface over a dimmed page or over anything at all: washed as busy glass is, so it
    /// stays bright and its quiet text readable.
    const fn frosted_bright(colour: Hsla) -> Self {
        match Self::frosted(colour) {
            Material::Backdrop(glass) => Material::Backdrop(glass.milk(BUSY_WASH)),
            solid => solid,
        }
    }
}

/// Paints a surface with its theme material, so an app's own surface wears the same solid or glass as the widgets':
///
/// ```ignore
/// use parallax::prelude::*;
///
/// div().material(cx.theme().material.bar).p_3().child("A bar")
/// ```
pub trait MaterialExt: Styled + Sized {
    /// `material` as this element's surface: a solid as its background, a backdrop as GPUI's `Style.backdrop`.
    fn material(self, material: Material) -> Self {
        match material {
            Material::Solid(tint) => self.bg(tint),
            Material::Backdrop(material) => self.backdrop(material),
        }
    }
}

impl<E: Styled> MaterialExt for E {}

/// Materials by surface role: every surface widget paints its role, so a look changes a role once for every widget
/// that shows it.
#[derive(Debug, Clone, Copy, PartialEq)]
#[non_exhaustive]
pub struct MaterialTokens {
    /// A centred dialog and the default for raised surfaces a role below does not name.
    pub surface: Material,
    /// The scrim behind a modal overlay.
    pub scrim: Material,
    /// App bars and tab bars at rest (an app bar tints over it while content scrolls under it).
    pub bar: Material,
    /// A floating tab bar ([`TabBarShape::Floating`]): smoked glass in the neutral preset. Any material will do, and its
    /// edge, its motion and the icons' ink follow it. One bar's: [`TabBar::material`](crate::TabBar::material).
    pub tab_bar: Material,
    /// Sheets: a dialog presented from an edge.
    pub sheet: Material,
    /// Menus and select lists.
    pub menu: Material,
    /// Popovers and date picker popups.
    pub popover: Material,
    /// Tooltips.
    pub tooltip: Material,
    /// A neutral toast (a toast with a status paints its status colour).
    pub toast: Material,
    /// Cards. The neutral preset paints them solid: over a photo set [`Material::frosted`] instead.
    pub card: Material,
    /// The box of a text field one can write in. Solid in the neutral preset, as `card`.
    pub field: Material,
    /// A sidebar or navigation rail beside content (for apps and looks; no widget draws one yet).
    pub sidebar: Material,
    /// The lens over a control: a slider's thumb, a segmented control's thumb.
    pub control: Material,
    /// What a look does with its glass besides drawing it: merging, glow, morph, sheet detents, scroll edge and
    /// indicator stretch (docs/widgets-glass.md).
    pub glass: GlassTokens,
}

impl MaterialTokens {
    /// The neutral preset's materials: flat frosted glass on every surface that lies over content (its Solid tier is
    /// the palette's colour), a lens over what is held or moves, springs on glass. The scrim, resting thumbs, cards and
    /// fields are solid, the last two in the colour the glass would show on a plain page.
    pub const fn frosted(colors: &ColorTokens) -> Self {
        let solid = Self::solid(colors);
        MaterialTokens {
            surface: Material::frosted_bright(colors.surface),
            bar: Material::frosted(colors.background),
            tab_bar: Material::smoke(colors.surface),
            sheet: Material::frosted_bright(colors.surface),
            menu: Material::frosted(colors.surface),
            popover: Material::frosted(colors.surface),
            tooltip: Material::frosted(colors.surface),
            toast: Material::frosted_bright(colors.surface),
            card: Material::rested(colors.surface, colors.background),
            field: Material::rested(colors.background, colors.background),
            sidebar: Material::frosted(colors.background),
            glass: GlassTokens {
                motion: Some(GlassMotion::NEUTRAL),
                lens: Some(Material::Backdrop(BackdropMaterial::lens(
                    Material::page_of(colors.background),
                ))),
                ..GlassTokens::NEUTRAL
            },
            ..solid
        }
    }

    /// Solid tints of the palette: `surface` for raised surfaces, `overlay` for the scrim, `background` for bars and
    /// the sidebar, `thumb` for control thumbs, `foreground` for a neutral toast (Material's inverse snack bar).
    pub const fn solid(colors: &ColorTokens) -> Self {
        let raised = Material::Solid(colors.surface);
        let ground = Material::Solid(colors.background);
        MaterialTokens {
            surface: raised,
            scrim: Material::Solid(colors.overlay),
            bar: ground,
            tab_bar: ground,
            sheet: raised,
            menu: raised,
            popover: raised,
            tooltip: raised,
            toast: Material::Solid(colors.foreground),
            card: raised,
            field: ground,
            sidebar: ground,
            control: Material::Solid(colors.thumb),
            glass: GlassTokens::NEUTRAL,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// gpui-base's `default_colors_are_the_light_palette_and_both_palettes_are_readable`, minus the `Default`
    /// row (there is no default palette: the app picks one).
    #[test]
    fn both_palettes_are_readable() {
        let rows = [
            ("light", ColorTokens::NEUTRAL_LIGHT),
            ("dark", ColorTokens::NEUTRAL_DARK),
        ];
        for (name, colors) in rows {
            let contrast = (colors.foreground.l - colors.background.l).abs();
            assert!(contrast > 0.9, "{name}: foreground on background");
            let on_primary = (colors.primary_foreground.l - colors.primary.l).abs();
            assert!(on_primary > 0.8, "{name}: text on primary");
            assert_eq!(colors.primary.a, 1., "{name}: primary is opaque");
        }
        assert_eq!(ColorTokens::NEUTRAL_LIGHT.background.l, 1.);
    }

    #[test]
    fn control_rows_follow_the_size_order() {
        let sizes = SizeTokens::neutral(px(48.));
        let heights = [ControlSize::Small, ControlSize::Medium, ControlSize::Large]
            .map(|size| sizes.control(size).height);
        assert_eq!(heights, [px(28.), px(36.), px(44.)]);
    }

    /// The neutral preset's materials (owner: the house frosted finish by default): (role, frosted or solid). Every
    /// role falls back to its `solid` colour, so a GPU that draws no backdrops shows the solid preset.
    #[test]
    fn neutral_materials_frost_raised_surfaces_and_fall_back_to_solid() {
        let colors = ColorTokens::NEUTRAL_DARK;
        let (frosted, solid) = (
            MaterialTokens::frosted(&colors),
            MaterialTokens::solid(&colors),
        );
        let raised = Material::Solid(colors.surface);
        let rested = |colour| Material::rested(colour, colors.background);
        let rows = [
            ("surface", frosted.surface, solid.surface, true),
            ("scrim", frosted.scrim, solid.scrim, false),
            ("bar", frosted.bar, solid.bar, true),
            ("sheet", frosted.sheet, solid.sheet, true),
            ("menu", frosted.menu, solid.menu, true),
            ("popover", frosted.popover, solid.popover, true),
            ("tooltip", frosted.tooltip, solid.tooltip, true),
            // Frosted, a toast is light on a light page; solid, it is Material's inverse one.
            ("toast", frosted.toast, raised, true),
            // In a list there are many of these: solid, as their glass shows on a plain page.
            ("card", frosted.card, rested(colors.surface), false),
            ("field", frosted.field, rested(colors.background), false),
            ("sidebar", frosted.sidebar, solid.sidebar, true),
            ("control", frosted.control, solid.control, false),
        ];
        for (role, material, solid, glass) in rows {
            assert_eq!(matches!(material, Material::Backdrop(_)), glass, "{role}");
            assert_eq!(
                material.fill(),
                solid.fill(),
                "{role}: the Solid tier's colour"
            );
            let expected = match glass {
                true => transparent_black(),
                false => solid.fill(),
            };
            assert_eq!(
                material.background(),
                expected,
                "{role}: the background it paints"
            );
        }
    }

    /// A material on an element (G30, G14's paint half): a solid is its background, a backdrop is GPUI's
    /// `Style.backdrop` with no background of its own. (name, material, background, backdrop)
    #[test]
    fn a_material_paints_as_a_background_or_a_backdrop() {
        let colour = hsla(0.5, 0.5, 0.5, 1.);
        let glass = BackdropMaterial::glass();
        let rows = [
            ("solid", Material::Solid(colour), Some(colour), None),
            (
                "backdrop",
                Material::Backdrop(glass),
                None,
                Some(gpui::Backdrop::Material(glass)),
            ),
        ];
        for (name, material, background, backdrop) in rows {
            let style = crate::StateStyle::default()
                .material(material)
                .into_refinement();
            assert_eq!(style.background, background.map(Into::into), "{name}");
            assert_eq!(style.backdrop, backdrop, "{name}");
        }
    }
}
