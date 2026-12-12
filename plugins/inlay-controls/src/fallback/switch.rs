//! `switch`: Parallax's switch, controlled by `is_on`.

use parallax::gpui::{
    AnyElement, App, IntoElement, SharedString, Styled as _, Window, prelude::FluentBuilder as _,
};
use parallax::widgets as w;
use parallax_inlay::SendEventToApp;

use crate::generated::{Switch, SwitchEvent};

pub(crate) fn switch(
    props: &Switch,
    accessibility_label: Option<&SharedString>,
    send_event: SendEventToApp<SwitchEvent>,
    _: &mut Window,
    _: &mut App,
) -> Option<AnyElement> {
    let mut control = w::Switch::new("switch")
        .checked(props.is_on)
        .disabled(!props.enabled)
        .when_some(accessibility_label.cloned(), |c, label| {
            c.accessibility_label(label)
        })
        .on_change(move |on, _, window, cx| send_event(SwitchEvent::Toggled(on), window, cx));
    if let Some(tint) = props.tint_color {
        control = control.part_state(w::TogglePart::Indicator, w::State::Checked, |s| s.bg(tint));
    }
    Some(control.into_any_element())
}
