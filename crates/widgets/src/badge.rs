// Ported from longbridge/gpui-kit crates/component/src/badge.rs @ 57db94a (a count capped at `max` as "{max}+",
// hidden at 0; a dot; anchored on the child's top end corner with logical insets, so it mirrors in right to left).
// Copyright 2024 - 2026 Longbridge. Apache-2.0, see third_party/gpui-kit/LICENSE.
//
// Sizes from flutter/flutter packages/flutter/lib/src/material/badge.dart @ 3.50.1 (Material 3 `smallSize` 6 and
// `largeSize` 16, the label's padding; `Badge.count`'s `maxCount` cap). Copyright 2014 The Flutter Authors.
// BSD-3-Clause, see third_party/flutter/LICENSE.
//
// Changed: the badge folds into its child's accessibility description (screen readers hear "Inbox, button, 3 new"),
// its own shape hidden; content is one `BadgeContent`; the corner is one of four logical corners; colour from the
// theme's status row; it fades in and out (`BadgeMotion`). Dropped: the icon badge (Parallax has no icon set: pass
// text, or style the badge part).

//! A badge on an element: a count, a dot or a short text at one of its corners. See docs/widgets-feedback.md.

use gpui::{
    AnyElement, App, ElementId, InteractiveElement as _, IntoElement, ParentElement as _,
    RenderOnce, SharedString, StatefulInteractiveElement, StyleRefinement, Styled, Window, div,
    prelude::FluentBuilder as _,
};
use parallax_motion::Transition;

use crate::{
    ActiveTheme as _, Customize, LayoutDirection, State, StateStyle, Status, StyleSheet,
    StyledExt as _, animate::Tracked, theme_text::Typeset as _,
};

/// What a badge shows.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum BadgeContent {
    /// A number, capped at the theme's `feedback.badge.max` (or [`Badge::max`]) as "99+"; hidden at 0.
    Count(usize),
    /// A dot: something is new.
    Dot,
    /// A short text ("New").
    Text(SharedString),
}

/// Which corner of its child a badge sits on; start and end follow the layout direction.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BadgeCorner {
    /// The top corner on the end side (top right in left to right).
    TopEnd,
    /// The top corner on the start side (top left in left to right).
    TopStart,
    /// The bottom corner on the end side.
    BottomEnd,
    /// The bottom corner on the start side.
    BottomStart,
}

/// A badge's pieces, for [`Badge::part`]. GPUI's `Styled` on the badge styles the box around its child.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum BadgePart {
    /// The badge's shape: fill, size, radius, where it sits.
    Badge,
    /// Its text.
    Label,
}

/// The transitions a badge runs; defaults from `theme.motion`. Change them with [`Badge::motion`].
#[derive(Clone)]
#[non_exhaustive]
pub struct BadgeMotion {
    /// Fading in when it appears and out when it goes (`theme.motion.open`).
    pub show: Transition,
}

impl BadgeMotion {
    /// The theme's transitions for a badge.
    pub fn from_theme(motion: &crate::MotionTokens) -> Self {
        Self {
            show: motion.open.clone(),
        }
    }

    /// Fades the badge in and out with `transition`.
    pub fn show(mut self, transition: impl Into<Transition>) -> Self {
        self.show = transition.into();
        self
    }
}

/// The text a badge shows for `content` with counts capped at `max`, or `None` when it shows no text (a dot) or
/// nothing at all (a zero count: `visible` says which).
pub(crate) fn badge_text(content: &BadgeContent, max: usize) -> (bool, Option<SharedString>) {
    match content {
        BadgeContent::Count(0) => (false, None),
        BadgeContent::Count(count) if *count > max => (true, Some(format!("{max}+").into())),
        BadgeContent::Count(count) => (true, Some(count.to_string().into())),
        BadgeContent::Dot => (true, None),
        BadgeContent::Text(text) => (true, Some(text.clone())),
    }
}

/// A badge on `child`, which keeps its own role and focus; the badge's text (or [`Badge::accessibility_label`])
/// becomes the child's accessibility description, replacing one the child set.
#[derive(IntoElement)]
pub struct Badge<E: StatefulInteractiveElement + IntoElement + 'static> {
    id: ElementId,
    child: E,
    style: StyleRefinement,
    parts: StyleSheet<BadgePart>,
    content: BadgeContent,
    corner: BadgeCorner,
    max: Option<usize>,
    status: Option<Status>,
    label: Option<SharedString>,
    motion: Option<Customize<BadgeMotion>>,
}

