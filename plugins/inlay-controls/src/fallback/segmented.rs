//! `segmented`: Parallax's segmented control, controlled by `selected`.

use parallax::gpui::{AnyElement, App, IntoElement, Window};
use parallax::widgets as w;
use parallax_inlay::Emit;

use crate::generated::{Segmented, SegmentedEvent};

pub(crate) fn segmented(
    props: &Segmented,
    emit: Emit<SegmentedEvent>,
    _: &mut Window,
    _: &mut App,
) -> AnyElement {
    // `tint` is the OS control's accent; the widget's selected segment uses the theme's own.
    w::SegmentedControl::new("segmented")
        .segments(props.items.iter().cloned().map(w::SegmentItem::new))
        .selected(usize::try_from(props.selected).ok())
        .disabled(!props.enabled)
        .on_change(move |index, window, cx| {
            emit(SegmentedEvent::Changed(index as i32), window, cx);
        })
        .into_any_element()
}
