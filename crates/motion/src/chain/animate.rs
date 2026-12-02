// Ported from gskinner/flutter_animate lib/src/animate.dart (`Animate`, `_AnimateState`, `AnimateWidgetExtensions`)
// and lib/src/animate_list.dart (`AnimateList`, `AnimateListExtensions`) @ v4.5.2
// (62c12040b1e3f80403b4fbfa48649155df006eb5). Copyright (c) 2022, Grant Skinner. BSD-3-Clause, see
// third_party/flutter_animate/LICENSE.
//
// `_AnimateState` as an element's state, keyed by the element's id (a new id restarts the chain, as a new `Key` does
// in Flutter): parallax-motion's `AnimationController` over the chain's length, ticked on window frames only while
// it runs (no idle frames once the chain ends). `didUpdateWidget`'s rules run when the element is rendered again:
// a new chain length or `target`/`value` plays again. Changed: callbacks also get the window and app;
// `onPlay: (c) => c.repeat(reverse: true)` is also `Play::Repeat`; `Animate.delay` waits on a timer that re-renders
// the view (no frames while waiting); reduce motion (`ReduceMotion`, default the OS setting) jumps the chain to where
// it is heading, as Reanimated does, where Flutter's controller only runs it faster. Dropped: `onInit`, an external
// `controller` (`target`, `value` and the callbacks' controller cover its uses), `adapter`s, `AnimateList.ignoreTypes`
// (no runtime widget types in Rust: leave such children out of the list).

use std::{rc::Rc, sync::Arc, time::Duration};

use gpui::{
    AnyElement, App, Bounds, Element, ElementId, GlobalElementId, InspectorElementId, IntoElement,
    LayoutId, Pixels, Task, Window,
};
use web_time::Instant;

use super::{Chain, EffectRow, Effects, RowKind, resolve};
use crate::curves::Curves;
use crate::motion::{AnimationController, AnimationStatus, ControllerEvent, ReduceMotion, Repeat};

/// A chain callback (flutter_animate's `AnimateCallback`): the chain's controller, to stop, reverse or loop it.
pub type Callback = Rc<dyn Fn(&mut AnimationController, &mut Window, &mut App)>;

/// What playing the chain does after `forward` (flutter_animate's common `onPlay` uses as data).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Play {
    /// Once, then rest at the end.
    #[default]
    Once,
    /// Forever (`controller.repeat(reverse: …)`), running back down after each run up when `reverse`.
    Repeat {
        /// Run back down after each run up.
        reverse: bool,
    },
}

/// How a chain plays (flutter_animate's `Animate` arguments besides its effects).
#[derive(Clone)]
pub struct Controls {
    /// Called when the chain starts playing, after `delay` (`onPlay`).
    pub on_play: Option<Callback>,
    /// Called when the chain completes (`onComplete`).
    pub on_complete: Option<Callback>,
    /// Whether the chain starts by itself (`autoPlay`, default true).
    pub auto_play: bool,
    /// A wait before the chain starts, outside its length (`delay`).
    pub delay: Duration,
    /// Animate to this position (0 start, 1 end) instead of playing; change it to animate again (`target`).
    pub target: Option<f64>,
    /// Jump to this position (`value`).
    pub value: Option<f64>,
    /// Once or repeating.
    pub play: Play,
    /// How the chain answers the OS reduce-motion setting.
    pub reduce_motion: ReduceMotion,
}

impl Default for Controls {
    fn default() -> Self {
        Controls {
            on_play: None,
            on_complete: None,
            auto_play: true,
            delay: Duration::ZERO,
            target: None,
            value: None,
            play: Play::Once,
            reduce_motion: ReduceMotion::System,
        }
    }
}

/// The play controls on [`Animate`] and [`AnimateList`].
pub trait Controlled: Sized {
    /// The controls.
    fn controls_mut(&mut self) -> &mut Controls;

