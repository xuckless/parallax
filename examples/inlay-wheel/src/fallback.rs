//! What shows where the OS has no wheel, or the build left the Swift and Kotlin out: a Parallax widget, same events.

use parallax::gpui::{AnyElement, App, IntoElement as _, SharedString, Window};
use parallax::widgets::generic::Select;
use parallax_inlay::SendEventToApp;

use crate::generated::{Wheel, WheelEvent};

pub(crate) fn wheel(
    props: &Wheel,
    accessibility_label: Option<&SharedString>,
    send_event: SendEventToApp<WheelEvent>,
    _: &mut Window,
    _: &mut App,
) -> Option<AnyElement> {
    let chosen = usize::try_from(props.selected_index).ok();
    let select =
        Select::new("wheel", chosen, props.items.clone()).on_change(move |index, window, cx| {
            if let Some(index) = index {
                send_event(WheelEvent::SelectedIndexChanged(*index as i32), window, cx);
            }
        });
    let select = match accessibility_label {
        Some(label) => select.label(label.clone()),
        None => select,
    };
    Some(select.into_any_element())
}
