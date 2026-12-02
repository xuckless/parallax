//! The navigator's rendering and input glue: routes stacked as Flutter's `Overlay` paints them, the frame ticker for
//! their controllers, and the listeners that turn back buttons, back gestures and Cupertino's edge drag into
//! navigator calls.

use std::{cell::Cell, rc::Rc};

use crate::hero::{self, HeroScope};
use gpui::{
    AnyElement, Bounds, Context, DispatchPhase, ElementId, InteractiveElement, IntoElement,
    MouseButton, NavigationDirection, ParentElement, Pixels, Render, Styled, TouchDragEvent,
    TouchDragKind, TouchDragStart, TouchPhase, VelocityTracker, VelocityTrackerKind, Window,
    canvas, div, prelude::FluentBuilder, px,
};

use super::{
    Back, EdgeSwipe, Navigator, RouteContext, RouteId, SwipeEdge,
    back::{BACK_GESTURE_WIDTH, BackInput},
    history::History,
};

/// Whether a route's page is painted or only kept (Flutter's `Overlay` onstage and offstage children).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Stage {
    Onstage,
    /// Below an opaque route but `maintain_state`: built and laid out, not painted, so its element state survives.
    Offstage,
}

/// The routes the overlay builds, bottom first: every installed route from the top down is onstage until an opaque
/// route that finished its push; below it, routes that maintain state are offstage and the rest are not built.
pub(crate) fn visible_routes(history: &History) -> Vec<(usize, Stage)> {
    let mut onstage = true;
    let mut visible = Vec::new();
    for (index, entry) in history.entries.iter().enumerate().rev() {
        let Some(controller) = &entry.controller else {
            continue;
        };
        match onstage {
            true => {
                visible.push((index, Stage::Onstage));
                // `TransitionRoute._handleStatusChanged`: the overlay entry is opaque only once the push completed.
                onstage = !(entry.route.opaque && controller.status().is_completed());
            }
            false if entry.route.maintain_state => visible.push((index, Stage::Offstage)),
            false => {}
        }
    }
    visible.reverse();
    visible
}

/// Where the navigator was laid out.
#[derive(Default)]
pub(crate) struct Frames {
    bounds: Rc<Cell<Bounds<Pixels>>>,
}

impl Frames {
    #[cfg(test)]
    pub(crate) fn bounds_width(&self) -> Pixels {
        self.bounds.get().size.width
    }

    /// The edge a system back swipe that started at `x` came from.
    pub(crate) fn swipe_edge(&self, x: Pixels) -> SwipeEdge {
        match x < self.bounds.get().center().x {
            true => SwipeEdge::Left,
            false => SwipeEdge::Right,
        }
    }
}

/// Cupertino's edge drag (`_CupertinoBackGestureDetectorState`), fed by GPUI's touch drags.
#[derive(Default)]
pub(crate) enum EdgeDrag {
    #[default]
    Idle,
    /// A touch went down in the edge strip; the navigator competes for its horizontal drag.
    Competing,
    /// The drag won: its velocity tracker and last x.
    Dragging {
        tracker: Box<VelocityTracker>,
        last_x: Pixels,
    },
}

impl Navigator {
    /// Advances the route controllers to this frame and asks for the next frame while any runs.
    fn tick(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.history.set_reduce_motion(cx.reduce_motion());
        if self.history.is_animating() {
            self.history.tick(cx.background_executor().now());
        }
        // A pending hero transition is resolved on the next frame, from what this one measures.
        if self.history.is_animating() || self.heroes.is_pending() {
            window.request_animation_frame();
        }
        self.after_frame(window, cx);
        self.fly_heroes(window, cx);
    }

    /// Starts, diverts and moves hero flights from what the last frame built and measured.
    fn fly_heroes(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let navigator = cx.entity_id();
        let built = self.built.take();
        let locate = |route: RouteId, tag: &ElementId| {
            let hero = window.previous_bounds(&hero::hero_bounds_id(navigator, route, tag))?;
            let page = window.previous_bounds(&hero::page_bounds_id(navigator, route))?;
            Some(Bounds::new(hero.origin - page.origin, hero.size))
        };
        self.heroes.frame(&self.history, &built, &locate);
    }

    /// One touch-drag step for Cupertino's edge drag.
    fn edge_drag(&mut self, event: &TouchDragEvent, window: &mut Window, cx: &mut Context<Self>) {
        let bounds = self.frames.bounds.get();
        let width = f32::from(bounds.size.width).max(1.);
        let in_strip = event.start_position.x - bounds.origin.x < px(BACK_GESTURE_WIDTH);
        let now = cx.background_executor().now();
        let drag = std::mem::take(&mut self.drag);
        let (drag, input) = match (drag, event.phase, event.start) {
            (EdgeDrag::Idle, TouchPhase::Started, TouchDragStart::Down) if in_strip => {
                window.compete_for_touch_drag(TouchDragKind::Horizontal);
                (EdgeDrag::Competing, None)
            }
            (EdgeDrag::Competing, TouchPhase::Started, TouchDragStart::PastSlop(_)) => {
                let mut tracker = Box::new(VelocityTracker::with_kind(
                    VelocityTrackerKind::LeastSquares,
                ));
                tracker.add_position(now, event.position);
                let last_x = event.position.x;
                (
                    EdgeDrag::Dragging { tracker, last_x },
                    Some(BackInput::DragStart),
                )
            }
            (
                EdgeDrag::Dragging {
                    mut tracker,
                    last_x,
                },
                TouchPhase::Moved,
                _,
            ) => {
                tracker.add_position(now, event.position);
                let delta = f32::from(event.position.x - last_x) / width;
                let last_x = event.position.x;
                (
                    EdgeDrag::Dragging { tracker, last_x },
                    Some(BackInput::DragUpdate { delta }),
                )
            }
            (EdgeDrag::Dragging { tracker, .. }, TouchPhase::Ended, _) => {
                let velocity = tracker.get_velocity(now).x / width;
                (EdgeDrag::Idle, Some(BackInput::DragEnd { velocity }))
            }
            // This can be called even if start is not called, paired with the "down" event that we don't consider.
            (EdgeDrag::Dragging { .. }, TouchPhase::Cancelled, _) => {
                (EdgeDrag::Idle, Some(BackInput::DragEnd { velocity: 0. }))
            }
            // A drag the navigator did not win, or one outside the strip.
            (
                EdgeDrag::Competing | EdgeDrag::Idle,
                TouchPhase::Ended | TouchPhase::Cancelled,
                _,
            ) => (EdgeDrag::Idle, None),
            (drag, _, _) => (drag, None),
        };
        self.drag = drag;
        if let Some(input) = input {
            self.history.back(input);
            self.after(window, cx);
        }
    }

