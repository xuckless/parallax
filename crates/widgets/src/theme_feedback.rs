// Values ported from flutter/flutter packages/flutter/lib/src/material/snack_bar.dart, progress_indicator.dart,
// badge.dart and packages/flutter/lib/src/cupertino/activity_indicator.dart @ 3.50.1 (durations, sizes, stroke
// widths). Copyright 2014 The Flutter Authors. BSD-3-Clause, see third_party/flutter/LICENSE. The toast stack's
// geometry (width, peek, gap, scale step, visible count) is gpui-kit's `ToastMotion::sonner`
// (longbridge/gpui-kit crates/base/src/toast.rs @ 57db94a, Apache-2.0, see third_party/gpui-kit/LICENSE).

//! The feedback widgets' theme group (`theme.feedback`): status colours for toasts and badges, and the toast,
//! progress, spinner, skeleton and badge rows. Plain data like every token group; how to add one:
//! docs/widgets-theme.md. Which widget reads what: docs/widgets-feedback.md.

use std::time::Duration;

use gpui::{Hsla, Pixels, hsla, px};
use parallax_motion::{Curves, Spring, Timing, Transition};

use crate::{Appearance, ColorTokens, swipe::Dismiss, theme_tokens::EXIT};

/// gpui-kit's Sonner entrance.
const TOAST_ENTER: Duration = Duration::from_millis(400);

/// A status: what a toast or badge says about its message. Picks a [`StatusColors`] row.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum Status {
    /// No particular status: the surface's colours.
    Neutral,
    /// Something worth knowing.
    Info,
    /// Something went well.
    Success,
    /// Something needs attention.
    Warning,
    /// Something failed or is destructive.
    Danger,
}

/// A status's fill and the text on it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct StatusColor {
    /// The background.
    pub fill: Hsla,
    /// Text and icons on `fill`.
    pub foreground: Hsla,
}

/// Colour per [`Status`], one field each.
#[derive(Clone, Copy, Debug, PartialEq)]
#[non_exhaustive]
pub struct StatusColors {
    /// [`Status::Neutral`].
    pub neutral: StatusColor,
    /// [`Status::Info`].
    pub info: StatusColor,
    /// [`Status::Success`].
    pub success: StatusColor,
    /// [`Status::Warning`].
    pub warning: StatusColor,
    /// [`Status::Danger`].
    pub danger: StatusColor,
}

impl StatusColors {
    /// The row of `status`. Add a status with a field and a row here.
    pub fn of(&self, status: Status) -> StatusColor {
        match status {
            Status::Neutral => self.neutral,
            Status::Info => self.info,
            Status::Success => self.success,
            Status::Warning => self.warning,
            Status::Danger => self.danger,
        }
    }

    /// The neutral preset's status colours: shadcn's info, success and warning hues at 4.5:1 or more under their text, danger from the palette, neutral
    /// the inverse surface (Material's snack bar).
    pub fn neutral(appearance: Appearance, colors: &ColorTokens) -> Self {
        let on = |fill: Hsla, foreground: Hsla| StatusColor { fill, foreground };
        let (light, dark) = (hsla(0., 0., 0.98, 1.), hsla(0., 0., 0.09, 1.));
        // Appearance → (info, success, warning) fills; text is the contrasting neutral.
        let (info, success, warning, text) = match appearance {
            Appearance::Light => (
                hsla(0.6, 0.83, 0.45, 1.),
                hsla(0.4, 0.7, 0.3, 1.),
                hsla(0.1, 0.9, 0.33, 1.),
                light,
            ),
            Appearance::Dark => (
                hsla(0.6, 0.9, 0.7, 1.),
                hsla(0.4, 0.6, 0.6, 1.),
                hsla(0.12, 0.9, 0.6, 1.),
                dark,
            ),
        };
        Self {
            neutral: on(colors.foreground, colors.background),
            info: on(info, text),
            success: on(success, text),
            warning: on(warning, text),
            danger: on(colors.danger, colors.danger_foreground),
        }
    }
}

