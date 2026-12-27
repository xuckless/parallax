//! GPUI glue: ticking motions on window frames, only while they move, and reading a motion from an element.
//!
//! Pull model, as upstream's `AnimationElement` (elements/animation.rs): a motion is ticked when the view that shows
//! it renders, at `BackgroundExecutor::now` (GPUI's fake clock under `TestAppContext`, moved by `advance_clock`), and
//! asks for the next frame with `Window::request_animation_frame` only while it moves. A view whose motions rest
//! requests no frames.

use gpui::{
    AnyElement, App, Context, Element, ElementId, Entity, EventEmitter, GlobalElementId,
    InspectorElementId, IntoElement, LayoutId, ParentElement, Window,
};

use super::{
    components::MotionValue,
    controller::{AnimationController, ControllerEvent},
    value::Motion,
};

impl<T: MotionValue> Motion<T> {
    /// Ticks to this frame and returns the value; asks for another frame while the value moves. Call it while
    /// rendering the view that shows the value.
    pub fn sample(&mut self, window: &mut Window, cx: &App) -> T {
        if self.tick(
            cx.background_executor().now(),
            crate::AppReduceMotion::resolve(cx),
        ) {
            window.request_animation_frame();
        }
        self.value()
    }
}

impl EventEmitter<ControllerEvent> for AnimationController {}

impl AnimationController {
    /// Ticks to this frame, emits the queued [`ControllerEvent`]s (Flutter's listeners: `cx.subscribe` to the
    /// controller's entity) and returns the value; asks for another frame while the controller runs. Call it while
    /// rendering a view that shows the value.
    pub fn sample(&mut self, window: &mut Window, cx: &mut Context<Self>) -> f64 {
        if self.tick(
            cx.background_executor().now(),
            crate::AppReduceMotion::resolve(cx),
        ) {
            window.request_animation_frame();
        }
        for event in self.take_events() {
            cx.emit(event);
        }
        self.value()
    }
}

/// Reads a shared [`Motion`] into an element's style: `div().with_motion(&opacity, |el, v| el.opacity(v))`.
pub trait MotionExt: IntoElement + Sized + 'static {
    /// Renders this element with `apply` given the motion's value, sampled at layout time.
    fn with_motion<T: MotionValue>(
        self,
        motion: &Entity<Motion<T>>,
        apply: impl FnOnce(Self, T) -> Self + 'static,
    ) -> MotionElement<Self, T> {
        MotionElement {
            element: Some(self),
            motion: motion.clone(),
            apply: Some(Box::new(apply)),
        }
    }
}

impl<E: IntoElement + 'static> MotionExt for E {}

/// An element whose style reads a [`Motion`] (see [`MotionExt`]).
pub struct MotionElement<E, T: MotionValue> {
    element: Option<E>,
    motion: Entity<Motion<T>>,
    apply: Option<Box<dyn FnOnce(E, T) -> E>>,
}

impl<E: ParentElement, T: MotionValue> ParentElement for MotionElement<E, T> {
    fn extend(&mut self, elements: impl IntoIterator<Item = AnyElement>) {
        if let Some(element) = &mut self.element {
            element.extend(elements);
        }
    }
}

