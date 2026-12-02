// Ported from longbridge/gpui-kit crates/base/src/progress.rs @ 57db94a (`Progress`: progress indicator role, the
// value clamped and exposed with its range, none while indeterminate; `ProgressTrack`, `ProgressIndicator`) and
// crates/component/src/progress/progress.rs (the bar: a track, an indicator from the start edge that animates to a
// new value, the right in right to left; a still bar under reduced motion). Copyright 2024 - 2026 Longbridge.
// Apache-2.0, see third_party/gpui-kit/LICENSE.
//
// The indeterminate animation ports flutter/flutter packages/flutter/lib/src/material/progress_indicator.dart @
// 3.50.1 (`_LinearProgressIndicatorPainter`'s `line1Head`, `line1Tail`, `line2Head`, `line2Tail`,
// `_kIndeterminateLinearDuration`). Copyright 2014 The Flutter Authors. BSD-3-Clause, see
// third_party/flutter/LICENSE. The range (min, max), `aria-valuetext` and busy follow React Aria's `useProgressBar`
// (adobe/react-spectrum, Apache-2.0, see third_party/react-aria/LICENSE).
//
// Dropped: Flutter's track gap and stop indicator. Added: a buffer segment (Material's buffer variant, MUI's
// `variant="buffer"`), parts and motion per the styling contract.

//! A linear progress bar: a value in a range, or endless while the amount is unknown; an optional buffer. See
//! docs/widgets-feedback.md.

use std::time::Duration;

use gpui::{
    App, Div, ElementId, InteractiveElement, Interactivity, IntoElement, ParentElement as _,
    RenderOnce, Role, SharedString, Stateful, StatefulInteractiveElement, StyleRefinement, Styled,
    Window, div, prelude::FluentBuilder as _, relative,
};
use parallax_motion::{
    Curve as _, Transition,
    curves::{Cubic, Interval},
};

use crate::{
    ActiveTheme as _, Customize, LayoutDirection, PartStyles, State, StateStyle, StyledExt as _,
    animate::{Tracked, cycle},
    theme_feedback::FeedbackMotionTokens,
};

/// A progress bar's pieces, for [`ProgressBar::part`]. GPUI's `Styled` on the bar styles its box.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ProgressPart {
    /// The whole length behind the value.
    Track,
    /// The loaded but not yet used part (with [`ProgressBar::buffer`]).
    Buffer,
    /// The value, or the moving lines while endless.
    Indicator,
}

/// The transitions a progress bar runs; defaults from `theme.feedback`. Change them with [`ProgressBar::motion`].
#[derive(Clone)]
pub struct ProgressMotion {
    /// The value moving to a new one (`theme.feedback.motion.progress`).
    pub value: Transition,
    /// One run of the endless animation (`theme.feedback.progress.period`).
    pub period: Duration,
}

impl ProgressMotion {
    pub fn from_theme(motion: &FeedbackMotionTokens, period: Duration) -> Self {
        Self {
            value: motion.progress.clone(),
            period,
        }
    }

    pub fn value(mut self, transition: impl Into<Transition>) -> Self {
        self.value = transition.into();
        self
    }

    pub fn period(mut self, period: Duration) -> Self {
        self.period = period;
        self
    }
}

/// Flutter's four curves over one 1800 ms run: each line's leading (head) and trailing (tail) end.
const LINE_1_HEAD: Interval<Cubic> = Interval {
    begin: 0.,
    end: 750. / 1800.,
    curve: Cubic::new(0.2, 0., 0.8, 1.),
};
const LINE_1_TAIL: Interval<Cubic> = Interval {
    begin: 333. / 1800.,
    end: (333. + 750.) / 1800.,
    curve: Cubic::new(0.4, 0., 1., 1.),
};
const LINE_2_HEAD: Interval<Cubic> = Interval {
    begin: 1000. / 1800.,
    end: (1000. + 567.) / 1800.,
    curve: Cubic::new(0., 0., 0.65, 1.),
};
const LINE_2_TAIL: Interval<Cubic> = Interval {
    begin: 1267. / 1800.,
    // (1267 + 533) / 1800: it ends with the run.
    end: 1.,
    curve: Cubic::new(0.1, 0., 0.45, 1.),
};

/// `_LinearProgressIndicatorPainter.paint`'s two lines at phase `t`: each (tail, head) as fractions of the length
/// from the start edge; a line with no length is not drawn.
pub(crate) fn indeterminate_lines(t: f32) -> [(f32, f32); 2] {
    [
        (LINE_1_TAIL.transform(t), LINE_1_HEAD.transform(t)),
        (LINE_2_TAIL.transform(t), LINE_2_HEAD.transform(t)),
    ]
}

/// A still frame for reduced motion (gpui-kit): one line across the middle.
const STILL: [(f32, f32); 2] = [(0.325, 0.675), (0., 0.)];

/// A linear progress bar. Screen readers hear a progress indicator with its value, minimum and maximum (and
/// [`ProgressBar::value_text`]), or a busy one while it has no value.
#[derive(IntoElement)]
pub struct ProgressBar {
    id: ElementId,
    base: Stateful<Div>,
    style: StyleRefinement,
    parts: PartStyles<ProgressPart>,
    value: Option<f32>,
    min: f32,
    max: f32,
    buffer: Option<f32>,
    label: Option<SharedString>,
    value_text: Option<SharedString>,
    motion: Option<Customize<ProgressMotion>>,
}

impl ProgressBar {
    /// An endless bar in the range 0 to 100.
    pub fn new(id: impl Into<ElementId>) -> Self {
        let id = id.into();
        Self {
            base: div().id(id.clone()),
            id,
            style: StyleRefinement::default(),
            parts: PartStyles::default(),
            value: None,
            min: 0.,
            max: 100.,
            buffer: None,
            label: None,
            value_text: None,
            motion: None,
        }
    }

