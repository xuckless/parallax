// Input blocking ported from flutter/flutter packages/flutter/lib/src/widgets/routes.dart @ 3.50.1
// (ae9b586f34a8443573f82ef57c3bf914a908cbf7): `_ModalScopeState._shouldIgnoreFocusRequest` (a route ignores
// pointers while it pops or a user gesture runs) and `ModalRoute._buildModalBarrier` / `buildModalBarrier` (the
// barrier under a route blocks the routes below while it heads forward or rests on top, coloured by `barrierColor`
// through `barrierCurve`). Copyright 2014 The Flutter Authors. BSD-3-Clause, see third_party/flutter/LICENSE.

//! The navigator's rendering and input glue: routes stacked as Flutter's `Overlay` paints them with their barriers,
//! the frame ticker for their controllers, and the listeners that turn back buttons, back gestures and Cupertino's
//! edge drag into navigator calls.

use std::{
    cell::{Cell, RefCell},
    rc::Rc,
};

use crate::hero::{self, HeroScope};
use gpui::{
    AnyElement, BackGestureEvent, BackGesturePhase, Bounds, Context, DispatchPhase, ElementId,
    Hitbox, HitboxBehavior, Hsla, InteractiveElement, IntoElement, MouseButton, MouseDownEvent,
    NavigationDirection, ParentElement, Pixels, Render, Styled, TouchDragEvent, TouchDragKind,
    TouchDragStart, TouchPhase, VelocityTracker, VelocityTrackerKind, Window, canvas, div,
    prelude::FluentBuilder, px,
};

use super::{
    Back, EdgeSwipe, Navigator, RouteContext, RouteId, SwipeEdge,
    back::{BACK_GESTURE_WIDTH, BackInput},
    history::History,
    route::RouteTransition,
};
use crate::{
    curves::{Curve, Curves},
    motion::AnimationStatus,
    transitions::TextDirection,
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

/// How pointer input reaches one route's page, Flutter's rules as data.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct PageInput {
    /// The modal barrier under the page blocks the routes below it, painted in this colour.
    pub(crate) barrier: Option<Hsla>,
    /// The page takes no input (`IgnorePointer`). GPUI cannot pass input through a subtree, so the routes below are
    /// blocked with it; they are under this page's barrier anyway, unless it pops.
    pub(crate) ignore: bool,
}

/// [`PageInput`] for a route with `context`, its transition's barrier colour, and whether an onstage route lies below
/// it.
pub(crate) fn page_input(
    context: &RouteContext,
    barrier_color: Option<Hsla>,
    covers_a_route: bool,
) -> PageInput {
    let animation = context.animation;
    PageInput {
        // `IgnorePointer(ignoring: !animation.isForwardOrCompleted)` around the barrier.
        barrier: (covers_a_route && animation.status.is_forward_or_completed()).then(|| {
            let color = barrier_color.unwrap_or_default();
            // `ColorTween(begin: barrierColor.withAlpha(0), end: barrierColor)` through `barrierCurve`.
            color.opacity(Curves::EASE.transform(animation.value))
        }),
        // `_shouldIgnoreFocusRequest`.
        ignore: animation.status == AnimationStatus::Reverse || context.user_gesture_in_progress,
    }
}

/// Where the navigator was laid out, and its hitbox for back buttons and gestures.
#[derive(Default)]
pub(crate) struct Frames {
    bounds: Rc<Cell<Bounds<Pixels>>>,
    /// Inserted above the pages (and their barriers), so back input reaches the navigator whatever blocks them.
    hitbox: Rc<RefCell<Option<Hitbox>>>,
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
        self.history.observe_directions();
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

