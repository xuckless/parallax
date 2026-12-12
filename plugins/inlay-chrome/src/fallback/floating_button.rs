//! `floating_button`: Parallax's floating action button, round with an icon, or extended with `title`.

use parallax::gpui::{AnyElement, App, IntoElement, SharedString, Styled as _, Window, px};
use parallax::widgets as w;
use parallax_inlay::{Emit, path_icon};

use crate::generated::{FloatingButton, FloatingButtonEvent};

pub(crate) fn floating_button(
    props: &FloatingButton,
    label: Option<&SharedString>,
    emit: Emit<FloatingButtonEvent>,
    _: &mut Window,
    _: &mut App,
) -> Option<AnyElement> {
    // A round button has no text, so `label` is its name; an extended one is named by its title.
    let name = match (label, props.title.is_empty()) {
        (Some(label), _) => label.clone(),
        (None, true) => props.label.clone(),
        (None, false) => props.title.clone(),
    };
    let mut button = w::Button::new("floating-button")
        .variant(w::ButtonVariant::Fab)
        .icon(path_icon(&props.icon.path, px(24.)))
        .accessibility_label(name)
        .disabled(!props.enabled)
        .on_click(move |_, window, cx| emit(FloatingButtonEvent::Pressed, window, cx));
    if !props.title.is_empty() {
        button = button.label(props.title.clone());
    }
    if let Some(tint) = props.tint {
        button = button.part(w::ButtonPart::Surface, |s| s.bg(tint));
    }
    Some(button.into_any_element())
}
