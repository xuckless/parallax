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
    AnyElement, App, Bounds, ContentMask, Div, ElementId, InteractiveElement, Interactivity,
    IntoElement, ParentElement, Pixels, RenderOnce, Role, SharedString, Stateful,
    StatefulInteractiveElement, StyleRefinement, Styled, Window, div, fill, linear_color_stop,
    linear_gradient, point, prelude::FluentBuilder as _, relative, size,
};
use parallax_motion::{Curves, Timing};

use crate::{
    ActiveTheme as _, Customize, State, StyleSheet, StyledExt as _,
    animate::{cycle, layout_only, looping, paint_style},
    theme_feedback::{SkeletonEffect, SkeletonTokens},
};

/// A skeleton's pieces, for [`Skeleton::part`]. GPUI's `Styled` on the skeleton styles its box.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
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
    Text {
        /// How many lines.
        lines: usize,
    },
}

/// The transitions a skeleton runs; defaults from `theme.feedback.skeleton`. Change them with
/// [`Skeleton::motion`].
#[derive(Clone)]
#[non_exhaustive]
pub struct SkeletonMotion {
    /// One pulse (there and back) or one sweep, and its curve.
    pub cycle: Timing,
}

impl SkeletonMotion {
    /// The theme's period, eased in and out.
    pub fn from_theme(tokens: &SkeletonTokens) -> Self {
        Self {
            cycle: Timing::new(tokens.period, Curves::EASE_IN_OUT),
        }
    }

    /// Sets one pulse's or sweep's length and curve.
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
    parts: StyleSheet<SkeletonPart>,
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
            parts: StyleSheet::default(),
            shape: SkeletonShape::Rect,
            effect: None,
            motion: None,
        }
    }

    /// Sets what it stands in for. The default is a rectangle.
    pub fn shape(mut self, shape: SkeletonShape) -> Self {
        self.shape = shape;
        self
    }

    /// Pulse or shimmer, over the theme's choice.
    pub fn effect(mut self, effect: SkeletonEffect) -> Self {
        self.effect = Some(effect);
        self
    }
}

crate::state_style::stylable!(
    Skeleton,
    SkeletonPart,
    parts,
    "A skeleton is always `Busy`; `part_state(part, State::Busy, …)` is the same as `part`.",
    SkeletonMotion,
    motion,
    "Changes its transitions, starting from the theme's.",
);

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
    fn render(mut self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        // The theme's sheet under the app's styles (docs/widgets-styling.md).
        self.parts = cx.theme().styles.skeleton.then(&self.parts);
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
        let running = cycle(
            (self.id.clone(), "cycle"),
            motion.cycle.duration,
            reverse,
            window,
            cx,
        );
        let busy = [State::Busy];
        let bone_style = self.parts.resolve(SkeletonPart::Bone, &busy);
        let highlight_style = self.parts.resolve(SkeletonPart::Highlight, &busy);
        let line_height = tokens.line_height;
        let shape = self.shape;
        // A bone's look under its part style: the skeleton colour; and the band's, its part style alone.
        let bone_paint = paint_style(StyleRefinement::default().bg(tokens.fill), &bone_style);
        let band_paint = paint_style(StyleRefinement::default(), &highlight_style);
        let curve = motion.cycle.curve;

        // Each bone is laid out by its element and painted at the loop's phase: dimmed by the pulse, the shimmer's
        // band crossing it.
        let bone = |index: usize, width: f32| -> Div {
            let (bone_paint, band_paint, curve) =
                (bone_paint.clone(), band_paint.clone(), curve.clone());
            div()
                .debug_selector(move || format!("skeleton-bone-{index}"))
                .relative()
                .overflow_hidden()
                .w(relative(width))
                .map(|this| match shape {
                    SkeletonShape::Circle => this.size_full().rounded(radius.full),
                    SkeletonShape::Text { .. } => {
                        this.h(line_height).corners(radius.sm, radius.shape)
                    }
                    SkeletonShape::Rect => this
                        .h_full()
                        .min_h(line_height)
                        .corners(radius.md, radius.shape),
                })
                .refine_style(&layout_only(&bone_style))
                .child(
                    looping(running, move |phase, bounds, window, cx| {
                        let look = look(effect, phase, curve.as_ref());
                        let opacity = match look {
                            Look::Pulse { opacity } => opacity,
                            Look::Shimmer { .. } | Look::Still => 1.,
                        };
                        window.with_element_opacity(Some(opacity), |window| {
                            bone_paint.paint(bounds, window, cx, |_, _| {});
                            if let Look::Shimmer { band_left } = look {
                                let band = Bounds::new(
                                    point(
                                        bounds.left() + bounds.size.width * band_left,
                                        bounds.top(),
                                    ),
                                    size(bounds.size.width * BAND, bounds.size.height),
                                );
                                // Its part style's own look, then two halves: clear to the highlight and back. Clear is
                                // the highlight with no opacity: from clear black the band would have grey edges.
                                let highlight = tokens.highlight;
                                let clear = highlight.opacity(0.);
                                let half = size(band.size.width / 2., band.size.height);
                                let halves = [
                                    (band.origin, (clear, highlight)),
                                    (
                                        point(band.left() + half.width, band.top()),
                                        (highlight, clear),
                                    ),
                                ];
                                let mask = ContentMask::rect(bounds);
                                window.with_content_mask(Some(mask), |window| {
                                    band_paint.paint(band, window, cx, |_, _| {});
                                    for (origin, (from, to)) in halves {
                                        let gradient = linear_gradient(
                                            90.,
                                            linear_color_stop(from, 0.),
                                            linear_color_stop(to, 1.),
                                        );
                                        window
                                            .paint_quad(fill(Bounds::new(origin, half), gradient));
                                    }
                                });
                            }
                        });
                    })
                    .absolute()
                    .size_full(),
                )
        };
        let gap: Pixels = tokens.line_gap;
        div()
            .id(self.id)
            .aria_hidden(true)
            .flex()
            .flex_col()
            .gap(gap)
            .w_full()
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
    /// An empty group.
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

pub mod elastic;
#[cfg(test)]
mod tests; // the generic skeleton: solid roles, a calm pulse