/// Toasts: their box, the stack (gpui-kit's Sonner geometry) and how long one stays.
#[derive(Clone, Copy, Debug, PartialEq)]
#[non_exhaustive]
pub struct ToastTokens {
    /// The widest a toast grows with its words, capped by the window (Sonner's 356). On a compact window
    /// ([`crate::SizeClass::Compact`]) every toast takes the width there is.
    pub width: Pixels,
    /// The narrowest a toast is, however few its words: half its widest.
    pub min_width: Pixels,
    /// Gap between toasts when the stack is expanded.
    pub gap: Pixels,
    /// How much of each toast behind shows while the stack is collapsed.
    pub peek: Pixels,
    /// Fraction of the width each collapsed layer behind loses.
    pub scale_step: f32,
    /// Toasts shown at once in a stack (Sonner's `visibleToasts`).
    pub max_visible: usize,
    /// How long a toast stays before it goes by itself (Flutter's `_snackBarDisplayDuration`, Sonner's 4 s).
    pub duration: Duration,
    /// Space between a toast's icon, text and buttons.
    pub spacing: Pixels,
    /// A status icon's box.
    pub icon: Pixels,
    /// When a swipe sends a toast away: Flutter's `Dismissible` rule.
    pub swipe_dismiss: Dismiss,
}

/// A progress bar.
#[derive(Clone, Copy, Debug, PartialEq)]
#[non_exhaustive]
pub struct ProgressTokens {
    /// Bar thickness (Material's `_kLinearProgressIndicatorHeight`, 4).
    pub height: Pixels,
    /// One run of the indeterminate animation (Flutter's `_kIndeterminateLinearDuration`, 1800 ms).
    pub period: Duration,
}

/// The spinner's looks.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum SpinnerLook {
    /// Material's circular indicator: an arc that grows, shrinks and turns.
    Circular,
    /// iOS's activity indicator: eight spokes, the bright one turning.
    Spokes,
    /// Material 3 Expressive's loading indicator: a filled shape morphing through seven rounded polygons as it turns
    /// (a value morphs a circle into a soft burst). Drawn at 38/48 of the spinner's box.
    Morph,
}

/// The spinner: which look, its size and timing.
#[derive(Clone, Copy, Debug, PartialEq)]
#[non_exhaustive]
pub struct SpinnerTokens {
    /// The look a spinner takes unless it picks one.
    pub look: SpinnerLook,
    /// Diameter (Cupertino's radius 10 → 20).
    pub size: Pixels,
    /// The circular look's line width (Material 3's `CircularProgressIndicator` 4 at 48; 2.5 at Cupertino's size).
    pub stroke: Pixels,
    /// One turn of the spokes (Cupertino's 1 s).
    pub spokes_period: Duration,
    /// The circular look's whole cycle (Flutter's `_kIndeterminateCircularDuration`, 1333 × 2222 ms).
    pub circular_period: Duration,
}

/// How a skeleton shows it is loading.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum SkeletonEffect {
    /// Fades between full and half opacity (gpui-kit's skeleton).
    Pulse,
    /// A light band sweeps across (flutter_animate's shimmer).
    Shimmer,
}

/// Skeleton placeholders.
#[derive(Clone, Copy, Debug, PartialEq)]
#[non_exhaustive]
pub struct SkeletonTokens {
    /// How a skeleton shows it is loading.
    pub effect: SkeletonEffect,
    /// One pulse or sweep (gpui-kit pulses over 2 s, flutter_animate sweeps over 1 s).
    pub period: Duration,
    /// The placeholder's fill.
    pub fill: Hsla,
    /// The shimmer's band.
    pub highlight: Hsla,
    /// A text line's height.
    pub line_height: Pixels,
    /// The gap between text lines.
    pub line_gap: Pixels,
}

/// Badges (Flutter's Material 3 `Badge`); a count's text is `theme.text.caption_small`.
#[derive(Clone, Copy, Debug, PartialEq)]
#[non_exhaustive]
pub struct BadgeTokens {
    /// A dot's diameter (`smallSize`, 6).
    pub dot: Pixels,
    /// A count's or text's height (`largeSize`, 16).
    pub height: Pixels,
    /// Padding beside a count's text (Material 3's 4).
    pub padding_x: Pixels,
    /// The largest count shown; above it, `{max}+` (gpui-kit's 99).
    pub max: usize,
    /// The badge's status colour.
    pub status: Status,
}

/// The transitions the feedback widgets run by default: toast enter, exit, stack reflow and swipe; a progress
/// value change. A widget's `<Widget>Motion` starts from these.
#[derive(Clone)]
#[non_exhaustive]
pub struct FeedbackMotionTokens {
    /// A toast coming in (gpui-kit's Sonner 400 ms).
    pub toast_enter: Transition,
    /// A toast going, 20 % faster.
    pub toast_exit: Transition,
    /// Toasts moving to new places when one comes or goes, or the stack expands (gpui-kit: a spring).
    pub toast_reflow: Transition,
    /// A toast let go short of dismissal, going back (Flutter's `Dismissible` reverse).
    pub toast_settle: Transition,
    /// A progress bar's or ring's value moving to a new one.
    pub progress: Transition,
}