    /// Called when the chain starts playing.
    fn on_play(
        mut self,
        f: impl Fn(&mut AnimationController, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.controls_mut().on_play = Some(Rc::new(f));
        self
    }

    /// Called when the chain completes.
    fn on_complete(
        mut self,
        f: impl Fn(&mut AnimationController, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.controls_mut().on_complete = Some(Rc::new(f));
        self
    }

    /// Whether the chain starts by itself.
    fn auto_play(mut self, auto_play: bool) -> Self {
        self.controls_mut().auto_play = auto_play;
        self
    }

    /// Waits `delay` before playing (flutter_animate's `Animate.delay`; [`Chain::delay`] is a row's).
    fn animate_delay(mut self, delay: Duration) -> Self {
        self.controls_mut().delay = delay;
        self
    }

    /// Animates to `target` (0 start, 1 end) and again whenever it changes.
    fn target(mut self, target: f64) -> Self {
        self.controls_mut().target = Some(target);
        self
    }

    /// Jumps to `value` (0 start, 1 end) and again whenever it changes.
    fn value(mut self, value: f64) -> Self {
        self.controls_mut().value = Some(value);
        self
    }

    /// Repeats forever, back and forth when `reverse`.
    fn repeat(mut self, reverse: bool) -> Self {
        self.controls_mut().play = Play::Repeat { reverse };
        self
    }

    /// How the chain answers the OS reduce-motion setting (default: follow it).
    fn reduce_motion(mut self, reduce_motion: ReduceMotion) -> Self {
        self.controls_mut().reduce_motion = reduce_motion;
        self
    }
}

/// Wraps any element in a chain: `div().animate("id").fade_in().then().scale(0.5, None)`.
pub trait AnimateExt: IntoElement + Sized + 'static {
    /// An [`Animate`] around this element; a new `id` restarts its chain.
    fn animate(self, id: impl Into<ElementId>) -> Animate<Self> {
        Animate {
            id: id.into(),
            child: Some(self),
            effects: Effects::new(),
            controls: Controls::default(),
        }
    }
}

impl<E: IntoElement + 'static> AnimateExt for E {}

/// An element playing a chain of effects on its child (flutter_animate's `Animate`). Build the chain with [`Chain`],
/// control it with [`Controlled`].
pub struct Animate<E> {
    id: ElementId,
    child: Option<E>,
    effects: Effects,
    controls: Controls,
}

impl<E> Chain for Animate<E> {
    fn rows_mut(&mut self) -> &mut Vec<EffectRow> {
        &mut self.effects.rows
    }
}

impl<E> Controlled for Animate<E> {
    fn controls_mut(&mut self) -> &mut Controls {
        &mut self.controls
    }
}

/// What a chain's state was last rendered with (the widget fields `didUpdateWidget` compares).
#[derive(Clone, Copy, PartialEq)]
struct Seen {
    duration: Duration,
    target: Option<f64>,
    value: Option<f64>,
}

/// Where a chain is in its life.
enum Phase {
    /// Waiting out `Animate.delay`; `_wake` re-renders the view when it ends (dropping it cancels the timer).
    Delayed { until: Instant, _wake: Task<()> },
    /// Played, or waiting for the app (`auto_play` off): the controller runs the chain.
    Started,
}

/// `_AnimateState`.
struct State {
    controller: AnimationController,
    phase: Phase,
    seen: Seen,
}

impl State {
    /// `initState` → `_restart`: a controller over the chain, its value, then play now or after the delay.
    fn new(seen: Seen, controls: &Controls, window: &mut Window, cx: &mut App) -> Self {
        let mut controller = AnimationController::new()
            .with_duration(seen.duration)
            .with_reduce_motion(ReduceMotion::Never);
        if let Some(value) = controls.value {
            controller.set_value(value);
        }
        let mut state = State {
            controller,
            phase: Phase::Started,
            seen,
        };
        if controls.delay.is_zero() {
            state.play(controls, window, cx);
        } else {
            let until = cx.background_executor().now() + controls.delay;
            state.phase = Phase::Delayed {
                until,
                _wake: wake(until, window, cx),
            };
        }
        state
    }

