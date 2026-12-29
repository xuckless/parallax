//! Layout transitions on GPUI: an element with a layout id that lands somewhere new is painted at a rect that moves
//! there by its [`LayoutTransition`] (Reanimated's `layout` prop). The wrapper pattern of docs/motion-layout-hooks.md:
//! layout-transparent (the child's own layout id), prepaint records the bounds (patch 0096), and the child prepaints
//! under `with_element_offset`, so its hitboxes move with it; fading presets go through `with_element_opacity`
//! (patch 0097). The child keeps its new size: a size change shows at once (animate sizes with `animate_size` or an
//! implicit value).

use std::sync::Arc;

use gpui::{
    AnyElement, App, Bounds, Element, ElementId, Global, GlobalElementId, InspectorElementId,
    InteractiveElement, Interactivity, IntoElement, LayoutId, ParentElement, Pixels, Point,
    SharedString, StatefulInteractiveElement, StyleRefinement, Styled, Window,
};
use web_time::Instant;

use super::{presets::LayoutTransition, size::AnimatedSize, steps::Steps};
use crate::motion::{Motion, MotionKind, ReduceMotion};

/// The layout origins of the elements being prepainted that move their child themselves, innermost last; empty outside
/// prepaint.
#[derive(Default)]
struct LayoutFrames(Vec<Point<Pixels>>);

impl Global for LayoutFrames {}

/// The origin a layout animation measures its place from: that of the nearest [`with_layout_frame`] around it, whose
/// own offset already moves it. Zero without one, and outside prepaint.
pub fn layout_frame(cx: &mut App) -> Point<Pixels> {
    let frames = cx.default_global::<LayoutFrames>();
    frames.0.last().copied().unwrap_or_default()
}

/// Prepaints with `frame` as [`layout_frame`]: for an element that moves or resizes its child itself (parallax-style's
/// morphs), so that a layout animation inside it moves in its space and not a second time.
pub fn with_layout_frame<R>(
    frame: Point<Pixels>,
    window: &mut Window,
    cx: &mut App,
    prepaint: impl FnOnce(&mut Window, &mut App) -> R,
) -> R {
    cx.default_global::<LayoutFrames>().0.push(frame);
    let result = prepaint(window, cx);
    cx.default_global::<LayoutFrames>().0.pop();
    result
}

/// Where a layout-animated element is painted, in layout space (window bounds less the element offset, so scrolling
/// is not a move, and less [`layout_frame`]).
pub(super) struct LayoutState {
    rect: Motion<Bounds<Pixels>>,
    opacity: Motion<f32>,
    /// The layout the running transition goes to.
    target: Bounds<Pixels>,
}