    /// Runs what a frame's tick produced, without asking for another render.
    pub(crate) fn after_frame(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let reduce_motion = cx.reduce_motion();
        for event in self.history.take_events() {
            let built = &self.built;
            self.heroes
                .observe(&event, &self.history, reduce_motion, |route| {
                    built.has_heroes(route)
                });
            cx.emit(event);
        }
        let effects = self.history.take_effects();
        if !effects.is_empty() {
            window.defer(cx, move |window, cx| {
                for effect in effects {
                    super::run_effect(effect, window, cx);
                }
            });
        }
    }

    /// Builds the visible routes, each with its [`RouteContext`].
    fn build_pages(&self, window: &mut Window, cx: &mut Context<Self>) -> Vec<(AnyElement, Stage)> {
        let navigator = cx.entity().downgrade();
        let navigator_id = cx.entity_id();
        let history = &self.history;
        let mut pages = Vec::new();
        for (index, stage) in visible_routes(history) {
            let entry = &history.entries[index];
            let Some(controller) = &entry.controller else {
                continue;
            };
            self.built.add_route(entry.id);
            // A route whose heroes are measured for a flight is built offstage for that frame (`toRoute.offstage`).
            let stage = match self.heroes.is_measuring(entry.id) {
                true => Stage::Offstage,
                false => stage,
            };
            let context = RouteContext {
                id: entry.id,
                name: entry.route.name.clone(),
                animation: controller.value() as f32,
                animation_status: controller.status(),
                secondary_animation: history.animation_value(entry.secondary),
                user_gesture_in_progress: history.user_gesture_in_progress(),
                back_gesture: history.back_gesture_progress(entry.id),
                navigator: navigator.clone(),
                heroes: HeroScope {
                    navigator: navigator_id,
                    route: entry.id,
                    registry: self.built.clone(),
                    hidden: Rc::new(self.heroes.hidden_in(entry.id)),
                },
            };
            // Heroes are located in their page, before its transition moves it.
            let page = div()
                .size_full()
                .relative()
                .child((entry.route.page)(&context, window, cx))
                .child(hero::bounds_recorder(hero::page_bounds_id(
                    navigator_id,
                    entry.id,
                )))
                .into_any_element();
            let page = match &entry.route.transitions {
                Some(transitions) => transitions(&context, page, window, cx),
                None => page,
            };
            pages.push((page, stage));
        }
        pages
    }
}

impl Render for Navigator {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        self.tick(window, cx);
        let pages = self.build_pages(window, cx);
        let handles_back = self.history.handles_back();
        // Listen while a swipe could start, and through a drag in progress (its route is no longer at rest).
        let edge_drag = self.edge_swipe == EdgeSwipe::Cupertino
            && (self.history.gesture_target().is_some() || !matches!(self.drag, EdgeDrag::Idle));
        let bounds = self.frames.bounds.clone();
        let navigator = cx.entity().downgrade();
        div()
            .key_context("Navigator")
            .track_focus(&self.focus)
            .relative()
            .size_full()
            .on_action(cx.listener(|this, _: &Back, window, cx| {
                this.maybe_pop(window, cx);
            }))
            .on_mouse_down(
                MouseButton::Navigate(NavigationDirection::Back),
                cx.listener(|this, _, window, cx| {
                    this.maybe_pop(window, cx);
                }),
            )
            // Unclaimed, a back press goes to the platform (Android finishes the Activity).
            .when(handles_back, |this| {
                this.on_back_gesture(cx.listener(|this, event, window, cx| {
                    this.handle_back_gesture(event, window, cx);
                }))
            })
            .children(pages.into_iter().map(|(page, stage)| {
                div()
                    .absolute()
                    .inset_0()
                    .size_full()
                    .when(stage == Stage::Offstage, |this| this.invisible())
                    .child(page)
            }))
            .children(hero::flight_layer(
                self.heroes.flights(),
                cx.entity_id(),
                bounds.clone(),
                window,
                cx,
            ))
            .child(
                canvas(
                    move |navigator_bounds, _, _| bounds.set(navigator_bounds),
                    move |_, (), window, _| {
                        if !edge_drag {
                            return;
                        }
                        window.on_mouse_event(move |event: &TouchDragEvent, phase, window, cx| {
                            if phase != DispatchPhase::Bubble {
                                return;
                            }
                            // The navigator is gone once its window closes; nothing to drag then.
                            let _ = navigator
                                .update(cx, |navigator, cx| navigator.edge_drag(event, window, cx));
                        });
                    },
                )
                .absolute()
                .inset_0()
                .size_full(),
            )
    }
}
