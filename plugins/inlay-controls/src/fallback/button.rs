//! `button`: Parallax's button.

use parallax::gpui::{
    AnyElement, App, IntoElement, SharedString, Styled as _, Window, prelude::FluentBuilder as _,
    px,
};
use parallax::widgets as w;
use parallax_inlay::SendEventToApp;

use crate::generated::{Button, ButtonEvent, ButtonRole, ButtonStyle};

/// The style and role as a variant. The destructive role wins. `glass` is the tonal button here, as the spec says
/// for the targets without OS glass. To add a style: a row.
fn variant(style: ButtonStyle, role: ButtonRole) -> w::ButtonVariant {
    match (role, style) {
        (ButtonRole::Destructive, _) => w::ButtonVariant::Danger,
        (ButtonRole::Normal, ButtonStyle::Filled) => w::ButtonVariant::Primary,
        (ButtonRole::Normal, ButtonStyle::Tonal | ButtonStyle::Glass) => {
            w::ButtonVariant::Secondary
        }
        (ButtonRole::Normal, ButtonStyle::Bordered) => w::ButtonVariant::Outline,
        (ButtonRole::Normal, ButtonStyle::Plain) => w::ButtonVariant::Ghost,
    }
}

pub(crate) fn button(
    props: &Button,
    accessibility_label: Option<&SharedString>,
    send_event: SendEventToApp<ButtonEvent>,
    _: &mut Window,
    _: &mut App,
) -> Option<AnyElement> {
    let mut button = w::Button::new("button")
        .variant(variant(props.style, props.role))
        .label(props.title.clone())
        .disabled(!props.enabled)
        .loading(props.show_spinner)
        .when_some(accessibility_label.cloned(), |c, label| {
            c.accessibility_label(label)
        })
        .on_click(move |_, window, cx| send_event(ButtonEvent::Pressed, window, cx));
    if let Some(icon) = &props.icon {
        button = button.icon(icon.draw_svg_path(px(18.)));
    }
    if let Some(tint) = props.tint_color {
        button = button.part(w::ButtonPart::Surface, |s| s.bg(tint));
    }
    Some(button.into_any_element())
}
