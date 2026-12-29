//! Tokens for the shared parts a look can add to the everyday widgets (parity rows G1, G4–G9, G21–G28 in the Phase 10
//! plan): ink, press morph, switch thumb, check draw-in, track gap, floating label, menu origin, focus ring offset,
//! popover arrow, nested thumb, selection pill, scrollbar arrows, field stepper. Every default is today's look (the part absent), so
//! the neutral theme does not change. To add a part: a token field here (default off), a `<Widget>Part` variant, and
//! the one place the widget reads it (docs/widgets-parts.md).

use std::time::Duration;

use gpui::{Hsla, Pixels, Size, px};

/// All the part tokens; `Theme::parts`.
#[derive(Clone, Debug, Default)]
#[non_exhaustive]
pub struct PartTokens {
    /// G1: ink and state layer.
    pub ink: InkTokens,
    /// Whether a sign in a round or square box (initials, a count, a day, a tick) is centred by its ink, not by its line
    /// box: true in the neutral look, false in the OS looks, which keep their own.
    pub centre_ink: bool,
    /// G4: radius while pressed.
    pub press_morph: PressMorph,
    /// G5: switch thumb sizes and icon slot.
    pub switch_thumb: SwitchThumb,
    /// G6: check mark draw-in.
    pub check: CheckDraw,
    /// G7 and G25: slider and progress track details.
    pub track: TrackTokens,
    /// G8: text field label and notch.
    pub field: FieldTokens,
    /// G9: how menus open.
    pub menu_open: MenuOpen,
    /// A context menu's lifted preview (iOS's long press): lift, blur, dim, shadow, springs.
    pub menu_preview: crate::menu::preview::MenuPreviewTokens,
    /// G21: focus ring.
    pub ring: RingTokens,
    /// Whether the generic fields and buttons, which only their fill shows, also have an edge, in `colors.input`. Off;
    /// [`Theme::with_contrast`](crate::Theme::with_contrast) turns it on.
    pub edges: bool,
    /// G23: popover arrow.
    pub arrow: ArrowTokens,
    /// G22: stepper buttons on time and date fields.
    pub stepper: StepperTokens,
    /// G27: selection pill in rows.
    pub pill: PillTokens,
    /// G28: scrollbar arrows.
    pub scrollbar_arrows: ScrollbarArrows,
    /// The elastic slider's sizes and feel (every number a field, derived by default).
    pub elastic_slider: crate::slider::elastic::ElasticSliderTokens,
    /// The elastic switch's sizes and feel (every number a field, derived by default).
    pub elastic_switch: crate::switch::elastic::ElasticSwitchTokens,
    /// The elastic button's sizes and feel (every number a field, derived by default).
    pub elastic_button: crate::button::elastic::ElasticButtonTokens,
    /// The icon set and the look every icon starts from (parallax-icons; installed by `Theme::set`).
    pub icons: parallax_icons::IconTheme,
    /// The container widgets' sizes and feel (card, avatar, list, scroll, carousel, refresh, swipe).
    pub containers: crate::containers::ContainersTokens,
    /// The picker family's sizes and feel (calendar, fields, date picker, time dial, colour picker).
    pub pickers: crate::pickers::PickerTokens,
    /// The elastic text field's sizes and feel (shared by the search bar and the combobox).
    pub elastic_field: crate::text_field::elastic::ElasticFieldTokens,
    /// The elastic select's list sizes and feel (shared by the select list and the combobox).
    pub elastic_select: crate::select::elastic::ElasticSelectTokens,
    /// The generic spinner (feedback lane).
    pub elastic_spinner: crate::spinner::elastic::ElasticSpinnerTokens,
    /// The generic progress bar and ring (feedback lane).
    pub elastic_progress: crate::progress::elastic::ElasticProgressTokens,
    /// The generic level bar (feedback lane).
    pub elastic_level_bar: crate::level_bar::elastic::ElasticLevelBarTokens,
    /// The generic skeleton (feedback lane).
    pub elastic_skeleton: crate::skeleton::elastic::ElasticSkeletonTokens,
    /// The generic count badge (feedback lane).
    pub elastic_badge: crate::badge::elastic::ElasticBadgeTokens,
    /// The generic banner (feedback lane).
    pub elastic_banner: crate::banner::elastic::ElasticBannerTokens,
    /// The generic toast (feedback lane).
    pub elastic_toast: crate::toast::elastic::ElasticToastTokens,
    /// The generic tooltip (feedback lane).
    pub elastic_tooltip: crate::tooltip::elastic::ElasticTooltipTokens,
    /// The elastic checkbox's sizes and feel (every number a field, derived by default).
    pub elastic_checkbox: crate::checkbox::elastic::ElasticCheckboxTokens,
    /// The elastic radio group's sizes and feel (every number a field, derived by default).
    pub elastic_radio: crate::radio::elastic::ElasticRadioTokens,
    /// The elastic segmented control's sizes and feel (every number a field, derived by default).
    pub elastic_segmented: crate::segmented::elastic::ElasticSegmentedTokens,
    /// The elastic button group's sizes and feel (every number a field, derived by default).
    pub elastic_button_group: crate::button_group::elastic::ElasticButtonGroupTokens,
    /// The elastic split button's sizes and feel (every number a field, derived by default).
    pub elastic_split_button: crate::split_button::elastic::ElasticSplitTokens,
    /// The elastic spin button's sizes and feel (every number a field, derived by default).
    pub elastic_spin_button: crate::spin_button::elastic::ElasticSpinTokens,
    /// The generic popover's sizes and feel (every number a field, derived by default).
    pub popover: crate::popover::elastic::PopoverTokens,
    /// The generic menu's sizes and feel.
    pub menu: crate::menu::elastic::MenuTokens,
    /// The generic dialog's sizes and feel.
    pub dialog: crate::dialog::elastic::DialogTokens,
    /// The generic tabs's sizes and feel.
    pub tabs: crate::tabs::elastic::TabsTokens,
    /// The generic tab bar's sizes and feel.
    pub tab_bar: crate::tab_bar::elastic::TabBarTokens,
    /// The generic app bar's sizes and feel.
    pub app_bar: crate::app_bar::elastic::AppBarTokens,
    /// The generic bottom app bar's sizes and feel.
    pub bottom_app_bar: crate::bottom_app_bar::elastic::BottomAppBarTokens,
    /// The generic navigation drawer's sizes and feel.
    pub drawer: crate::navigation_drawer::elastic::DrawerTokens,
    /// The generic floating toolbar's sizes and feel.
    pub floating_toolbar: crate::floating_toolbar::elastic::ToolbarTokens,
}