impl LayoutState {
    /// Painted at `rect`, resting there; answers the OS reduce-motion setting by `reduce_motion`.
    pub(super) fn new(rect: Bounds<Pixels>, reduce_motion: ReduceMotion) -> Self {
        LayoutState {
            rect: Motion::new(rect)
                .with_kind(MotionKind::LayoutTransition)
                .with_reduce_motion(reduce_motion),
            opacity: Motion::new(1.)
                .with_kind(MotionKind::LayoutTransition)
                .with_reduce_motion(reduce_motion),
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
            reduce_motion: ReduceMotion::System,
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
    reduce_motion: ReduceMotion,
    child: AnyElement,
}

impl LayoutAnimated {
    /// How the move answers the OS reduce-motion setting (default `System`: reduced, it jumps to the new layout). Read
    /// when the element first appears.
    pub fn with_reduce_motion(mut self, reduce_motion: ReduceMotion) -> Self {
        self.reduce_motion = reduce_motion;
        self
    }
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
        let offset = window.element_offset() + layout_frame(cx);
        let layout = Bounds::new(bounds.origin - offset, bounds.size);
        let previous = window.record_bounds(self.id.clone(), bounds);
        let (now, reduce) = (
            crate::animation_now(cx),
            crate::AppReduceMotion::resolve(cx),
        );
        let (painted, opacity) =
            window.with_element_state(id, |state: Option<LayoutState>, window| {
                // New here: from where the id was last frame if it moved from another parent, else at rest.
                let mut state = state.unwrap_or_else(|| {
                    let from = previous
                        .map_or(layout, |rect| Bounds::new(rect.origin - offset, rect.size));
                    LayoutState::new(from, self.reduce_motion)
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

/// Layout transitions for every child of a parent: siblings spring to their new places when one is inserted, removed,
/// resized or moved (a banner closing, an expander opening, a row inserted or reordered).
pub trait AnimatedLayoutExt: ParentElement + Sized {
    /// Gives each child added after this a [`LayoutExt::layout`] by `transition` (a `Spring`, any `Transition`, or a
    /// Reanimated preset): `div().flex_col().animated_layout("feed", Spring::GENTLE).keyed_children(rows)`. Children
    /// are known by key ([`AnimatedLayout::keyed_child`]) or, added with `child` / `children`, by position. `scope`
    /// names the parent window-wide (patch 0096's bounds history is window-wide), so two parents' keys never meet.
    fn animated_layout(
        self,
        scope: impl Into<SharedString>,
        transition: impl Into<LayoutTransition>,
    ) -> AnimatedLayout<Self> {
        AnimatedLayout {
            parent: self,
            scope: scope.into(),
            transition: transition.into(),
            reduce_motion: ReduceMotion::System,
            position: 0,
        }
    }
}

impl<E: ParentElement> AnimatedLayoutExt for E {}

/// A parent whose children move to their new places by a layout transition (see
/// [`AnimatedLayoutExt::animated_layout`]). Style the parent before or after `animated_layout`: this forwards
/// `Styled` and `InteractiveElement` to it.
pub struct AnimatedLayout<E> {
    parent: E,
    scope: SharedString,
    transition: LayoutTransition,
    reduce_motion: ReduceMotion,
    /// The next unkeyed child's position.
    position: u64,
}

impl<E: ParentElement> AnimatedLayout<E> {
    /// Adds `child`, known by `key` among this parent's children: it keeps its motion when siblings come, go or swap
    /// places. Key children that are inserted, removed or reordered.
    pub fn keyed_child(mut self, key: impl Into<ElementId>, child: impl IntoElement) -> Self {
        let child = self.wrap(key.into(), child.into_any_element());
        self.parent.extend([child]);
        self
    }

    /// Adds `children` as `(key, child)` pairs (see [`Self::keyed_child`]).
    pub fn keyed_children<K: Into<ElementId>, C: IntoElement>(
        mut self,
        children: impl IntoIterator<Item = (K, C)>,
    ) -> Self {
        let children: Vec<AnyElement> = children
            .into_iter()
            .map(|(key, child)| self.wrap(key.into(), child.into_any_element()))
            .collect();
        self.parent.extend(children);
        self
    }

    /// How the moves answer the OS reduce-motion setting (default `System`), for children added after this.
    pub fn with_reduce_motion(mut self, reduce_motion: ReduceMotion) -> Self {
        self.reduce_motion = reduce_motion;
        self
    }

    /// `child` under its window-wide id: the key, named by the scope.
    fn wrap(&self, key: ElementId, child: AnyElement) -> AnyElement {
        LayoutAnimated {
            id: ElementId::NamedChild(Arc::new(key), self.scope.clone()),
            transition: self.transition.clone(),
            reduce_motion: self.reduce_motion,
            child,
        }
        .into_any_element()
    }
}

impl<E: ParentElement> ParentElement for AnimatedLayout<E> {
    /// Children known by position: right for siblings that resize in place (an expander opening moves the ones
    /// below it). A child inserted or removed shifts the positions after it, so key those
    /// ([`AnimatedLayout::keyed_child`]).
    fn extend(&mut self, elements: impl IntoIterator<Item = AnyElement>) {
        let children: Vec<AnyElement> = elements
            .into_iter()
            .map(|child| {
                let key = ElementId::NamedInteger("position".into(), self.position);
                self.position += 1;
                self.wrap(key, child)
            })
            .collect();
        self.parent.extend(children);
    }
}

impl<E: Styled> Styled for AnimatedLayout<E> {
    fn style(&mut self) -> &mut StyleRefinement {
        self.parent.style()
    }
}

impl<E: InteractiveElement> InteractiveElement for AnimatedLayout<E> {
    fn interactivity(&mut self) -> &mut Interactivity {
        self.parent.interactivity()
    }
}

impl<E: StatefulInteractiveElement> StatefulInteractiveElement for AnimatedLayout<E> {}

impl<E: IntoElement> IntoElement for AnimatedLayout<E> {
    type Element = E::Element;

    fn into_element(self) -> Self::Element {
        self.parent.into_element()
    }
}