    /// `didUpdateWidget`: a new length restarts the controller's run; a new target or value plays again.
    fn update(&mut self, seen: Seen, controls: &Controls, window: &mut Window, cx: &mut App) {
        let previous = std::mem::replace(&mut self.seen, seen);
        if previous.duration != seen.duration {
            self.controller.duration = Some(seen.duration);
            self.play(controls, window, cx);
        } else if previous.target != seen.target || previous.value != seen.value {
            self.play(controls, window, cx);
        }
    }

    /// `_play`.
    fn play(&mut self, controls: &Controls, window: &mut Window, cx: &mut App) {
        self.phase = Phase::Started;
        if let Some(value) = controls.value {
            self.controller.set_value(value);
        }
        // The controller always has a duration (set in `new` and `update`), so these cannot fail.
        if let Some(target) = controls.target {
            self.controller
                .animate_to(target, None, Rc::new(Curves::LINEAR))
                .ok();
        } else if controls.auto_play {
            self.controller
                .forward(Some(controls.value.unwrap_or(0.0)))
                .ok();
            if let Play::Repeat { reverse } = controls.play {
                let repeat = Repeat {
                    reverse,
                    ..Repeat::default()
                };
                self.controller.repeat(repeat).ok();
            }
            if let Some(on_play) = &controls.on_play {
                on_play(&mut self.controller, window, cx);
            }
        }
    }

    /// One frame: start after the delay, jump when motion is reduced, tick, call `onComplete`, and ask for the next
    /// frame only while the chain runs.
    fn frame(&mut self, controls: &Controls, window: &mut Window, cx: &mut App) {
        let now = cx.background_executor().now();
        if let Phase::Delayed { until, .. } = self.phase
            && now >= until
        {
            self.play(controls, window, cx);
        }
        if controls.reduce_motion.resolve(cx.reduce_motion()) && self.controller.is_animating() {
            let heading = match self.controller.status() {
                AnimationStatus::Reverse => self.controller.lower_bound(),
                AnimationStatus::Forward
                | AnimationStatus::Completed
                | AnimationStatus::Dismissed => self.controller.upper_bound(),
            };
            self.controller
                .set_value(controls.target.unwrap_or(heading));
        }
        self.controller.tick(now, cx.reduce_motion());
        for event in self.controller.take_events() {
            match event {
                ControllerEvent::Status(AnimationStatus::Completed) => {
                    if let Some(on_complete) = &controls.on_complete {
                        on_complete(&mut self.controller, window, cx);
                    }
                }
                ControllerEvent::Status(_) | ControllerEvent::Value(_) => {}
            }
        }
        if self.controller.is_animating() {
            window.request_animation_frame();
        }
    }
}

/// Re-renders the current view at `at` (upstream `AnimationState::render_at`'s timer).
fn wake(at: Instant, window: &Window, cx: &App) -> Task<()> {
    let view = window.current_view();
    window.spawn(cx, async move |cx| {
        // A timer can fire early, and a render before `at` would still wait.
        loop {
            let delay = at.saturating_duration_since(cx.background_executor().now());
            if delay.is_zero() {
                break;
            }
            cx.background_executor().timer(delay).await;
        }
        cx.update(move |_, cx| cx.notify(view)).ok();
    })
}

impl<E: IntoElement + 'static> Element for Animate<E> {
    type RequestLayoutState = AnyElement;
    type PrepaintState = ();

    fn id(&self) -> Option<ElementId> {
        Some(self.id.clone())
    }

    fn source_location(&self) -> Option<&'static core::panic::Location<'static>> {
        None
    }