/// `theme.feedback`: toasts, progress, spinner, skeleton and badge.
#[derive(Clone)]
#[non_exhaustive]
pub struct FeedbackTokens {
    /// Fill and text per status, for toasts and badges.
    pub status: StatusColors,
    /// Toast size, stacking and duration.
    pub toast: ToastTokens,
    /// A progress bar's height and endless period.
    pub progress: ProgressTokens,
    /// The spinner's look, size and timing.
    pub spinner: SpinnerTokens,
    /// Skeleton effect, colours and line size.
    pub skeleton: SkeletonTokens,
    /// Badge sizes, cap and colour.
    pub badge: BadgeTokens,
    /// The feedback widgets' default transitions.
    pub motion: FeedbackMotionTokens,
}

impl FeedbackTokens {
    /// The neutral preset's feedback rows on `colors` at `sizing`.
    pub fn sized(appearance: Appearance, colors: &ColorTokens, sizing: &crate::Sizing) -> Self {
        let design = Self::neutral(appearance, colors);
        let (toast, badge) = (design.toast, design.badge);
        Self {
            toast: ToastTokens {
                width: sizing.at_fit(toast.width),
                min_width: sizing.at_fit(toast.min_width),
                gap: sizing.at_fit(toast.gap),
                peek: sizing.at_fit(toast.peek),
                spacing: sizing.share(toast.spacing),
                icon: sizing.at_fit(toast.icon),
                ..toast
            },
            progress: ProgressTokens {
                height: sizing.at_fit(design.progress.height),
                ..design.progress
            },
            spinner: SpinnerTokens {
                size: sizing.at_fit(design.spinner.size),
                ..design.spinner
            },
            skeleton: SkeletonTokens {
                line_height: sizing.at_fit(design.skeleton.line_height),
                line_gap: sizing.at_fit(design.skeleton.line_gap),
                ..design.skeleton
            },
            badge: BadgeTokens {
                dot: sizing.at_fit(badge.dot),
                height: sizing.at_fit(badge.height),
                padding_x: sizing.at_fit(badge.padding_x),
                ..badge
            },
            ..design
        }
    }

    /// The neutral preset's feedback rows on `colors`, at the size they were drawn.
    pub fn neutral(appearance: Appearance, colors: &ColorTokens) -> Self {
        Self {
            status: StatusColors::neutral(appearance, colors),
            toast: ToastTokens {
                width: px(356.),
                min_width: px(178.),
                gap: px(14.),
                peek: px(14.),
                scale_step: 0.05,
                max_visible: 3,
                duration: Duration::from_millis(4000),
                spacing: px(12.),
                icon: px(20.),
                swipe_dismiss: Dismiss::DISMISSIBLE,
            },

            progress: ProgressTokens {
                height: px(4.),
                period: Duration::from_millis(1800),
            },
            spinner: SpinnerTokens {
                look: SpinnerLook::Circular,
                size: px(20.),
                stroke: px(2.5),
                spokes_period: Duration::from_secs(1),
                circular_period: Duration::from_millis(1333 * 2222),
            },
            skeleton: SkeletonTokens {
                effect: SkeletonEffect::Pulse,
                period: Duration::from_millis(1500),
                fill: colors.muted,
                // White: flutter_animate's 50 % on a light fill, a glint on a dark one.
                highlight: hsla(
                    0.,
                    0.,
                    1.,
                    match appearance {
                        Appearance::Light => 0.5,
                        Appearance::Dark => 0.08,
                    },
                ),
                line_height: px(12.),
                line_gap: px(8.),
            },
            badge: BadgeTokens {
                dot: px(6.),
                height: px(16.),
                padding_x: px(4.),
                max: 99,
                status: Status::Danger,
            },
            motion: FeedbackMotionTokens {
                toast_enter: Timing::new(TOAST_ENTER, Curves::EASE_OUT).into(),
                toast_exit: Timing::new(TOAST_ENTER.mul_f32(EXIT), Curves::EASE_IN).into(),
                toast_reflow: Spring::with_duration(TOAST_ENTER, 1.).into(),
                toast_settle: Spring::SNAPPY.into(),
                progress: Timing::new(Duration::from_millis(250), Curves::EASE_OUT).into(),
            },
        }
    }
}
