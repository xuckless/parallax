// The screen fit is ported from xuckless/scute crates/app/src/look.rs (`Screen`, `fit`, by this repo's owner): the steps
// by screen width and the bounds of a zoom. Changed: text and controls round to whole and even px here, and the widgets'
// own geometry snaps to the device's pixels, so the fit needs no scale factor.

//! How big everything is: one [`Sizing`] value, from the device's input and its screen, that every size in the theme
//! derives from (docs/widgets-sizing.md). Its window's shape never changes it: a window's shape changes the layout
//! ([`crate::adaptive`]), not the size of a control.

use gpui::{App, Pixels, Size, Window, px};
use parallax_platform::behaviour::{Behaviour, VisualDensity};

use crate::{
    badge::elastic::{BadgeBase, BadgeMetrics, BadgeTuning, ElasticBadgeTokens},
    banner::elastic::{BannerBase, BannerMetrics, BannerTuning, ElasticBannerTokens},
    button::elastic::{ButtonBase, ButtonMetrics, ButtonTuning, ElasticButtonTokens},
    choice_kit::ChoiceBase,
    containers::kit::Base,
    feedback::Grid,
    overlays::OverlayBase,
    part_tokens::{CheckDraw, MenuOpen, PartTokens, PressMorph, RingTokens, TrackTokens},
    pickers::PickerBase,
    select::elastic::{ElasticSelectTokens, ListBase, ListMetrics, ListTuning},
    skeleton::elastic::{ElasticSkeletonTokens, SkeletonBase, SkeletonMetrics, SkeletonTuning},
    slider::elastic::{
        ElasticBase, ElasticMetrics, ElasticSliderTokens, ElasticTuning, even, even_const,
    },
    switch::elastic::{ElasticSwitchTokens, SwitchBase, SwitchMetrics, SwitchTuning},
    text_field::elastic::{ElasticFieldTokens, FieldBase, FieldMetrics, FieldTuning},
    toast::elastic::{ElasticToastTokens, ToastBase, ToastMetrics, ToastTuning},
    tooltip::elastic::{ElasticTooltipTokens, TooltipBase, TooltipMetrics, TooltipTuning},
};

/// The control height the owner's paddings were drawn at, px: a touch target.
pub(crate) const DESIGN_TARGET: f32 = ElasticBase::DEFAULT.target;

/// `steps` grid units `u` of padding, radius or icon, drawn for a [`DESIGN_TARGET`] control, on a control `target`
/// tall: the same share of it, even. At the design's own target it is `steps · u`.
pub(crate) const fn step(steps: f32, u: f32, target: f32) -> f32 {
    even_const(steps * u * target / DESIGN_TARGET)
}

/// A screen's width ([`screen_width`]) → how much bigger or smaller a mouse-driven interface is on it. A small laptop
/// panel gets one step down, a wide desktop monitor one step up. To add a step: a row, widest last.
const SCREEN_STEPS: [(f32, f32); 3] = [(0., 0.875), (1400., 1.), (2400., 1.125)];

/// The least and most a fit goes, a user's zoom included.
const FIT: (f32, f32) = (0.6, 1.5);

/// The sizes everything else derives from. Build one with [`Sizing::of`] or [`Sizing::for_window`], change a field, and
/// give it to [`crate::Theme::neutral_sized`].
#[derive(Clone, Copy, Debug, PartialEq)]
#[non_exhaustive]
pub struct Sizing {
    /// The device's density, which the spacing steps derive from.
    pub density: VisualDensity,
    /// A control's height, px: 44 under a finger, 36 comfortable, 32 under a mouse. Paddings, radii and icons are
    /// shares of it.
    pub target: f32,
    /// The least box a control takes, px, so the pointer can hit it.
    pub hit: f32,
    /// Body and label text, px.
    pub font: f32,
    /// A button's label, px.
    pub button_font: f32,
    /// Captions, helper text, tooltips and badges, px.
    pub small: f32,
    /// The screen fit and zoom already in the numbers above; 1 is none.
    pub fit: f32,
}

