//! `segmented_control`: Parallax's segmented control, controlled by `selected_index`.

use parallax::gpui::{
    AnyElement, App, IntoElement, SharedString, Window, prelude::FluentBuilder as _, px,
};
use parallax::widgets as w;
use parallax_inlay::SendEventToApp;

use crate::generated::{SegmentedControl, SegmentedControlEvent};

pub(crate) fn segmented_control(
    props: &SegmentedControl,
    accessibility_label: Option<&SharedString>,
    send_event: SendEventToApp<SegmentedControlEvent>,
    _: &mut Window,
    _: &mut App,
) -> Option<AnyElement> {
    // `tint_color` is the OS control's accent; the widget's selected segment uses the theme's own.
    let control = w::SegmentedControl::new("segmented")
        .segments(props.segments.iter().map(|segment| {
            let item = w::SegmentItem::new(segment.title.clone());
            match &segment.icon {
                Some(icon) => item.icon(icon.draw_svg_path(px(16.))),
                None => item,
            }
        }))
        .selected(usize::try_from(props.selected_index).ok())
        .disabled(!props.enabled)
        .when_some(accessibility_label.cloned(), |c, label| {
            c.accessibility_label(label)
        })
        .on_change(move |index, window, cx| {
            send_event(
                SegmentedControlEvent::SelectedIndexChanged(index as i32),
                window,
                cx,
            );
        });
    Some(control.into_any_element())
}
