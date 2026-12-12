//! `stepper`: a minus and a plus button, controlled by `value`, which the app clamps and snaps as it likes: the
//! buttons ask for `value ∓ step` held inside `min` and `max`, and are disabled at the ends.

use parallax::gpui::{
    AnyElement, App, IntoElement, ParentElement as _, SharedString, Styled as _, Window, div, px,
};
use parallax::icons::icon;
use parallax::widgets as w;
use parallax_inlay::Emit;

use crate::generated::{Stepper, StepperEvent};

pub(crate) fn stepper(
    props: &Stepper,
    label: Option<&SharedString>,
    emit: Emit<StepperEvent>,
    _: &mut Window,
    _: &mut App,
) -> Option<AnyElement> {
    // (button id, its icon, its label, the direction it steps)
    const BUTTONS: [(&str, &str, &str, f64); 2] = [
        ("stepper-minus", "minus", "Decrease", -1.),
        ("stepper-plus", "plus", "Increase", 1.),
    ];
    let buttons = div()
        .flex()
        .gap(px(2.))
        .children(BUTTONS.map(|(id, name, does, direction)| {
            // Not `clamp`, which panics on a range the app computed the wrong way round.
            let next = (props.value + direction * props.step)
                .min(props.max)
                .max(props.min);
            let emit = emit.clone();
            w::Button::new(id)
                .icon(icon(name))
                .accessibility_label(match label {
                    Some(label) => SharedString::from(format!("{does}, {label}")),
                    None => does.into(),
                })
                .disabled(!props.enabled || next == props.value)
                .on_click(move |_, window, cx| emit(StepperEvent::Changed(next), window, cx))
        }));
    Some(buttons.into_any_element())
}