/// How a press shows on a part (G1).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[non_exhaustive]
pub enum InkKind {
    /// No ink: the part's own pressed style only.
    #[default]
    None,
    /// Flutter's `InkRipple`: a circle growing from the press point, clipped to the part's shape.
    Ripple,
}

/// Flutter's `InkRipple` timing and size values (`ink_ripple.dart`): fade in, radius growth, fade out, and the start
/// and end of the radius.
#[derive(Clone, Copy, Debug, PartialEq)]
#[non_exhaustive]
pub struct InkRipple {
    /// How long the ripple takes to reach full opacity.
    pub fade_in: Duration,
    /// How long the radius takes to grow.
    pub radius: Duration,
    /// How long it takes to fade after release.
    pub fade_out: Duration,
    /// The radius starts at `target * start_fraction`.
    pub start_fraction: f32,
    /// The radius ends at `target + end_extra`.
    pub end_extra: Pixels,
    /// The ripple's own opacity (Flutter's splash colour alpha, 0.12 on Material).
    pub opacity: f32,
}

impl InkRipple {
    /// Flutter stable: `_fadeInDuration` 75 ms, `_radiusDuration` 225 ms, `_fadeOutDuration` 375 ms, radius
    /// `target * 0.30` → `target + 5`.
    pub const FLUTTER: InkRipple = InkRipple {
        fade_in: Duration::from_millis(75),
        radius: Duration::from_millis(225),
        fade_out: Duration::from_millis(375),
        start_fraction: 0.30,
        end_extra: px(5.),
        opacity: 0.12,
    };
}

impl Default for InkRipple {
    fn default() -> Self {
        Self::FLUTTER
    }
}

/// Overlay opacities of a part's state layer (G1): the colour is the ink colour.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
#[non_exhaustive]
pub struct StateLayer {
    /// Diameter while hovered (or, in a state layer, its opacity).
    pub hover: f32,
    /// State layer opacity while focused.
    pub focus: f32,
    /// State layer opacity while pressed.
    pub press: f32,
}

/// G1: the ink a pressed part shows.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
#[non_exhaustive]
pub struct InkTokens {
    /// Which ink the part shows.
    pub kind: InkKind,
    /// The ripple timing and size.
    pub ripple: InkRipple,
    /// Overlay opacities by state.
    pub state_layer: StateLayer,
    /// The ink colour; `None` is the part's text colour.
    pub color: Option<Hsla>,
}

/// G4: the shape a held button takes, animated with `ButtonMotion::press`: its corner radius and its size.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
#[non_exhaustive]
pub struct PressMorph {
    /// The pressed corner radius.
    pub radius: Option<Pixels>,
    /// How small a button or a card is drawn while it is held, over its size: 0.97 gives a little. No edge moves further
    /// than 2 px, so a large card does not lurch. `None`: it keeps its size.
    pub scale: Option<f32>,
}

/// G5: a switch thumb's width and height per state (`None`: the toggle metrics' round thumb) and whether it has an
/// icon slot. A pressed thumb may stretch along the track.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
#[non_exhaustive]
pub struct SwitchThumb {
    /// Size when off.
    pub off: Option<Size<Pixels>>,
    /// Size when on.
    pub on: Option<Size<Pixels>>,
    /// Size while pressed.
    pub pressed: Option<Size<Pixels>>,
    /// Size while hovered.
    pub hover: Option<Size<Pixels>>,
    /// Shows `TogglePart::ThumbIcon` in the thumb.
    pub icon: bool,
}