/// Density → the padding above and below a control's line of text, in grid units. A line is 20 px, so a control is 44,
/// 36 or 32 px tall.
fn pad_steps(density: VisualDensity) -> f32 {
    match density {
        VisualDensity::Standard => 6.,
        VisualDensity::Comfortable => 4.,
        VisualDensity::Compact => 3.,
    }
}

impl Sizing {
    /// The sizes the widgets were drawn at, whatever the density: 44 px controls and the platform's own least touch
    /// target. The OS looks keep these.
    pub fn design(behaviour: &Behaviour) -> Self {
        Self {
            density: behaviour.primary_input.density(),
            target: DESIGN_TARGET,
            hit: behaviour.min_touch_target.as_f32(),
            font: OverlayBase::DEFAULT.font,
            button_font: ButtonBase::DEFAULT.font,
            small: FieldBase::DEFAULT.small,
            fit: 1.,
        }
    }

    /// The sizes for the device's input: the design's under a finger, denser under a mouse.
    pub fn of(behaviour: &Behaviour) -> Self {
        let design = Self::design(behaviour);
        let base = OverlayBase::DEFAULT;
        let target = base.row() + 2. * pad_steps(design.density) * base.u;
        match design.density {
            VisualDensity::Standard => design,
            // A mouse needs no more room than the control it points at, and a button's label is body text.
            VisualDensity::Comfortable | VisualDensity::Compact => Self {
                target,
                hit: target,
                button_font: design.font,
                ..design
            },
        }
    }

    /// [`Sizing::of`] fitted to the screen `window` is on. A phone or tablet is not fitted: its OS already sizes a
    /// logical px for the screen and the distance it is held at.
    pub fn for_window(behaviour: &Behaviour, window: &Window, cx: &App) -> Self {
        let sizing = Self::of(behaviour);
        match (sizing.density, window.display(cx)) {
            (VisualDensity::Standard, _) | (_, None) => sizing,
            (VisualDensity::Comfortable | VisualDensity::Compact, Some(display)) => {
                sizing.fitted(screen_fit(screen_width(display.bounds().size)))
            }
        }
    }

    /// These sizes times `by` (a user's zoom, a screen's fit): controls on even px, text on whole px, so everything
    /// stays sharp and keeps its proportions.
    pub fn fitted(self, by: f32) -> Self {
        let fit = (self.fit * by).clamp(FIT.0, FIT.1);
        let k = fit / self.fit;
        Self {
            target: even(self.target * k),
            hit: even(self.hit * k),
            font: (self.font * k).round(),
            button_font: (self.button_font * k).round(),
            small: (self.small * k).round(),
            fit,
            ..self
        }
    }

    /// The control height over the design's: what paddings and icons drawn for a 44 px control are multiplied by.
    pub fn ratio(&self) -> f32 {
        self.target / DESIGN_TARGET
    }

    /// `size`, drawn for a 44 px control, at these sizes, on even px.
    pub(crate) fn share(&self, size: Pixels) -> Pixels {
        px(even(size.as_f32() * self.ratio()))
    }

    /// `size`, drawn for text and controls at a fit of 1, at these sizes, on even px: a popup's width and height, its gap
    /// and its margin, which follow the screen but not the pointer.
    pub(crate) fn at_fit(&self, size: Pixels) -> Pixels {
        px(even(size.as_f32() * self.fit))
    }
}

/// `width`, drawn for a line of text `drawn_for` px tall, for one of `font` px, even: a generic widget's width keeps the
/// words it holds on every screen.
pub(crate) const fn at_font(width: f32, font: f32, drawn_for: f32) -> f32 {
    even_const(width * font / drawn_for)
}

/// The width that says how big a screen of `size` is: its long side, but never longer than a 16:9 screen as tall as its
/// short one. So a monitor on its side keeps its sizes, and an X11 screen, which spans every monitor, counts as one.
fn screen_width(size: Size<Pixels>) -> Pixels {
    let (long, short) = (size.width.max(size.height), size.width.min(size.height));
    long.min(short * 16. / 9.)
}

