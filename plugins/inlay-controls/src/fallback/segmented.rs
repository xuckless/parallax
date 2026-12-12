//! `segmented`: Parallax's segmented control, controlled by `selected`.

use parallax::gpui::{
    AnyElement, App, IntoElement, SharedString, Window, prelude::FluentBuilder as _, px,
};
use parallax::widgets as w;
use parallax_inlay::Emit;

use crate::generated::{Segmented, SegmentedEvent};

pub(crate) fn segmented(
    props: &Segmented,
    label: Option<&SharedString>,
    emit: Emit<SegmentedEvent>,
    _: &mut Window,
    _: &mut App,
) -> Option<AnyElement> {
    // `tint` is the OS control's accent; the widget's selected segment uses the theme's own.
    let control = w::SegmentedControl::new("segmented")
        .segments(props.items.iter().map(|segment| {
            let item = w::SegmentItem::new(segment.title.clone());
            match &segment.icon {
                Some(icon) => item.icon(icon.draw(px(16.))),
                None => item,
            }
        }))
        .selected(usize::try_from(props.selected).ok())
        .disabled(!props.enabled)
        .when_some(label.cloned(), |c, label| c.accessibility_label(label))
        .on_change(move |index, window, cx| {
            emit(SegmentedEvent::Changed(index as i32), window, cx);
        });
    Some(control.into_any_element())
}
