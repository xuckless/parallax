//! `switch`: Parallax's switch, controlled by `on`.

use parallax::gpui::{
    AnyElement, App, IntoElement, SharedString, Styled as _, Window, prelude::FluentBuilder as _,
};
use parallax::widgets as w;
use parallax_inlay::Emit;

use crate::generated::{Switch, SwitchEvent};

pub(crate) fn switch(
    props: &Switch,
    label: Option<&SharedString>,
    emit: Emit<SwitchEvent>,
    _: &mut Window,
    _: &mut App,
) -> Option<AnyElement> {
    let mut control = w::Switch::new("switch")
        .checked(props.on)
        .disabled(!props.enabled)
        .when_some(label.cloned(), |c, label| c.accessibility_label(label))
        .on_change(move |on, _, window, cx| emit(SwitchEvent::Changed(on), window, cx));
    if let Some(tint) = props.tint {
        control = control.part_state(w::TogglePart::Indicator, w::State::Checked, |s| s.bg(tint));
    }
    Some(control.into_any_element())
}
