//! `color_picker_button`: a swatch that opens Parallax's colour picker in a popover, controlled by `color`.

use parallax::gpui::{
    AnyElement, App, Hsla, IntoElement, ParentElement as _, Rgba, SharedString, Styled as _,
    Window, div, px,
};
use parallax::widgets as w;
use parallax_inlay::SendEventToApp;

use super::bound;
use crate::generated::{ColorPickerButton, ColorPickerButtonEvent};

/// The picker's `Change` is `color_changed`; the rest (`Release`, a drag let go) has no counterpart.
fn translate(event: &w::ColorPickerEvent) -> Option<ColorPickerButtonEvent> {
    match *event {
        w::ColorPickerEvent::Change(color) => Some(ColorPickerButtonEvent::ColorChanged(color)),
        _ => None,
    }
}

/// A colour as the 8 bits per channel the wire carries: the picker's own colour space differs a little, and
/// comparing floats would set the value again every frame.
fn bits(color: Hsla) -> u32 {
    u32::from(Rgba::from(color))
}

pub(crate) fn color_picker_button(
    props: &ColorPickerButton,
    accessibility_label: Option<&SharedString>,
    send_event: SendEventToApp<ColorPickerButtonEvent>,
    window: &mut Window,
    cx: &mut App,
) -> Option<AnyElement> {
    let picker = bound(
        "picker",
        &send_event,
        translate,
        |_, cx| w::ColorPickerState::new(format!("color-picker-button-{}", cx.entity_id()), cx),
        window,
        cx,
    );
    if bits(picker.read(cx).value()) != bits(props.color) {
        picker.update(cx, |picker, cx| picker.set_value(props.color, cx));
    }
    let swatch = div()
        .size(px(22.))
        .rounded_full()
        .border_1()
        .border_color(Hsla::black().opacity(0.2))
        .bg(props.color);
    let opacity = props.allow_opacity;
    let label = accessibility_label.cloned().unwrap_or("Colour".into());
    let button = w::Popover::new("color-picker")
        .accessibility_label(label.clone())
        .trigger(
            w::Button::new("color-picker-trigger")
                .variant(w::ButtonVariant::Ghost)
                .accessibility_label(label)
                .disabled(!props.enabled)
                .child(swatch),
        )
        .content(move |_, _, _| w::ColorPicker::new(&picker).alpha(opacity));
    Some(button.into_any_element())
}