impl<E: IntoElement + 'static, T: MotionValue> Element for MotionElement<E, T> {
    type RequestLayoutState = AnyElement;
    type PrepaintState = ();

    fn id(&self) -> Option<ElementId> {
        None
    }

    fn source_location(&self) -> Option<&'static core::panic::Location<'static>> {
        None
    }

    #[allow(
        clippy::expect_used,
        reason = "GPUI calls request_layout once per element"
    )]
    fn request_layout(
        &mut self,
        _global_id: Option<&GlobalElementId>,
        _inspector_id: Option<&InspectorElementId>,
        window: &mut Window,
        cx: &mut App,
    ) -> (LayoutId, Self::RequestLayoutState) {
        let value = self
            .motion
            .update(cx, |motion, cx| motion.sample(window, cx));
        let element = self
            .element
            .take()
            .expect("request_layout runs once per element");
        let apply = self
            .apply
            .take()
            .expect("request_layout runs once per element");
        let mut element = apply(element, value).into_any_element();
        (element.request_layout(window, cx), element)
    }

    fn prepaint(
        &mut self,
        _id: Option<&GlobalElementId>,
        _inspector_id: Option<&InspectorElementId>,
        _bounds: gpui::Bounds<gpui::Pixels>,
        element: &mut Self::RequestLayoutState,
        window: &mut Window,
        cx: &mut App,
    ) -> Self::PrepaintState {
        element.prepaint(window, cx);
    }

    fn paint(
        &mut self,
        _id: Option<&GlobalElementId>,
        _inspector_id: Option<&InspectorElementId>,
        _bounds: gpui::Bounds<gpui::Pixels>,
        element: &mut Self::RequestLayoutState,
        _: &mut Self::PrepaintState,
        window: &mut Window,
        cx: &mut App,
    ) {
        element.paint(window, cx);
    }
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use gpui::{Context, Entity, Render, TestAppContext, WindowHandle, div, prelude::*, px, size};

    use super::*;
    use crate::motion::{AnimationStatus, Spring, Timing};

    /// A view showing one motion owned by the view, one shared through an entity, and a controller.
    struct Shown {
        owned: Motion<f32>,
        shared: Entity<Motion<f32>>,
        controller: Entity<AnimationController>,
    }

    impl Render for Shown {
        fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
            let owned = self.owned.sample(window, cx);
            let progress = self
                .controller
                .update(cx, |controller, cx| controller.sample(window, cx));
            div()
                .opacity(owned)
                .left(px(progress as f32))
                .with_motion(&self.shared, |el, value| el.top(px(value)))
        }
    }

    fn open(cx: &mut TestAppContext) -> WindowHandle<Shown> {
        let window = cx.open_window(size(px(100.), px(100.)), |_, cx| Shown {
            owned: Motion::new(0.0),
            shared: cx.new(|_| Motion::new(0.0)),
            controller: cx
                .new(|_| AnimationController::new().with_duration(Duration::from_millis(100))),
        });
        cx.run_until_parked_with_frame();
        window
    }

    /// Delivers the next frame after `step`, returning how many frame callbacks were waiting.
    fn frame(window: &WindowHandle<Shown>, cx: &mut TestAppContext, step: Duration) -> usize {
        cx.advance_clock(step);
        let callbacks = window
            .update(cx, |_, window, cx| window.run_next_frame_callbacks(cx))
            .unwrap_or(0);
        cx.run_until_parked_with_frame();
        callbacks
    }

    /// Gate 7's no-idle-frames rule: frames are asked for while something moves, and none once all of it rests.
    #[gpui::test]
    fn no_frames_are_requested_after_everything_settles(cx: &mut TestAppContext) {
        let window = open(cx);
        assert_eq!(
            frame(&window, cx, Duration::from_millis(16)),
            0,
            "nothing moves yet"
        );

        let statuses = std::rc::Rc::new(std::cell::RefCell::new(Vec::new()));
        window
            .update(cx, |view, _, cx| {
                let log = statuses.clone();
                cx.subscribe(&view.controller, move |_, _, event: &ControllerEvent, _| {
                    if let ControllerEvent::Status(status) = event {
                        log.borrow_mut().push(*status);
                    }
                })
                .detach();
                view.owned.to(1.0, Spring::default());
                view.shared.update(cx, |motion, _| {
                    motion.to(50.0, Timing::new(Duration::from_millis(200), |t| t))
                });
                view.controller
                    .update(cx, |controller, _| controller.forward(None))
                    .ok();
                cx.notify();
            })
            .ok();
        cx.run_until_parked_with_frame();

        let mut moving_frames = 0;
        while frame(&window, cx, Duration::from_millis(16)) > 0 {
            moving_frames += 1;
            assert!(moving_frames < 500, "never settled");
        }
        assert!(moving_frames > 10, "animated over {moving_frames} frames");
        window
            .update(cx, |view, _, cx| {
                assert_eq!(view.owned.value(), 1.0);
                assert_eq!(view.shared.read(cx).value(), 50.0);
                assert_eq!(
                    view.controller.read(cx).status(),
                    AnimationStatus::Completed
                );
            })
            .ok();
        assert_eq!(
            *statuses.borrow(),
            [AnimationStatus::Forward, AnimationStatus::Completed]
        );
        for _ in 0..3 {
            assert_eq!(
                frame(&window, cx, Duration::from_secs(1)),
                0,
                "idle frame requested"
            );
        }
    }

    #[gpui::test]
    fn reduced_motion_requests_no_frames(cx: &mut TestAppContext) {
        let window = open(cx);
        cx.update(|cx| cx.set_reduce_motion(true));
        window
            .update(cx, |view, _, cx| {
                view.owned.to(1.0, Spring::default());
                cx.notify();
            })
            .ok();
        cx.run_until_parked_with_frame();
        assert_eq!(frame(&window, cx, Duration::from_millis(16)), 0);
        window
            .update(cx, |view, _, _| assert_eq!(view.owned.value(), 1.0))
            .ok();
    }
}
