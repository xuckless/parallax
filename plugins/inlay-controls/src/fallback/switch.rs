//! `switch`: Parallax's switch, controlled by `on`.

use parallax::gpui::{AnyElement, App, IntoElement, Styled as _, Window};
use parallax::widgets as w;
use parallax_inlay::Emit;

use crate::generated::{Switch, SwitchEvent};

pub(crate) fn switch(
    props: &Switch,
    emit: Emit<SwitchEvent>,
    _: &mut Window,
    _: &mut App,
) -> AnyElement {
    let mut control = w::Switch::new("switch")
        .checked(props.on)
        .disabled(!props.enabled)
        .on_change(move |on, _, window, cx| emit(SwitchEvent::Changed(on), window, cx));
    if let Some(tint) = props.tint {
        control = control.part_state(w::TogglePart::Indicator, w::State::Checked, |s| s.bg(tint));
    }
    control.into_any_element()
}