    #[allow(
        clippy::expect_used,
        reason = "GPUI calls request_layout once per element, with a global id when id() is Some"
    )]
    fn request_layout(
        &mut self,
        global_id: Option<&GlobalElementId>,
        _inspector_id: Option<&InspectorElementId>,
        window: &mut Window,
        cx: &mut App,
    ) -> (LayoutId, AnyElement) {
        let resolved = resolve(&self.effects.rows);
        let controls = &self.controls;
        let seen = Seen {
            duration: resolved.duration,
            target: controls.target,
            value: controls.value,
        };
        let value = window.with_element_state(
            global_id.expect("Animate has an id"),
            |state: Option<State>, window| {
                let mut state = match state {
                    None => State::new(seen, controls, window, cx),
                    Some(mut state) => {
                        state.update(seen, controls, window, cx);
                        state
                    }
                };
                state.frame(controls, window, cx);
                (state.controller.value(), state)
            },
        );
        let mut element = self
            .child
            .take()
            .expect("request_layout runs once per element")
            .into_any_element();
        for entry in &resolved.entries {
            if let RowKind::Draw(effect) = &entry.kind {
                let progress = entry.progress(value, resolved.duration);
                element = effect.build(element, progress, entry, window);
            }
        }
        (element.request_layout(window, cx), element)
    }

    fn prepaint(
        &mut self,
        _id: Option<&GlobalElementId>,
        _inspector_id: Option<&InspectorElementId>,
        _bounds: Bounds<Pixels>,
        element: &mut AnyElement,
        window: &mut Window,
        cx: &mut App,
    ) {
        element.prepaint(window, cx);
    }

    fn paint(
        &mut self,
        _id: Option<&GlobalElementId>,
        _inspector_id: Option<&InspectorElementId>,
        _bounds: Bounds<Pixels>,
        element: &mut AnyElement,
        _: &mut (),
        window: &mut Window,
        cx: &mut App,
    ) {
        element.paint(window, cx);
    }
}

/// The same chain on each of a list's children, each starting `interval` after the one before (flutter_animate's
/// `AnimateList`): `AnimateList::new("rows", rows).interval(ms(80)).fade_in().slide_x(None, None)`, then
/// `div().children(list)`.
pub struct AnimateList {
    id: ElementId,
    children: Vec<AnyElement>,
    effects: Effects,
    controls: Controls,
    interval: Duration,
}

impl AnimateList {
    /// A list over `children`; each child's chain state is keyed by `id` and its index.
    pub fn new(
        id: impl Into<ElementId>,
        children: impl IntoIterator<Item = impl IntoElement>,
    ) -> Self {
        AnimateList {
            id: id.into(),
            children: children
                .into_iter()
                .map(IntoElement::into_any_element)
                .collect(),
            effects: Effects::new(),
            controls: Controls::default(),
            interval: Duration::ZERO,
        }
    }

    /// The wait between one child's start and the next's (`interval`, default zero).
    pub fn interval(mut self, interval: Duration) -> Self {
        self.interval = interval;
        self
    }
}

impl Chain for AnimateList {
    fn rows_mut(&mut self) -> &mut Vec<EffectRow> {
        &mut self.effects.rows
    }
}

impl Controlled for AnimateList {
    fn controls_mut(&mut self) -> &mut Controls {
        &mut self.controls
    }
}

impl IntoIterator for AnimateList {
    type Item = Animate<AnyElement>;
    type IntoIter = std::vec::IntoIter<Animate<AnyElement>>;

    /// Child `i` waits `delay + interval * i` (flutter_animate's rule).
    fn into_iter(self) -> Self::IntoIter {
        let id = Arc::new(self.id);
        self.children
            .into_iter()
            .enumerate()
            .map(|(index, child)| Animate {
                id: ElementId::NamedChild(id.clone(), index.to_string().into()),
                child: Some(child),
                effects: self.effects.clone(),
                controls: Controls {
                    delay: self.controls.delay + self.interval * index as u32,
                    ..self.controls.clone()
                },
            })
            .collect::<Vec<_>>()
            .into_iter()
    }
}

/// `[a, b].animate(interval: …)` (flutter_animate's `AnimateListExtensions`): `rows.animate_list("rows", ms(80))`.
pub trait AnimateListExt: IntoIterator<Item: IntoElement> + Sized {
    /// An [`AnimateList`] over these children, each starting `interval` after the one before.
    fn animate_list(self, id: impl Into<ElementId>, interval: Duration) -> AnimateList {
        AnimateList::new(id, self).interval(interval)
    }
}

impl<I: IntoIterator<Item: IntoElement>> AnimateListExt for I {}
