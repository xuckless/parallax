//! The demo's screens, one row of `SCREENS` each: a widget group with every widget's accessibility node named by a
//! stable id, the ids a11y/expected.json's rows use (docs/examples-widgets.md).

use parallax::gpui::{
    AnyElement, Context, Div, Entity, FocusHandle, Role, Stateful, Window, accesskit::Live, div,
    prelude::*,
};
use parallax::parallax_widgets::{
    ActiveTheme, Button, ButtonVariant, Calendar, CalendarState, DatePicker, DatePickerState,
    Popover, jiff::civil::date,
};

use crate::{
    Demo,
    stand_in::{TextField, node},
};

/// A screen draws from the demo's state; its listeners change that state.
type Draw = fn(&Demo, &mut Window, &mut Context<Demo>) -> AnyElement;

/// One tab: its node's id and label, how it draws, and which control takes focus when it opens (so a keyboard user
/// lands on the screen; `None`: nothing to focus yet).
pub struct Screen {
    pub tab: &'static str,
    pub label: &'static str,
    pub draw: Draw,
    pub first: fn(&Screens, &mut Context<Demo>) -> Option<FocusHandle>,
}

/// The tabs, in order. Add a screen: a row, its function, its state in `Screens`, and its rows in a11y/expected.json.
pub const SCREENS: [Screen; 6] = [
    Screen {
        tab: "tab-buttons",
        label: "Buttons",
        draw: buttons,
        first: |screens, _| Some(screens.save.clone()),
    },
    Screen {
        tab: "tab-text-field",
        label: "Text field",
        draw: text_field,
        first: |screens, cx| Some(screens.name.read(cx).focus.clone()),
    },
    // batch 2: select + combobox (select lane).
    Screen {
        tab: "tab-select",
        label: "Select",
        draw: |_, _, cx| coming("screen-select", "Select and Combobox", cx),
        first: |_, _| None,
    },
    // batch 2: tooltip, menu, dialog, sheet (overlays lane).
    Screen {
        tab: "tab-overlays",
        label: "Overlays",
        draw: |_, _, cx| coming("screen-overlays", "Tooltip, Menu, Dialog and Sheet", cx),
        first: |_, _| None,
    },
    // batch 2: calendar + date picker (dates lane).
    Screen {
        tab: "tab-dates",
        label: "Dates",
        draw: dates,
        first: |screens, _| Some(screens.picker.clone()),
    },
    // batch 2: slider, switch, checkbox, radio (toggles lane).
    Screen {
        tab: "tab-controls",
        label: "Controls",
        draw: |_, _, cx| coming("screen-controls", "Slider, Switch, Checkbox and Radio", cx),
        first: |_, _| None,
    },
];

/// Each screen's state.
pub struct Screens {
    /// Buttons: how often "Save" was pressed, and its focus (the screen's first control).
    saved: usize,
    save: FocusHandle,
    /// Text field.
    name: Entity<TextField>,
    /// Dates: the date picker's trigger (the screen's first control) and the calendar's grid.
    picker: FocusHandle,
    calendar: FocusHandle,
}

impl Screens {
    pub fn new(cx: &mut Context<Demo>) -> Self {
        Self {
            saved: 0,
            save: cx.focus_handle().tab_stop(true),
            name: cx.new(|cx| TextField::new("field-name", "Name", cx)),
            picker: cx.focus_handle().tab_stop(true),
            calendar: cx.focus_handle().tab_stop(true),
        }
    }
}

/// A screen's column: its id names the screen's node, so a check knows which screen shows.
fn column(id: &'static str, label: &'static str, cx: &Context<Demo>) -> Stateful<Div> {
    node(id)
        .role(Role::Group)
        .aria_label(label)
        .flex()
        .flex_col()
        .gap(cx.theme().size.overlay_padding)
}

/// A batch 2 spot: the screen's label until its lane fills it.
fn coming(id: &'static str, label: &'static str, cx: &mut Context<Demo>) -> AnyElement {
    column(id, label, cx)
        .child(format!("{label}: coming in batch 2"))
        .into_any_element()
}

/// Buttons and the popover: "Save" counts presses into a polite live status; "Details" opens a popover whose
/// "Close" (or Escape) shuts it and gives focus back to "Details".
fn buttons(demo: &Demo, _: &mut Window, cx: &mut Context<Demo>) -> AnyElement {
    let saved = match demo.screens.saved {
        1 => "Saved 1 time".to_string(),
        n => format!("Saved {n} times"),
    };
    let save = Button::new("button-save")
        .accessibility_id("button-save")
        .accessibility_label("Save")
        .variant(ButtonVariant::Primary)
        .track_focus(&demo.screens.save)
        .child("Save")
        .on_click(cx.listener(|demo, _, _, cx| {
            demo.screens.saved += 1;
            cx.notify();
        }));
    // The popover's dialog node has no accessibility id of its own (Popover takes none): its content's group,
    // `popover-body`, stands for it in the table.
    let details = Popover::new("popover")
        .label("Details")
        .trigger(
            Button::new("popover-trigger")
                .accessibility_id("popover-trigger")
                .accessibility_label("Details")
                .variant(ButtonVariant::Secondary)
                .child("Details"),
        )
        .content(|_, _, cx| {
            let state = cx.entity();
            node("popover-body")
                .role(Role::Group)
                .aria_label("Details panel")
                .flex()
                .flex_col()
                .gap(cx.theme().size.overlay_offset)
                .child("Saved files stay on this device.")
                .child(
                    Button::new("popover-close")
                        .accessibility_id("popover-close")
                        .accessibility_label("Close")
                        .child("Close")
                        .on_click(move |_, window, cx| {
                            state.update(cx, |state, cx| state.dismiss(window, cx))
                        }),
                )
        });
    column("screen-buttons", "Buttons and Popover", cx)
        .child(
            div()
                .flex()
                .items_center()
                .gap(cx.theme().size.overlay_padding)
                .child(save)
                .child(
                    node("button-status")
                        .role(Role::Status)
                        .aria_live(Live::Polite)
                        .aria_label(saved.clone())
                        .child(saved),
                ),
        )
        .child(div().flex().child(details))
        .into_any_element()
}

/// The text field, alone: what is typed shows in it and is its accessible value.
fn text_field(demo: &Demo, _: &mut Window, cx: &mut Context<Demo>) -> AnyElement {
    column("screen-text-field", "Text fields", cx)
        .child(demo.screens.name.clone())
        .into_any_element()
}

/// The date picker, then an inline calendar, both on 7 September 2026 so their ids hold still (today moves): a pick
/// shows in the picker's trigger and as the calendar's selected cell.
fn dates(demo: &Demo, window: &mut Window, cx: &mut Context<Demo>) -> AnyElement {
    let picker = window.use_keyed_state("dates-picker", cx, |window, cx| {
        let mut picker = DatePickerState::new(window, cx);
        picker.set_date(date(2026, 9, 7), window, cx);
        picker
    });
    let focus = demo.screens.calendar.clone();
    let calendar = window.use_keyed_state("dates-calendar", cx, move |window, cx| {
        let mut calendar = CalendarState::new(window, cx);
        calendar.focus_handle = focus;
        calendar.apply_date(date(2026, 9, 7).into());
        calendar
    });
    column("screen-dates", "Calendar and Date picker", cx)
        .child(
            div().flex().child(
                DatePicker::new("date-picker", &picker)
                    .accessibility_id("date-picker")
                    .label("Pick a date")
                    .track_focus(&demo.screens.picker),
            ),
        )
        .child(Calendar::new("calendar", &calendar).accessibility_id("calendar"))
        .into_any_element()
}
