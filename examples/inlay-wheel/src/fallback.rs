//! What shows where the OS has no wheel, or the build left the Swift and Kotlin out: a Parallax widget, same events.

use parallax::gpui::{AnyElement, App, IntoElement as _, SharedString, Window};
use parallax::widgets::generic::Select;
use parallax_inlay::Emit;

use crate::generated::{Wheel, WheelEvent};

pub fn wheel(
    props: &Wheel,
    label: Option<&SharedString>,
    emit: Emit<WheelEvent>,
    _: &mut Window,
    _: &mut App,
) -> Option<AnyElement> {
    let chosen = usize::try_from(props.selected).ok();
    let select =
        Select::new("wheel", chosen, props.items.clone()).on_change(move |index, window, cx| {
            if let Some(index) = index {
                emit(WheelEvent::Changed(*index as i32), window, cx);
            }
        });
    let select = match label {
        Some(label) => select.label(label.clone()),
        None => select,
    };
    Some(select.into_any_element())
}
