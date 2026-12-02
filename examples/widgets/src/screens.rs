//! The demo's screens, one row of `SCREENS` each: a widget group with every widget's accessibility node named by a
//! stable id, the ids a11y/expected.json's rows use (docs/examples-widgets.md).

use parallax::gpui::{
    AnyElement, Context, Entity, FocusHandle, Role, Window, accesskit::Live, div, prelude::*, px,
};

use crate::{
    Demo,
    stand_in::{self, Palette, TextField, node},
};

/// A screen draws from the demo's state; its listeners change that state.
type Draw = fn(&Demo, &Palette, &mut Window, &mut Context<Demo>) -> AnyElement;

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
        draw: |_, _, _, _| coming("screen-select", "Select and Combobox"),
        first: |_, _| None,
    },
    // batch 2: tooltip, menu, dialog, sheet (overlays lane).
    Screen {
        tab: "tab-overlays",
        label: "Overlays",
        draw: |_, _, _, _| coming("screen-overlays", "Tooltip, Menu, Dialog and Sheet"),
        first: |_, _| None,
    },
    // batch 2: calendar + date picker (dates lane).
    Screen {
        tab: "tab-dates",
        label: "Dates",
        draw: |_, _, _, _| coming("screen-dates", "Calendar and Date picker"),
        first: |_, _| None,
    },
    // batch 2: slider, switch, checkbox, radio (controls lane).
    Screen {
        tab: "tab-controls",
        label: "Controls",
        draw: |_, _, _, _| coming("screen-controls", "Slider, Switch, Checkbox and Radio"),
        first: |_, _| None,
    },
];

/// Whether a popover shows.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Popover {
    Closed,
    Open,
}

/// Each screen's state.
pub struct Screens {
    /// Buttons: how often "Save" was pressed, its focus, the popover and its trigger's focus.
    saved: usize,
    save: FocusHandle,
    popover: Popover,
    details: FocusHandle,
    close: FocusHandle,
    /// Text field.
    name: Entity<TextField>,
}

impl Screens {
    pub fn new(cx: &mut Context<Demo>) -> Self {
        Self {
            saved: 0,
            save: cx.focus_handle().tab_stop(true),
            popover: Popover::Closed,
            details: cx.focus_handle().tab_stop(true),
            close: cx.focus_handle().tab_stop(true),
            name: cx.new(|cx| TextField::new("field-name", "Name", cx)),
        }
    }
}

/// A screen's column: its id names the screen's node, so a check knows which screen shows.
fn column(id: &'static str, label: &'static str) -> parallax::gpui::Stateful<parallax::gpui::Div> {
    node(id)
        .role(Role::Group)
        .aria_label(label)
        .flex()
        .flex_col()
        .gap(px(16.))
}

/// A batch 2 spot: the screen's label until its lane fills it.
fn coming(id: &'static str, label: &'static str) -> AnyElement {
    column(id, label)
        .child(format!("{label}: coming in batch 2"))
        .into_any_element()
}

/// Buttons and the popover: "Save" counts presses into a polite live status; "Details" opens a popover whose
/// "Close" (or Escape) shuts it and gives focus back to "Details".
fn buttons(demo: &Demo, palette: &Palette, _: &mut Window, cx: &mut Context<Demo>) -> AnyElement {
    let screens = &demo.screens;
    let saved = match screens.saved {
        1 => "Saved 1 time".to_string(),
        n => format!("Saved {n} times"),
    };
    let close = |demo: &mut Demo, window: &mut Window, cx: &mut Context<Demo>| {
        demo.screens.popover = Popover::Closed;
        window.focus(&demo.screens.details, cx);
        cx.notify();
    };
    let entity = cx.entity();
    let open = screens.popover == Popover::Open;
    let details = stand_in::button("popover-trigger", "Details", &screens.details, palette)
        .aria_expanded(open)
        .on_click(cx.listener(move |demo, _, window, cx| {
            demo.screens.popover = match demo.screens.popover {
                Popover::Closed => Popover::Open,
                Popover::Open => Popover::Closed,
            };
            if demo.screens.popover == Popover::Open {
                window.focus(&demo.screens.close, cx);
            }
            cx.notify();
        }));
    let panel = div()
        .flex()
        .flex_col()
        .gap(px(12.))
        .child("Saved files stay on this device.")
        .child(
            stand_in::button("popover-close", "Close", &screens.close, palette)
                .on_click(cx.listener(move |demo, _, window, cx| close(demo, window, cx))),
        )
        .into_any_element();
    column("screen-buttons", "Buttons and Popover")
        .child(
            div()
                .flex()
                .items_center()
                .gap(px(16.))
                .child(
                    stand_in::button("button-save", "Save", &screens.save, palette).on_click(
                        cx.listener(|demo, _, _, cx| {
                            demo.screens.saved += 1;
                            cx.notify();
                        }),
                    ),
                )
                .child(
                    node("button-status")
                        .role(Role::Status)
                        .aria_live(Live::Polite)
                        .aria_label(saved.clone())
                        .child(saved),
                ),
        )
        .child(
            div()
                .flex()
                .child(div().child(details).when(open, |trigger| {
                    trigger.child(stand_in::popover(
                        "popover",
                        "Details",
                        panel,
                        move |window, cx| entity.update(cx, |demo, cx| close(demo, window, cx)),
                        palette,
                    ))
                })),
        )
        .into_any_element()
}

/// The text field, alone: what is typed shows in it and is its accessible value.
fn text_field(demo: &Demo, _: &Palette, _: &mut Window, _: &mut Context<Demo>) -> AnyElement {
    column("screen-text-field", "Text fields")
        .child(demo.screens.name.clone())
        .into_any_element()
}