    /// One touch-drag step for Cupertino's edge drag, from the start edge (the right one, right to left).
    fn edge_drag(&mut self, event: &TouchDragEvent, window: &mut Window, cx: &mut Context<Self>) {
        let bounds = self.frames.bounds.get();
        let width = f32::from(bounds.size.width).max(1.);
        let direction = self.text_direction;
        let from_start_edge = match direction {
            TextDirection::Ltr => event.start_position.x - bounds.left(),
            TextDirection::Rtl => bounds.right() - event.start_position.x,
        };
        let in_strip = from_start_edge < px(BACK_GESTURE_WIDTH);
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
                let delta = direction.mirror(f32::from(event.position.x - last_x)) / width;
                let last_x = event.position.x;
                (
                    EdgeDrag::Dragging { tracker, last_x },
                    Some(BackInput::DragUpdate { delta }),
                )
            }
            (EdgeDrag::Dragging { tracker, .. }, TouchPhase::Ended, _) => {
                let velocity = direction.mirror(tracker.get_velocity(now).x) / width;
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

    /// One step of a back gesture or back press under the navigator: taken when [`History::takes_back`] says so,
    /// then not offered to the elements around the navigator (nor, unclaimed at its start, to the platform).
    fn back_event(
        &mut self,
        event: &BackGestureEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        let takes = self
            .history
            .takes_back(event.phase == BackGesturePhase::Started, event.source);
        if takes {
            self.handle_back_gesture(event, window, cx);
        }
        takes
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

    /// Builds the visible routes, each with its [`RouteContext`] and how input reaches it.
    fn build_pages(
        &self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Vec<(AnyElement, Stage, PageInput)> {
        let navigator = cx.entity().downgrade();
        let navigator_id = cx.entity_id();
        let history = &self.history;
        let mut pages = Vec::new();
        let mut covers_a_route = false;
        for (index, stage) in visible_routes(history) {
            let entry = &history.entries[index];
            self.built.add_route(entry.id);
            // A route whose heroes are measured for a flight is built offstage for that frame (`toRoute.offstage`).
            let stage = match self.heroes.is_measuring(entry.id) {
                true => Stage::Offstage,
                false => stage,
            };
            let heroes = HeroScope {
                navigator: navigator_id,
                route: entry.id,
                registry: self.built.clone(),
                hidden: Rc::new(self.heroes.hidden_in(entry.id)),
            };
            let context =
                history.route_context(index, self.text_direction, navigator.clone(), heroes);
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
            let (page, barrier_color) = match &entry.transition {
                RouteTransition::Builtin(transition) => {
                    (transition.build(&context, page), transition.barrier_color())
                }
                RouteTransition::Custom(transitions) => {
                    (transitions(&context, page, window, cx), None)
                }
            };
            let input = page_input(&context, barrier_color, covers_a_route);
            covers_a_route |= stage == Stage::Onstage;
            pages.push((page, stage, input));
        }
        pages
    }
}

impl Render for Navigator {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        self.tick(window, cx);
        let pages = self.build_pages(window, cx);
        // Flutter's `Navigator._handleHistoryChanged` → `SystemNavigator.setFrameworkHandlesBack`: Android routes back
        // to the app only while it handles back, the web traps the browser's back button (docs/android-predictive-back.md,
        // docs/web-history.md). The window passes on changes only.
        window.set_framework_handles_back(self.history.handles_back());
        // Listen while a swipe could start, and through a drag in progress (its route is no longer at rest).
        let edge_drag = self.edge_swipe == EdgeSwipe::Cupertino
            && (self.history.gesture_target().is_some() || !matches!(self.drag, EdgeDrag::Idle));
        let bounds = self.frames.bounds.clone();
        let hitbox = self.frames.hitbox.clone();
        let listened = self.frames.hitbox.clone();
        let navigator = cx.entity().downgrade();
        let back_navigator = navigator.clone();
        div()
            .key_context("Navigator")
            .track_focus(&self.focus)
            .relative()
            .size_full()
            .on_action(cx.listener(|this, _: &Back, window, cx| {
                this.maybe_pop(window, cx);
            }))
            // Back buttons and gestures, registered before the pages so a navigator inside a page hears them first,
            // and hit-tested against the navigator's own hitbox, which the pages' barriers don't cover.
            .child(
                canvas(
                    |_, _, _| (),
                    move |_, (), window, _| {
                        let Some(hitbox) = listened.borrow().clone() else {
                            return;
                        };
                        let mouse_hitbox = hitbox.clone();
                        let mouse_navigator = back_navigator.clone();
                        window.on_mouse_event(move |event: &MouseDownEvent, phase, window, cx| {
                            let back = MouseButton::Navigate(NavigationDirection::Back);
                            if phase != DispatchPhase::Bubble
                                || event.button != back
                                || !mouse_hitbox.is_hovered(window)
                            {
                                return;
                            }
                            let popped = mouse_navigator
                                .update(cx, |navigator, cx| navigator.maybe_pop(window, cx));
                            if popped.unwrap_or(false) {
                                cx.stop_propagation();
                            }
                        });
                        window.on_mouse_event(
                            move |event: &BackGestureEvent, phase, window, cx| {
                                // Only a start is hit-tested: later steps go to the navigator that took the start
                                // (`takes_back`), even when a hero shuttle now covers where the gesture began.
                                let starts = event.phase == BackGesturePhase::Started;
                                if phase != DispatchPhase::Bubble
                                    || (starts
                                        && !hitbox.is_hovered_at(event.start_position, window))
                                {
                                    return;
                                }
                                let taken = back_navigator.update(cx, |navigator, cx| {
                                    navigator.back_event(event, window, cx)
                                });
                                // Taken, the gesture is the navigator's; at its start, that tells the platform so.
                                if taken.unwrap_or(false) {
                                    window.prevent_default();
                                    cx.stop_propagation();
                                }
                            },
                        );
                    },
                )
                .absolute()
                .size_0(),
            )
            .children(pages.into_iter().map(|(page, stage, input)| {
                div()
                    .absolute()
                    .inset_0()
                    .size_full()
                    .when(stage == Stage::Offstage, |this| this.invisible())
                    .when_some(input.barrier, |this, color| {
                        this.child(div().absolute().inset_0().bg(color).occlude())
                    })
                    .child(page)
                    .when(input.ignore, |this| {
                        this.child(div().absolute().inset_0().occlude())
                    })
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
                    move |navigator_bounds, window, _| {
                        bounds.set(navigator_bounds);
                        *hitbox.borrow_mut() =
                            Some(window.insert_hitbox(navigator_bounds, HitboxBehavior::Normal));
                    },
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
