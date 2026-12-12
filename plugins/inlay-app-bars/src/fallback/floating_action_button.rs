//! `floating_action_button`: Parallax's floating action button, round with an icon, or extended with `title`.

use parallax::gpui::{AnyElement, App, IntoElement, SharedString, Styled as _, Window, px};
use parallax::widgets as w;
use parallax_inlay::SendEventToApp;

use crate::generated::{FloatingActionButton, FloatingActionButtonEvent};

pub(crate) fn floating_action_button(
    props: &FloatingActionButton,
    accessibility_label: Option<&SharedString>,
    send_event: SendEventToApp<FloatingActionButtonEvent>,
    _: &mut Window,
    _: &mut App,
) -> Option<AnyElement> {
    // A round button has no text, so `accessibility_label` is its name; an extended one is named by its title.
    let name = match (accessibility_label, props.title.is_empty()) {
        (Some(label), _) => label.clone(),
        (None, true) => props.accessibility_label.clone(),
        (None, false) => props.title.clone(),
    };
    let mut button = w::Button::new("floating-action-button")
        .variant(w::ButtonVariant::Fab)
        .icon(props.icon.draw_svg_path(px(24.)))
        .accessibility_label(name)
        .disabled(!props.enabled)
        .on_click(move |_, window, cx| send_event(FloatingActionButtonEvent::Pressed, window, cx));
    if !props.title.is_empty() {
        button = button.label(props.title.clone());
    }
    if let Some(tint) = props.tint_color {
        button = button.part(w::ButtonPart::Surface, |s| s.bg(tint));
    }
    Some(button.into_any_element())
}
