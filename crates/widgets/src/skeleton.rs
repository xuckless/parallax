// Ported from longbridge/gpui-kit crates/component/src/skeleton.rs @ 57db94a (a placeholder box in the theme's
// skeleton colour, full width and a line high by default, pulsing between full and half opacity on a bounce of
// ease-in-out). Copyright 2024 - 2026 Longbridge. Apache-2.0, see third_party/gpui-kit/LICENSE.
//
// The shimmer follows flutter_animate's `ShimmerEffect` (gskinner/flutter_animate lib/src/effects/shimmer_effect.dart
// @ v4.5.2: a band clear to 50 % white and back, as wide as the box at the default `size` 1, sweeping from wholly
// before the box to wholly past it; BSD-3-Clause, see third_party/flutter_animate/LICENSE). Changed: shapes (text
// lines, circle, rect), the effect from the theme (`SkeletonEffect`), the loop a parallax-motion controller that
// stops under reduced motion (animate.rs), hidden from screen readers with a busy group around it (`SkeletonGroup`,
// Material's and React Native's skeleton guidance). Dropped: gpui-kit's `secondary` colour (a part style or the
// theme's `skeleton.fill`).

//! Skeleton placeholders: grey shapes where content is loading, pulsing or shimmering. See
//! docs/widgets-feedback.md.

use std::time::Duration;

use gpui::{
    AnyElement, App, Div, ElementId, InteractiveElement, Interactivity, IntoElement, ParentElement,
    Pixels, RenderOnce, Role, SharedString, Stateful, StatefulInteractiveElement, StyleRefinement,
    Styled, Window, div, linear_color_stop, linear_gradient, prelude::FluentBuilder as _, relative,
    transparent_black,
};
use parallax_motion::{Curves, Timing};

use crate::{
    ActiveTheme as _, Customize, PartStyles, State, StateStyle, StyledExt as _,
    animate::cycle,
    theme_feedback::{SkeletonEffect, SkeletonTokens},
};

/// A skeleton's pieces, for [`Skeleton::part`]. GPUI's `Styled` on the skeleton styles its box.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SkeletonPart {
    /// One grey shape (each line of a text skeleton).
    Bone,
    /// The shimmer's light band.
    Highlight,
}

/// What a skeleton stands in for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SkeletonShape {
    /// A box (an image, a card): full width, a line high unless styled.
    Rect,
    /// A circle (an avatar) of the box's height.
    Circle,
    /// Lines of text, the last one shorter.
    Text { lines: usize },
}

/// The transitions a skeleton runs; defaults from `theme.feedback.skeleton`. Change them with
/// [`Skeleton::motion`].
#[derive(Clone)]
pub struct SkeletonMotion {
    /// One pulse (there and back) or one sweep, and its curve.
    pub cycle: Timing,
}

impl SkeletonMotion {
    pub fn from_theme(tokens: &SkeletonTokens) -> Self {
        Self {
            cycle: Timing::new(tokens.period, Curves::EASE_IN_OUT),
        }
    }

    pub fn cycle(mut self, period: Duration, curve: impl parallax_motion::Curve + 'static) -> Self {
        self.cycle = Timing::new(period, curve);
        self
    }
}

/// A placeholder shape. Hidden from screen readers: put skeletons in a [`SkeletonGroup`] (or mark the container
/// they stand in `aria_busy`) so screen readers hear that the content is loading.
#[derive(IntoElement)]
pub struct Skeleton {
    id: ElementId,
    style: StyleRefinement,
    parts: PartStyles<SkeletonPart>,
    shape: SkeletonShape,
    effect: Option<SkeletonEffect>,
    motion: Option<Customize<SkeletonMotion>>,
}

impl Skeleton {
    /// A rectangle.
    pub fn new(id: impl Into<ElementId>) -> Self {
        Self {
            id: id.into(),
            style: StyleRefinement::default(),
            parts: PartStyles::default(),
            shape: SkeletonShape::Rect,
            effect: None,
            motion: None,
        }
    }

    pub fn shape(mut self, shape: SkeletonShape) -> Self {
        self.shape = shape;
        self
    }

    /// Pulse or shimmer, over the theme's choice.
    pub fn effect(mut self, effect: SkeletonEffect) -> Self {
        self.effect = Some(effect);
        self
    }

    pub fn part(
        mut self,
        part: SkeletonPart,
        build: impl FnOnce(StateStyle) -> StateStyle,
    ) -> Self {
        self.parts = self.parts.part(part, build);
        self
    }

    /// A skeleton is always `Busy`; `part_state(part, State::Busy, …)` is the same as `part`.
    pub fn part_state(
        mut self,
        part: SkeletonPart,
        state: State,
        build: impl FnOnce(StateStyle) -> StateStyle,
    ) -> Self {
        self.parts = self.parts.part_state(part, state, build);
        self
    }

    pub fn motion(
        mut self,
        build: impl FnOnce(SkeletonMotion) -> SkeletonMotion + 'static,
    ) -> Self {
        self.motion = Some(Box::new(build));
        self
    }
}

impl Styled for Skeleton {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}

/// The shimmer band's width as a share of the bone's: flutter_animate's default `size` of 1 (its gradient spans the
/// box).
const BAND: f32 = 1.;

/// A shape's bones: each one's width as a fraction. Text's last line of several is 60 % wide (Material's skeleton).
pub(crate) fn bones(shape: SkeletonShape) -> Vec<f32> {
    match shape {
        SkeletonShape::Rect | SkeletonShape::Circle => vec![1.],
        SkeletonShape::Text { lines } => (1..=lines.max(1))
            .map(|line| match line == lines && lines > 1 {
                true => 0.6,
                false => 1.,
            })
            .collect(),
    }
}

