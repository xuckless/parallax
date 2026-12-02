//! Layout transitions on GPUI: an element with a layout id that lands somewhere new is painted at a rect that moves
//! there by its [`LayoutTransition`] (Reanimated's `layout` prop). The wrapper pattern of docs/motion-layout-hooks.md:
//! layout-transparent (the child's own layout id), prepaint records the bounds (patch 0096), and the child prepaints
//! under `with_element_offset`, so its hitboxes move with it; fading presets go through `with_element_opacity`
//! (patch 0097). The child keeps its new size: a size change shows at once (animate sizes with `animate_size` or an
//! implicit value).

use gpui::{
    AnyElement, App, Bounds, Element, ElementId, GlobalElementId, InspectorElementId, IntoElement,
    LayoutId, Pixels, Window,
};
use web_time::Instant;

use super::{presets::LayoutTransition, size::AnimatedSize, steps::Steps};
use crate::motion::{Motion, MotionKind};

/// Where a layout-animated element is painted, in layout space (window bounds less the element offset, so scrolling
/// is not a move).
pub(super) struct LayoutState {
    rect: Motion<Bounds<Pixels>>,
    opacity: Motion<f32>,
    /// The layout the running transition goes to.
    target: Bounds<Pixels>,
}

impl LayoutState {
    /// Painted at `rect`, resting there.
    pub(super) fn new(rect: Bounds<Pixels>) -> Self {
        LayoutState {
            rect: Motion::new(rect).with_kind(MotionKind::LayoutTransition),
            opacity: Motion::new(1.).with_kind(MotionKind::LayoutTransition),
            target: rect,
        }
    }

    /// Laid out at `target` this frame: starts `transition` from the painted rect if the layout moved, then advances
    /// to `now`. Returns the rect and opacity to paint at, and whether they still move.
    pub(super) fn frame(
        &mut self,
        target: Bounds<Pixels>,
        transition: &LayoutTransition,
        now: Instant,
        os_reduce_motion: bool,
    ) -> (Bounds<Pixels>, f32, bool) {
        if target != self.target {
            let plan = transition.plan(self.rect.value(), target);
            let (rect, velocity) = (self.rect.value(), self.rect.velocity());
            self.rect
                .drive(Steps::new(rect, velocity, plan.rect.into()));
            match plan.opacity {
                Some(steps) => {
                    self.opacity
                        .drive(Steps::new(self.opacity.value(), 0., vec![steps]))
                }
                None => self.opacity.set(1.),
            }
            self.target = target;
        }
        let moving =
            self.rect.tick(now, os_reduce_motion) | self.opacity.tick(now, os_reduce_motion);
        (self.rect.value(), self.opacity.value(), moving)
    }
}

/// Layout transitions and size animation for any element.
pub trait LayoutExt: IntoElement + Sized {
    /// Paints this element moving to each new place it is laid out at, by `transition`: `row.layout(("row", key),
    /// LinearTransition::default().springify())`. `id` is window-wide (patch 0096's bounds history), so an element
    /// that moves to another parent starts from where it was.
    fn layout(
        self,
        id: impl Into<ElementId>,
        transition: impl Into<LayoutTransition>,
    ) -> LayoutAnimated {
        LayoutAnimated {
            id: id.into(),
            transition: transition.into(),
            child: self.into_any_element(),
        }
    }

    /// A box that animates to this element's size by `transition` and clips it while smaller (Flutter's
    /// `AnimatedSize`; the element is centred in the box). The element is measured at its max-content size.
    fn animate_size(
        self,
        id: impl Into<ElementId>,
        transition: impl Into<crate::motion::Transition>,
    ) -> AnimatedSize {
        AnimatedSize {
            id: id.into(),
            transition: transition.into(),
            child: self.into_any_element(),
        }
    }
}

impl<E: IntoElement> LayoutExt for E {}

/// An element painted where its layout transition has got to (see [`LayoutExt::layout`]).
pub struct LayoutAnimated {
    id: ElementId,
    transition: LayoutTransition,
    child: AnyElement,
}

impl Element for LayoutAnimated {
    type RequestLayoutState = ();
    /// The opacity painted with.
    type PrepaintState = f32;

    fn id(&self) -> Option<ElementId> {
        Some(self.id.clone())
    }

    fn source_location(&self) -> Option<&'static core::panic::Location<'static>> {
        None
    }

    fn request_layout(
        &mut self,
        _id: Option<&GlobalElementId>,
        _inspector_id: Option<&InspectorElementId>,
        window: &mut Window,
        cx: &mut App,
    ) -> (LayoutId, Self::RequestLayoutState) {
        // Layout-transparent, as upstream's `deferred`: the slot is the child's own.
        (self.child.request_layout(window, cx), ())
    }

    #[allow(
        clippy::expect_used,
        reason = "GPUI passes the id this element returns from `id()`"
    )]
    fn prepaint(
        &mut self,
        id: Option<&GlobalElementId>,
        _inspector_id: Option<&InspectorElementId>,
        bounds: Bounds<Pixels>,
        _: &mut Self::RequestLayoutState,
        window: &mut Window,
        cx: &mut App,
    ) -> Self::PrepaintState {
        let id = id.expect("LayoutAnimated has an id");
        let offset = window.element_offset();
        let layout = Bounds::new(bounds.origin - offset, bounds.size);
        let previous = window.record_bounds(self.id.clone(), bounds);
        let (now, reduce) = (cx.background_executor().now(), cx.reduce_motion());
        let (painted, opacity) =
            window.with_element_state(id, |state: Option<LayoutState>, window| {
                // New here: from where the id was last frame if it moved from another parent, else at rest.
                let mut state = state.unwrap_or_else(|| {
                    let from = previous
                        .map_or(layout, |rect| Bounds::new(rect.origin - offset, rect.size));
                    LayoutState::new(from)
                });
                let (painted, opacity, moving) = state.frame(layout, &self.transition, now, reduce);
                if moving {
                    window.request_animation_frame();
                }
                ((painted, opacity), state)
            });
        let opacity = (opacity < 1.).then_some(opacity);
        window.with_element_opacity(opacity, |window| {
            window.with_element_offset(painted.origin - layout.origin, |window| {
                self.child.prepaint(window, cx)
            })
        });
        opacity.unwrap_or(1.)
    }

    fn paint(
        &mut self,
        _id: Option<&GlobalElementId>,
        _inspector_id: Option<&InspectorElementId>,
        _bounds: Bounds<Pixels>,
        _: &mut Self::RequestLayoutState,
        opacity: &mut Self::PrepaintState,
        window: &mut Window,
        cx: &mut App,
    ) {
        let opacity = (*opacity < 1.).then_some(*opacity);
        window.with_element_opacity(opacity, |window| self.child.paint(window, cx));
    }
}