/// The last of [`SCREEN_STEPS`] at or under `width`.
fn screen_fit(width: Pixels) -> f32 {
    SCREEN_STEPS
        .iter()
        .rev()
        .find(|(from, _)| width >= px(*from))
        .map_or(1., |(_, fit)| *fit)
}

/// A widget's tokens: `metrics`, with the feel derived from them.
macro_rules! tokens {
    ($tokens:path, $tuning:path, $metrics:expr) => {{
        let metrics = $metrics;
        $tokens {
            metrics,
            tuning: <$tuning>::derive(&metrics),
        }
    }};
}

impl PartTokens {
    /// Every generic widget's sizes and feel at `sizing`; the parts a look adds stay off. To add a widget: its row.
    pub fn sized(sizing: &Sizing) -> Self {
        use crate::{
            app_bar::elastic as app_bar, bottom_app_bar::elastic as bottom_app_bar,
            button_group::elastic as button_group, calendar::elastic as calendar,
            checkbox::elastic as checkbox, color_picker::elastic as colour, containers,
            date_picker::elastic as date_picker, dialog::elastic as dialog,
            floating_toolbar::elastic as toolbar, level_bar::elastic as level_bar,
            menu::elastic as menu, navigation_drawer::elastic as drawer,
            popover::elastic as popover, progress::elastic as progress, radio::elastic as radio,
            segmented::elastic as segmented, spin_button::elastic as spin,
            spinner::elastic as spinner, split_button::elastic as split,
            tab_bar::elastic as tab_bar, tabs::elastic as tabs, time_dial::elastic as dial,
            time_field::elastic as time_field,
        };
        let Sizing {
            target,
            font,
            button_font,
            small,
            ..
        } = *sizing;
        let grid = Grid {
            target,
            ..Grid::DEFAULT
        };
        let choice = ChoiceBase {
            target,
            font,
            ..ChoiceBase::DEFAULT
        };
        // Buttons that sit together read as a button: its letters.
        let buttons = ChoiceBase {
            font: button_font,
            ..choice
        };
        let overlay = OverlayBase {
            target,
            font,
            ..OverlayBase::DEFAULT
        };
        let picker = PickerBase {
            target,
            font,
            ..PickerBase::DEFAULT
        };
        let field = FieldBase {
            target,
            font,
            small,
            ..FieldBase::DEFAULT
        };
        let list = ListBase {
            field,
            ..ListBase::DEFAULT
        };
        let container = Base {
            target,
            font,
            band: 2. * target,
            ..Base::DEFAULT
        };
        // The containers whose design sizes include a view (its width and height) keep the design's view.
        let carousel = containers::carousel::CarouselMetrics::DESIGN;
        let refresh = containers::refresh::RefreshMetrics::DESIGN;
        let scroll = containers::scroll::ScrollMetrics::DESIGN;
        let swipe = containers::swipe::SwipeMetrics::DESIGN;
        PartTokens {
            // The generic widgets' ring, two grid units off the edge, for an app that turns it on.
            ring: RingTokens {
                visible: false,
                width: None,
                offset: px(2. * ElasticBase::DEFAULT.u),
                animate: true,
            },
            edges: false,
            // What is pressed gives a little (the owner's 0.97, as the generic button).
            press_morph: PressMorph {
                scale: Some(ButtonBase::DEFAULT.press_scale),
                ..PressMorph::default()
            },
            // The owner's, tuned in Scute.
            track: TrackTokens {
                thumb_grows: Some((1.12, 1.25)),
                ..TrackTokens::default()
            },
            // The tick is drawn as a hand draws it, once its box has filled.
            check: CheckDraw { draw_in: true },
            menu_open: MenuOpen::FromTrigger,
            elastic_slider: tokens!(
                ElasticSliderTokens,
                ElasticTuning,
                ElasticMetrics::derive(ElasticBase {
                    target,
                    font,
                    bubble_font: small,
                    ..ElasticBase::DEFAULT
                })
            ),
            elastic_switch: tokens!(
                ElasticSwitchTokens,
                SwitchTuning,
                SwitchMetrics::derive(SwitchBase {
                    target,
                    font,
                    ..SwitchBase::DEFAULT
                })
            ),
            elastic_button: tokens!(
                ElasticButtonTokens,
                ButtonTuning,
                ButtonMetrics::derive(ButtonBase {
                    target,
                    font: button_font,
                    ..ButtonBase::DEFAULT
                })
            ),
            containers: containers::ContainersTokens {
                avatar: tokens!(
                    containers::avatar::AvatarTokens,
                    containers::avatar::AvatarTuning,
                    containers::avatar::AvatarMetrics::derive(container)
                ),
                card: tokens!(
                    containers::card::CardTokens,
                    containers::card::CardTuning,
                    containers::card::CardMetrics::derive(container)
                ),
                carousel: tokens!(
                    containers::carousel::CarouselTokens,
                    containers::carousel::CarouselTuning,
                    containers::carousel::CarouselMetrics::derive(
                        container,
                        carousel.view_w,
                        carousel.view_h
                    )
                ),
                expander: tokens!(
                    containers::expander::ExpanderTokens,
                    containers::expander::ExpanderTuning,
                    containers::expander::ExpanderMetrics::derive(container)
                ),
                list: tokens!(
                    containers::list::ListTokens,
                    containers::list::ListTuning,
                    containers::list::ListMetrics::derive(container)
                ),
                refresh: tokens!(
                    containers::refresh::RefreshTokens,
                    containers::refresh::RefreshTuning,
                    containers::refresh::RefreshMetrics::derive(
                        container,
                        refresh.view_w,
                        refresh.view_h
                    )
                ),
                scroll: tokens!(
                    containers::scroll::ScrollTokens,
                    containers::scroll::ScrollTuning,
                    containers::scroll::ScrollMetrics::derive(
                        container,
                        scroll.view_h,
                        scroll.content_h
                    )
                ),
                swipe: tokens!(
                    containers::swipe::SwipeTokens,
                    containers::swipe::SwipeTuning,
                    containers::swipe::SwipeMetrics::derive(container, swipe.width)
                ),
            },
            pickers: crate::pickers::PickerTokens {
                calendar: tokens!(
                    calendar::CalendarTokens,
                    calendar::CalendarTuning,
                    calendar::CalendarMetrics::derive(picker)
                ),
                field: tokens!(
                    time_field::FieldTokens,
                    time_field::FieldTuning,
                    time_field::FieldMetrics::derive(picker)
                ),
                date_picker: tokens!(
                    date_picker::DatePickerTokens,
                    date_picker::DatePickerTuning,
                    date_picker::DatePickerMetrics::derive(picker)
                ),
                time_dial: tokens!(
                    dial::DialTokens,
                    dial::DialTuning,
                    dial::DialMetrics::derive(picker)
                ),
                colour: tokens!(
                    colour::ColourTokens,
                    colour::ColourTuning,
                    colour::ColourMetrics::derive(picker)
                ),
            },
            elastic_field: tokens!(ElasticFieldTokens, FieldTuning, FieldMetrics::derive(field)),
            elastic_select: ElasticSelectTokens {
                metrics: ListMetrics::derive(list),
                tuning: ListTuning::derive(&list),
            },
            elastic_spinner: tokens!(
                spinner::ElasticSpinnerTokens,
                spinner::SpinnerTuning,
                spinner::SpinnerMetrics::derive(spinner::SpinnerBase {
                    grid,
                    ..spinner::SpinnerBase::DEFAULT
                })
            ),
            elastic_progress: tokens!(
                progress::ElasticProgressTokens,
                progress::ProgressTuning,
                progress::ProgressMetrics::derive(progress::ProgressBase {
                    grid,
                    ..progress::ProgressBase::DEFAULT
                })
            ),
            elastic_level_bar: tokens!(
                level_bar::ElasticLevelBarTokens,
                level_bar::LevelTuning,
                level_bar::LevelMetrics::derive(level_bar::LevelBase {
                    grid,
                    ..level_bar::LevelBase::DEFAULT
                })
            ),
            elastic_skeleton: tokens!(
                ElasticSkeletonTokens,
                SkeletonTuning,
                SkeletonMetrics::derive(SkeletonBase {
                    grid,
                    font,
                    ..SkeletonBase::DEFAULT
                })
            ),
            elastic_badge: tokens!(
                ElasticBadgeTokens,
                BadgeTuning,
                BadgeMetrics::derive(BadgeBase {
                    grid,
                    font: small,
                    ..BadgeBase::DEFAULT
                })
            ),
            elastic_banner: tokens!(
                ElasticBannerTokens,
                BannerTuning,
                BannerMetrics::derive(BannerBase {
                    grid,
                    font,
                    ..BannerBase::DEFAULT
                })
            ),
            elastic_toast: tokens!(
                ElasticToastTokens,
                ToastTuning,
                ToastMetrics::derive(ToastBase {
                    grid,
                    font,
                    ..ToastBase::DEFAULT
                })
            ),
            elastic_tooltip: tokens!(
                ElasticTooltipTokens,
                TooltipTuning,
                TooltipMetrics::derive(TooltipBase {
                    grid,
                    font: small,
                    ..TooltipBase::DEFAULT
                })
            ),
            elastic_checkbox: tokens!(
                checkbox::ElasticCheckboxTokens,
                checkbox::CheckboxTuning,
                checkbox::CheckboxMetrics::derive(choice)
            ),
            elastic_radio: tokens!(
                radio::ElasticRadioTokens,
                radio::RadioTuning,
                radio::RadioMetrics::derive(choice)
            ),
            elastic_segmented: tokens!(
                segmented::ElasticSegmentedTokens,
                segmented::SegmentedTuning,
                segmented::SegmentedMetrics::derive(choice)
            ),
            elastic_button_group: tokens!(
                button_group::ElasticButtonGroupTokens,
                button_group::GroupTuning,
                button_group::GroupMetrics::derive(buttons)
            ),
            elastic_split_button: tokens!(
                split::ElasticSplitTokens,
                split::SplitTuning,
                split::SplitMetrics::derive(buttons)
            ),
            elastic_spin_button: tokens!(
                spin::ElasticSpinTokens,
                spin::SpinTuning,
                spin::SpinMetrics::derive(buttons)
            ),
            popover: tokens!(
                popover::PopoverTokens,
                popover::PopoverTuning,
                popover::PopoverMetrics::derive(overlay)
            ),
            menu: tokens!(
                menu::MenuTokens,
                menu::MenuTuning,
                menu::MenuMetrics::derive(overlay)
            ),
            dialog: tokens!(
                dialog::DialogTokens,
                dialog::DialogTuning,
                dialog::DialogMetrics::derive(overlay)
            ),
            tabs: tokens!(
                tabs::TabsTokens,
                tabs::TabsTuning,
                tabs::TabsMetrics::derive(overlay)
            ),
            tab_bar: tokens!(
                tab_bar::TabBarTokens,
                tab_bar::TabBarTuning,
                tab_bar::TabBarMetrics::derive(overlay)
            ),
            app_bar: tokens!(
                app_bar::AppBarTokens,
                app_bar::AppBarTuning,
                app_bar::AppBarMetrics::derive(overlay)
            ),
            bottom_app_bar: tokens!(
                bottom_app_bar::BottomAppBarTokens,
                bottom_app_bar::BottomAppBarTuning,
                bottom_app_bar::BottomAppBarMetrics::derive(overlay)
            ),
            drawer: tokens!(
                drawer::DrawerTokens,
                drawer::DrawerTuning,
                drawer::DrawerMetrics::derive(overlay)
            ),
            floating_toolbar: tokens!(
                toolbar::ToolbarTokens,
                toolbar::ToolbarTuning,
                toolbar::ToolbarMetrics::derive(overlay)
            ),
            centre_ink: true,
            ..PartTokens::default()
        }
    }
}
