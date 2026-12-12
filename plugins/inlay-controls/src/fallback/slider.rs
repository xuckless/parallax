//! `slider`: Parallax's slider, controlled by `value`. It fills its element's width.

use parallax::gpui::{
    AnyElement, App, IntoElement, SharedString, Styled as _, Window, prelude::FluentBuilder as _,
};
use parallax::widgets as w;
use parallax_inlay::SendEventToApp;

use super::bound;
use crate::generated::{Slider, SliderEvent};

/// The widget's events as the kind's; its `Start` (a thumb picked up) has no counterpart.
fn translate(event: &w::SliderEvent) -> Option<SliderEvent> {
    match *event {
        w::SliderEvent::Change(value) => Some(SliderEvent::ValueChanged(f64::from(value.start()))),
        w::SliderEvent::Release(value) => {
            Some(SliderEvent::ValueChangeFinished(f64::from(value.start())))
        }
        // `Start` (and any event added later) has no counterpart.
        _ => None,
    }
}

pub(crate) fn slider(
    props: &Slider,
    accessibility_label: Option<&SharedString>,
    send_event: SendEventToApp<SliderEvent>,
    window: &mut Window,
    cx: &mut App,
) -> Option<AnyElement> {
    let (min, max, step) = (
        props.min_value as f32,
        props.max_value as f32,
        props.step as f32,
    );
    // The widget's range is fixed when its state is made, so a new range is a new state.
    let key = SharedString::from(format!("slider-{min}-{max}-{step}"));
    // A step of 0 is continuous: the widget takes anything that is not a positive number so.
    let state = bound(
        key,
        &send_event,
        translate,
        |_, _| w::SliderState::new().min(min).max(max).step(step),
        window,
        cx,
    );
    let value = props.value as f32;
    if state.read(cx).value().start() != value {
        state.update(cx, |state, cx| state.set_value(value, cx));
    }
    let mut control = w::Slider::new(&state)
        .disabled(!props.enabled)
        .when_some(accessibility_label.cloned(), |c, label| {
            c.accessibility_label(label)
        })
        .w_full();
    if let Some(tint) = props.tint_color {
        // The thumb keeps the theme's look: the part is the filled track.
        control = control.part(w::SliderPart::Range, |s| s.bg(tint));
    }
    Some(control.into_any_element())
}