/// G6: whether a check mark draws in along its path (`ToggleMotion::check`) instead of appearing at once.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[non_exhaustive]
pub struct CheckDraw {
    /// Draws the mark in with `ToggleMotion::check`.
    pub draw_in: bool,
}

/// G7 and G25: slider and progress track details.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
#[non_exhaustive]
pub struct TrackTokens {
    /// Gap between the handle and the track on both sides.
    pub gap: Pixels,
    /// Diameter of the stop indicators at the track's ends (`SliderPart::Stop`, `ProgressPart::Stop`); zero: none.
    pub stop_size: Pixels,
    /// Shows `SliderPart::ValueLabel` above the thumb while it is pressed.
    pub value_label: bool,
    /// Gap between a progress bar's value and the rest of its track (Material's active track space); zero: none.
    pub progress_gap: Pixels,
    /// A slider thumb's extent along the track when it differs from its height (Material's 4 wide, 44 tall handle);
    /// `None`: a circle of the metrics' thumb size.
    pub thumb_width: Option<Pixels>,
    /// Thickness of the range / indicator when thicker than the track; `None`: the track's.
    pub indicator_thickness: Option<Pixels>,
    /// How large a slider's thumb is while the pointer is on the slider and while it is held, over its size, in whole
    /// pixels. A thumb that turns into a lens as it is held (`MaterialTokens::glass`) grows as the lens does. `None`: it
    /// keeps its size.
    pub thumb_grows: Option<(f32, f32)>,
    /// Diameter of the inner dot of a nested thumb (`SliderPart::InnerThumb`); `None`: no inner thumb.
    pub inner_thumb: Option<Pixels>,
}

/// Where a text field's label sits (G8).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[non_exhaustive]
pub enum LabelPlacement {
    /// Today: no label part.
    #[default]
    None,
    /// The label sits in the field and floats up when it is focused or filled (`TextFieldPart::FloatingLabel`).
    Floating {
        /// Whether the outline breaks behind the floated label (`TextFieldPart::Notch`).
        notch: bool,
    },
}

/// G8: the text field's floating label.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[non_exhaustive]
pub struct FieldTokens {
    /// Where the label sits.
    pub label: LabelPlacement,
}

/// G9: how a menu, popover, select list or tooltip opens. The neutral look: [`MenuOpen::FromTrigger`].
#[derive(Clone, Copy, Debug, Default, PartialEq)]
#[non_exhaustive]
pub enum MenuOpen {
    /// It fades in place.
    #[default]
    InPlace,
    /// It fades and scales from `start_scale` about the point nearest its anchor.
    FromAnchor {
        /// The scale the menu opens from.
        start_scale: f32,
    },
    /// It opens out of its trigger: one surface from the trigger's box and corner to its own, and back. The words fade.
    /// A tooltip, and a popover with an arrow, scale instead.
    FromTrigger,
}

/// G21: the one focus ring every widget draws ([`focus_ring`](crate::focus_ring)): outside the widget's box, `offset`
/// away from it, its corners concentric with the widget's. It takes no room in the layout.
///
/// The neutral look shows none, by mouse, touch or keyboard. One value turns it on for every widget, the generic ones
/// too:
///
/// ```ignore
/// theme.parts.ring.visible = true;
/// ```
#[derive(Clone, Copy, Debug, Default, PartialEq)]
#[non_exhaustive]
pub struct RingTokens {
    /// Whether widgets draw the ring at all; off in the neutral look. Focus itself does not depend on it.
    pub visible: bool,
    /// Ring width; `None`: the theme's `size.focus_ring_width`.
    pub width: Option<Pixels>,
    /// The gap between the widget's edge and the ring; zero: the ring touches the edge.
    pub offset: Pixels,
    /// Fades the ring in with `theme.motion.hover`.
    pub animate: bool,
}

/// G23: the tail on a popover's surface, pointing at the anchor; zero size: none.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
#[non_exhaustive]
pub struct ArrowTokens {
    /// Size; zero is none.
    pub size: Pixels,
}

/// G22: up and down buttons beside a time or date field's segments (`FieldPart::Stepper`), stepping the segment typing
/// goes to.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[non_exhaustive]
pub struct StepperTokens {
    /// Whether the stepper shows.
    pub enabled: bool,
}

/// G27: a pill behind the selected row of a list, menu or select list (`*Part::SelectionPill`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[non_exhaustive]
pub struct PillTokens {
    /// Whether the pill shows.
    pub enabled: bool,
}

/// G28: arrows at the ends of a scrollbar, shown on hover; zero size: none.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
#[non_exhaustive]
pub struct ScrollbarArrows {
    /// Size; zero is none.
    pub size: Pixels,
}