impl<E: StatefulInteractiveElement + IntoElement + 'static> Badge<E> {
    /// A badge with `content` on `child`'s top end corner; `id` keys its fade.
    pub fn new(id: impl Into<ElementId>, content: BadgeContent, child: E) -> Self {
        Self {
            id: id.into(),
            child,
            style: StyleRefinement::default(),
            parts: StyleSheet::default(),
            content,
            corner: BadgeCorner::TopEnd,
            max: None,
            status: None,
            label: None,
            motion: None,
        }
    }

    /// Puts the badge on `corner` of its child (default: top end).
    pub fn corner(mut self, corner: BadgeCorner) -> Self {
        self.corner = corner;
        self
    }

    /// The largest count shown before "{max}+" (default: the theme's 99).
    pub fn max(mut self, max: usize) -> Self {
        self.max = Some(max);
        self
    }

    /// The badge's colour row (default: the theme's `feedback.badge.status`, danger).
    pub fn status(mut self, status: Status) -> Self {
        self.status = Some(status);
        self
    }

    /// What screen readers add to the child ("3 unread messages"); default: the badge's text. A dot says nothing
    /// unless given one.
    pub fn accessibility_label(mut self, label: impl Into<SharedString>) -> Self {
        self.label = Some(label.into());
        self
    }

    /// Styles `part` in every state, over the theme's look.
    pub fn part(mut self, part: BadgePart, build: impl FnOnce(StateStyle) -> StateStyle) -> Self {
        self.parts = self.parts.part(part, build);
        self
    }

    /// The badge sets no state of its own; here for the shared contract.
    pub fn part_state(
        mut self,
        part: BadgePart,
        state: State,
        build: impl FnOnce(StateStyle) -> StateStyle,
    ) -> Self {
        self.parts = self.parts.part_state(part, state, build);
        self
    }

    /// Changes its transitions, starting from the theme's.
    pub fn motion(mut self, build: impl Fn(BadgeMotion) -> BadgeMotion + 'static) -> Self {
        self.motion = Some(std::rc::Rc::new(build));
        self
    }
}

impl<E: StatefulInteractiveElement + IntoElement + 'static> Styled for Badge<E> {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}

impl<E: StatefulInteractiveElement + IntoElement + 'static> RenderOnce for Badge<E> {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = cx.theme().clone();
        let tokens = theme.feedback.badge;
        let color = theme
            .feedback
            .status
            .of(self.status.unwrap_or(tokens.status));
        let reduce = theme.motion.reduce_motion;
        let parts = theme.styles.badge.then(&self.parts);
        let motion = BadgeMotion::from_theme(&theme.motion);
        let motion = match self.motion {
            Some(build) => build(motion),
            None => motion,
        };
        let rtl = LayoutDirection::global(cx).is_rtl();
        let (visible, text) = badge_text(&self.content, self.max.unwrap_or(tokens.max));
        let target = if visible { 1. } else { 0. };
        let fade = window.use_keyed_state((self.id.clone(), "badge"), cx, |_, _| {
            Tracked::at(target, reduce)
        });
        let opacity = fade.update(cx, |fade, cx| {
            fade.aim(target, &motion.show, true);
            fade.motion.sample(window, cx)
        });
        let description = self
            .label
            .clone()
            .or_else(|| text.clone())
            .filter(|_| visible);
        let child = match description {
            Some(description) => self.child.aria_description(description),
            None => self.child,
        };

        let dot = text.is_none();
        let height = if dot { tokens.dot } else { tokens.height };
        // Corner → (top, end) edge; the badge's centre sits on the child's corner for a count, inside it for a dot.
        let (top, end) = match self.corner {
            BadgeCorner::TopEnd => (true, true),
            BadgeCorner::TopStart => (true, false),
            BadgeCorner::BottomEnd => (false, true),
            BadgeCorner::BottomStart => (false, false),
        };
        let inset = if dot { gpui::px(0.) } else { -height / 2. };
        let right = end != rtl;
        let badge: Option<AnyElement> = (opacity > 0.).then(|| {
            div()
                .debug_selector(|| "badge".into())
                .absolute()
                .map(|this| {
                    if top {
                        this.top(inset)
                    } else {
                        this.bottom(inset)
                    }
                })
                .map(|this| {
                    if right {
                        this.right(inset)
                    } else {
                        this.left(inset)
                    }
                })
                .flex()
                .items_center()
                .justify_center()
                .h(height)
                .min_w(height)
                .when(!dot, |this| this.px(tokens.padding_x))
                .rounded(theme.radius.full)
                .bg(color.fill)
                .text_color(color.foreground)
                .typeset(theme.text.caption_small, cx.text_scale_factor())
                .opacity(opacity)
                .when_some(text, |this, text| {
                    this.child(
                        div()
                            .child(text)
                            .refine_style(&parts.resolve(BadgePart::Label, &[])),
                    )
                })
                .refine_style(&parts.resolve(BadgePart::Badge, &[]))
                .into_any_element()
        });
        // The badge hangs from a zero-width box beside the child, on the corner's side, so it follows the child's
        // edge however wide the box around them grows.
        let anchor = div().relative().w_0().children(badge);
        let (before, after) = match right {
            true => (None, Some(anchor)),
            false => (Some(anchor), None),
        };
        div()
            .flex()
            .flex_row()
            .flex_none()
            .children(before)
            .child(child)
            .children(after)
            .refine_style(&self.style)
    }
}

#[cfg(test)]
mod tests;
pub mod elastic; // the generic count badge: digits roll, tabular