/// The look of one frame: the pulse's opacity, or the shimmer band's left edge as a fraction of the bone.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Look {
    Pulse { opacity: f32 },
    Shimmer { band_left: f32 },
    Still,
}

/// What `effect` shows at loop phase `phase` (`None` under reduced motion), after `curve`.
pub(crate) fn look(
    effect: SkeletonEffect,
    phase: Option<f32>,
    curve: &dyn parallax_motion::Curve,
) -> Look {
    match (effect, phase) {
        (_, None) => Look::Still,
        // gpui-kit: `1 - delta * 0.5`, there and back.
        (SkeletonEffect::Pulse, Some(t)) => Look::Pulse {
            opacity: 1. - curve.transform(t) * 0.5,
        },
        // The band enters from the start edge and leaves at the end.
        (SkeletonEffect::Shimmer, Some(t)) => Look::Shimmer {
            band_left: -BAND + curve.transform(t) * (1. + BAND),
        },
    }
}

impl RenderOnce for Skeleton {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = cx.theme();
        let tokens = theme.feedback.skeleton;
        let radius = theme.radius;
        let effect = self.effect.unwrap_or(tokens.effect);
        let motion = SkeletonMotion::from_theme(&tokens);
        let motion = match self.motion {
            Some(build) => build(motion),
            None => motion,
        };
        let reverse = effect == SkeletonEffect::Pulse;
        let phase = cycle(
            (self.id.clone(), "cycle"),
            motion.cycle.duration,
            reverse,
            window,
            cx,
        );
        let look = look(effect, phase, motion.cycle.curve.as_ref());
        let busy = [State::Busy];
        let bone_style = self.parts.resolve(SkeletonPart::Bone, &busy);
        let highlight_style = self.parts.resolve(SkeletonPart::Highlight, &busy);
        let line_height = tokens.line_height;
        let shape = self.shape;

        let bone = |index: usize, width: f32| -> Div {
            div()
                .debug_selector(move || format!("skeleton-bone-{index}"))
                .relative()
                .overflow_hidden()
                .w(relative(width))
                .bg(tokens.fill)
                .map(|this| match shape {
                    SkeletonShape::Circle => this.size_full().rounded(radius.full),
                    SkeletonShape::Text { .. } => this.h(line_height).rounded(radius.sm),
                    SkeletonShape::Rect => this.h_full().min_h(line_height).rounded(radius.md),
                })
                .when_some(
                    match look {
                        Look::Shimmer { band_left } => Some(band_left),
                        Look::Pulse { .. } | Look::Still => None,
                    },
                    |this, band_left| {
                        this.child(
                            band(band_left, tokens.highlight, &highlight_style)
                                .debug_selector(move || format!("skeleton-highlight-{index}")),
                        )
                    },
                )
                .refine_style(&bone_style)
        };
        let opacity = match look {
            Look::Pulse { opacity } => opacity,
            Look::Shimmer { .. } | Look::Still => 1.,
        };
        let gap: Pixels = tokens.line_gap;
        div()
            .id(self.id)
            .aria_hidden(true)
            .flex()
            .flex_col()
            .gap(gap)
            .w_full()
            .opacity(opacity)
            .when(shape == SkeletonShape::Circle, |this| {
                this.size(line_height * 3.)
            })
            .children(
                bones(shape)
                    .into_iter()
                    .enumerate()
                    .map(|(index, width)| bone(index, width)),
            )
            .refine_style(&self.style)
    }
}

/// The shimmer's band at `left` (a fraction of the bone): two halves, clear to `highlight` and back.
fn band(left: f32, highlight: gpui::Hsla, style: &StyleRefinement) -> Div {
    let clear = transparent_black();
    div()
        .absolute()
        .top_0()
        .h_full()
        .left(relative(left))
        .w(relative(BAND))
        .flex()
        .child(div().h_full().w(relative(0.5)).bg(linear_gradient(
            90.,
            linear_color_stop(clear, 0.),
            linear_color_stop(highlight, 1.),
        )))
        .child(div().h_full().w(relative(0.5)).bg(linear_gradient(
            90.,
            linear_color_stop(highlight, 0.),
            linear_color_stop(clear, 1.),
        )))
        .refine_style(style)
}

/// A group of skeletons standing in for content: screen readers hear a busy group with its label ("Loading
/// profile"), not the shapes.
#[derive(IntoElement)]
pub struct SkeletonGroup {
    base: Stateful<Div>,
    label: Option<SharedString>,
    style: StyleRefinement,
    children: Vec<AnyElement>,
}

impl SkeletonGroup {
    pub fn new(id: impl Into<ElementId>) -> Self {
        Self {
            base: div().id(id.into()),
            label: None,
            style: StyleRefinement::default(),
            children: Vec::new(),
        }
    }

    /// What screen readers call it.
    pub fn accessibility_label(mut self, label: impl Into<SharedString>) -> Self {
        self.label = Some(label.into());
        self
    }
}

impl InteractiveElement for SkeletonGroup {
    fn interactivity(&mut self) -> &mut Interactivity {
        self.base.interactivity()
    }
}

impl StatefulInteractiveElement for SkeletonGroup {}

impl Styled for SkeletonGroup {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}

impl ParentElement for SkeletonGroup {
    fn extend(&mut self, elements: impl IntoIterator<Item = AnyElement>) {
        self.children.extend(elements);
    }
}

impl RenderOnce for SkeletonGroup {
    fn render(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        self.base
            .role(Role::Group)
            .aria_busy(true)
            .when_some(self.label, |this, label| this.aria_label(label))
            .flex()
            .flex_col()
            .children(self.children)
            .refine_style(&self.style)
    }
}

#[cfg(test)]
mod tests;
