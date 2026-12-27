// Ported from flutter/flutter packages/flutter/lib/src/rendering/animated_size.dart @ 3.50.1
// (ae9b586f34a8443573f82ef57c3bf914a908cbf7). Copyright 2014 The Flutter Authors. BSD-3-Clause, see
// third_party/flutter/LICENSE.
//
// `RenderAnimatedSize`'s four states and its `performLayout`: a box that animates to its child's size, snaps to a
// child that changes size frame after frame, and clips the child while smaller. The size is a `Motion`, so a spring
// keeps its velocity across restarts. Dropped: `alignment` (always centred, Flutter's default), `clipBehavior` (always
// clips while it overflows, Flutter's default `Clip.hardEdge`), tight constraints (GPUI measures the child at its
// max-content size, as `uniform_list` measures an item, so there are no incoming constraints), the detach and resume
// handling (a GPUI element that stops rendering drops its state), `onEnd`.

use gpui::{
    AnyElement, App, AvailableSpace, Bounds, ContentMask, Element, ElementId, GlobalElementId,
    InspectorElementId, LayoutId, Pixels, Size, Style, Window, size,
};
use web_time::Instant;

use crate::motion::{Motion, MotionKind, Transition};

/// Flutter's `RenderAnimatedSizeState` (minus `start`, which is "no state yet").
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum SizeState {
    /// The child's size is taken as stable: animating to it, or resting there.
    Stable,
    /// The child changed size once since it was stable.
    Changed,
    /// The child changes size every frame: the box follows it without animating.
    Unstable,
}

/// What a frame does to the size motion.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Action {
    /// Animate from the current size to the child's.
    Restart,
    /// Jump to the child's size.
    Snap,
    /// Leave the motion be.
    Keep,
}

/// `performLayout`'s switch as a table: state × whether the child's size differs from the target → action, next.
fn next(state: SizeState, child_changed: bool) -> (Action, SizeState) {
    match (state, child_changed) {
        // `_layoutStable`
        (SizeState::Stable, true) => (Action::Restart, SizeState::Changed),
        (SizeState::Stable, false) => (Action::Keep, SizeState::Stable),
        // `_layoutChanged`: changed again, so match it and call it unstable.
        (SizeState::Changed, true) => (Action::Snap, SizeState::Unstable),
        (SizeState::Changed, false) => (Action::Keep, SizeState::Stable),
        // `_layoutUnstable`: keep tracking it until it holds still.
        (SizeState::Unstable, true) => (Action::Snap, SizeState::Unstable),
        (SizeState::Unstable, false) => (Action::Keep, SizeState::Stable),
    }
}

/// An [`AnimatedSize`]'s state across frames.
pub(super) struct SizeMotion {
    size: Motion<Size<Pixels>>,
    /// The child size the box animates to (Flutter's `_sizeTween.end`).
    target: Size<Pixels>,
    state: SizeState,
}

impl SizeMotion {
    /// `_layoutStart`: at the child's size.
    pub(super) fn new(child: Size<Pixels>) -> Self {
        SizeMotion {
            size: Motion::new(child).with_kind(MotionKind::AnimatedSize),
            target: child,
            state: SizeState::Stable,
        }
    }

    /// The child measured `child` this frame; returns the box's size at `now` and whether it still moves.
    pub(super) fn frame(
        &mut self,
        child: Size<Pixels>,
        transition: &Transition,
        now: Instant,
        os_reduce_motion: bool,
    ) -> (Size<Pixels>, bool) {
        let (action, state) = next(self.state, child != self.target);
        match action {
            Action::Restart => self.size.to(child, transition.clone()),
            Action::Snap => self.size.set(child),
            Action::Keep => {}
        }
        (self.state, self.target) = (state, child);
        let moving = self.size.tick(now, os_reduce_motion);
        (self.size.value(), moving)
    }

    #[cfg(test)]
    pub(super) fn state(&self) -> SizeState {
        self.state
    }
}

/// A box animating to its child's size (see [`LayoutExt::animate_size`](super::LayoutExt::animate_size)).
pub struct AnimatedSize {
    pub(super) id: ElementId,
    pub(super) transition: Transition,
    pub(super) child: AnyElement,
}

/// The child's size, measured in request layout.
pub struct Measured(Size<Pixels>);

impl Element for AnimatedSize {
    type RequestLayoutState = Measured;
    type PrepaintState = ();

    fn id(&self) -> Option<ElementId> {
        Some(self.id.clone())
    }

    fn source_location(&self) -> Option<&'static core::panic::Location<'static>> {
        None
    }

    #[allow(
        clippy::expect_used,
        reason = "GPUI passes the id this element returns from `id()`"
    )]
    fn request_layout(
        &mut self,
        id: Option<&GlobalElementId>,
        _inspector_id: Option<&InspectorElementId>,
        window: &mut Window,
        cx: &mut App,
    ) -> (LayoutId, Self::RequestLayoutState) {
        let id = id.expect("AnimatedSize has an id");
        let max_content = size(AvailableSpace::MaxContent, AvailableSpace::MaxContent);
        let child = self.child.layout_as_root(max_content, window, cx);
        let (now, reduce) = (
            cx.background_executor().now(),
            crate::AppReduceMotion::resolve(cx),
        );
        let transition = &self.transition;
        let boxed = window.with_element_state(id, |state: Option<SizeMotion>, window| {
            let mut state = state.unwrap_or_else(|| SizeMotion::new(child));
            let (boxed, moving) = state.frame(child, transition, now, reduce);
            if moving {
                window.request_animation_frame();
            }
            (boxed, state)
        });
        let style = Style {
            size: boxed.map(Into::into),
            ..Default::default()
        };
        (window.request_layout(style, [], cx), Measured(child))
    }

    fn prepaint(
        &mut self,
        _id: Option<&GlobalElementId>,
        _inspector_id: Option<&InspectorElementId>,
        bounds: Bounds<Pixels>,
        child: &mut Self::RequestLayoutState,
        window: &mut Window,
        cx: &mut App,
    ) {
        // Centred (`alignChild` with `Alignment.center`), clipped to the box while it overflows.
        let origin = bounds.center() - Bounds::new(Default::default(), child.0).center();
        window.with_content_mask(mask(bounds, child.0), |window| {
            self.child.prepaint_at(origin, window, cx);
        });
    }

    fn paint(
        &mut self,
        _id: Option<&GlobalElementId>,
        _inspector_id: Option<&InspectorElementId>,
        bounds: Bounds<Pixels>,
        child: &mut Self::RequestLayoutState,
        _: &mut Self::PrepaintState,
        window: &mut Window,
        cx: &mut App,
    ) {
        window.with_content_mask(mask(bounds, child.0), |window| self.child.paint(window, cx));
    }
}

/// The box as a content mask while the child overflows it (`_hasVisualOverflow`), else no mask of its own.
fn mask(bounds: Bounds<Pixels>, child: Size<Pixels>) -> Option<ContentMask<Pixels>> {
    let overflows = bounds.size.width < child.width || bounds.size.height < child.height;
    overflows.then_some(ContentMask::rect(bounds))
}