    /// The value, clamped to the range; `None` while the amount is unknown (endless).
    pub fn value(mut self, value: Option<f32>) -> Self {
        self.value = value;
        self
    }

    /// The range (default 0 to 100); a range with `max` below `min` is empty and shows nothing done.
    pub fn range(mut self, min: f32, max: f32) -> Self {
        self.min = min;
        self.max = max;
        self
    }

    /// How far it is loaded ahead of the value (a video's buffer), in the same range.
    pub fn buffer(mut self, buffer: Option<f32>) -> Self {
        self.buffer = buffer;
        self
    }

    pub fn accessibility_label(mut self, label: impl Into<SharedString>) -> Self {
        self.label = Some(label.into());
        self
    }

    /// What screen readers read for the value ("3 of 10 files"); default: the platform's percentage.
    pub fn value_text(mut self, text: impl Into<SharedString>) -> Self {
        self.value_text = Some(text.into());
        self
    }

    pub fn part(
        mut self,
        part: ProgressPart,
        build: impl FnOnce(StateStyle) -> StateStyle,
    ) -> Self {
        self.parts = self.parts.part(part, build);
        self
    }

    /// Refines `part` while the bar is `Busy` (endless).
    pub fn part_state(
        mut self,
        part: ProgressPart,
        state: State,
        build: impl FnOnce(StateStyle) -> StateStyle,
    ) -> Self {
        self.parts = self.parts.part_state(part, state, build);
        self
    }

    pub fn motion(
        mut self,
        build: impl FnOnce(ProgressMotion) -> ProgressMotion + 'static,
    ) -> Self {
        self.motion = Some(Box::new(build));
        self
    }
}

/// `value`'s place in the range `min..=max`, `0..=1`; nothing in an empty range.
pub(crate) fn fraction(value: f32, min: f32, max: f32) -> f32 {
    let span = max - min;
    if span > 0. {
        ((value - min) / span).clamp(0., 1.)
    } else {
        0.
    }
}

impl InteractiveElement for ProgressBar {
    fn interactivity(&mut self) -> &mut Interactivity {
        self.base.interactivity()
    }
}

impl StatefulInteractiveElement for ProgressBar {}

impl Styled for ProgressBar {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}

/// A segment from `from` to `to` (fractions from the start edge): the left side, or the right in right to left.
fn segment(from: f32, to: f32, rtl: bool) -> Div {
    let start = div().absolute().top_0().h_full().w(relative(to - from));
    match rtl {
        true => start.right(relative(from)),
        false => start.left(relative(from)),
    }
}

impl RenderOnce for ProgressBar {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = cx.theme();
        let tokens = theme.feedback.progress;
        let (colors, radius) = (theme.colors, theme.radius);
        let reduce = theme.motion.reduce_motion;
        let rtl = LayoutDirection::global(cx).is_rtl();
        let motion = ProgressMotion::from_theme(&theme.feedback.motion, tokens.period);
        let ProgressBar {
            id,
            base,
            style,
            parts,
            value,
            min,
            max,
            buffer,
            label,
            value_text,
            motion: customize,
        } = self;
        let motion = match customize {
            Some(build) => build(motion),
            None => motion,
        };
        let states: Vec<State> = value.is_none().then_some(State::Busy).into_iter().collect();
        let resolve = |part| parts.resolve(part, &states);

        let shown = value.map(|value| {
            let target = fraction(value, min, max);
            let shown = window.use_keyed_state((id.clone(), "value"), cx, |_, _| {
                Tracked::at(target, reduce)
            });
            shown.update(cx, |shown, cx| {
                shown.aim(target, &motion.value, true);
                shown.motion.sample(window, cx).clamp(0., 1.)
            })
        });
        let buffer = buffer.map(|buffer| fraction(buffer, min, max));
        let indicator: Vec<Div> = match shown {
            Some(shown) => vec![segment(0., shown, rtl)],
            None => {
                let t = cycle((id.clone(), "cycle"), motion.period, false, window, cx);
                t.map_or(STILL, indeterminate_lines)
                    .into_iter()
                    .filter(|(tail, head)| head > tail)
                    .map(|(tail, head)| segment(tail, head, rtl))
                    .collect()
            }
        };

        base.role(Role::ProgressIndicator)
            .when_some(label, |this, label| this.aria_label(label))
            .aria_min_numeric_value(f64::from(min))
            .aria_max_numeric_value(f64::from(max))
            .map(|this| match value {
                Some(value) => this.aria_numeric_value(f64::from(value.clamp(min, max.max(min)))),
                None => this.aria_busy(true),
            })
            .when_some(value_text, |this, text| this.aria_value(text))
            .relative()
            .w_full()
            .h(tokens.height)
            .rounded(radius.full)
            .overflow_hidden()
            .child(
                div()
                    .debug_selector(|| "progress-track".into())
                    .absolute()
                    .size_full()
                    .bg(colors.primary.opacity(0.2))
                    .refine_style(&resolve(ProgressPart::Track)),
            )
            .when_some(buffer, |this, buffer| {
                this.child(
                    segment(0., buffer, rtl)
                        .debug_selector(|| "progress-buffer".into())
                        .bg(colors.primary.opacity(0.4))
                        .refine_style(&resolve(ProgressPart::Buffer)),
                )
            })
            .children(indicator.into_iter().map(|line| {
                line.debug_selector(|| "progress-indicator".into())
                    .rounded(radius.full)
                    .bg(colors.primary)
                    .refine_style(&resolve(ProgressPart::Indicator))
            }))
            .refine_style(&style)
    }
}

#[cfg(test)]
mod tests;
