//! The Colour screen (docs/examples-widgets.md): parallax-widgets' colour picker with alpha and four named swatches,
//! and a live status with its hex, every node named by a stable id for a11y/expected.json.

use parallax::gpui::{
    AnyElement, Context, Entity, FocusHandle, Role, Window, accesskit::Live, prelude::*, rgb,
};
use parallax::widgets::{ColorPicker, ColorPickerEvent, ColorPickerState};

use crate::{Demo, node, screens::column};

/// The Colour screen's state: the picker (#3366CC to start) and its area's focus (the screen's first control).
pub struct Color {
    picker: Entity<ColorPickerState>,
    pub(crate) first: FocusHandle,
}

impl Color {
    pub fn new(cx: &mut Context<Demo>) -> Self {
        let picker = cx.new(|cx| ColorPickerState::new("color", cx).default_value(rgb(0x3366cc)));
        // The status follows each change as it happens.
        cx.subscribe(&picker, |_, _, _: &ColorPickerEvent, cx| cx.notify())
            .detach();
        Self {
            picker,
            first: cx.focus_handle(),
        }
    }
}

/// The swatches, each with the name screen readers read. Add one with a row.
const SWATCHES: [(u32, &str); 4] = [
    (0xef4444, "Red"),
    (0x22c55e, "Green"),
    (0x3366cc, "Blue"),
    (0xeab308, "Yellow"),
];

/// "Accent": an area, hue and alpha sliders, a hex field and the swatches; "Colour: #RRGGBB" follows it.
pub fn color(demo: &Demo, _: &mut Window, cx: &mut Context<Demo>) -> AnyElement {
    let s = &demo.screens.color;
    let picker = SWATCHES.iter().fold(
        ColorPicker::new(&s.picker)
            .accessibility_label("Accent")
            .track_focus(&s.first)
            .alpha(true),
        |picker, (color, name)| picker.swatch(rgb(*color), *name),
    );
    let status = format!("Colour: {}", s.picker.read(cx).hex());
    column("screen-color", "Color picker", cx)
        .child(picker)
        .child(
            node("color-status")
                .role(Role::Status)
                .aria_live(Live::Polite)
                .aria_label(status.clone())
                .child(status),
        )
        .into_any_element()
}
