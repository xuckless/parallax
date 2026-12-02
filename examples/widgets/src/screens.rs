//! The demo's screens, one row of `SCREENS` each: a widget group with every widget's accessibility node named by a
//! stable id, the ids a11y/expected.json's rows use (docs/examples-widgets.md).

use std::rc::Rc;

use parallax::gpui::{
    Action, AnyElement, App, Context, Div, Entity, FocusHandle, Role, Stateful, Window,
    accesskit::Live, div, prelude::*,
};
use parallax::parallax_widgets::{
    ActiveTheme, Button, ButtonVariant, CloseReason, Dialog, DropdownMenu, MenuItem, Modals,
    Placement, Popover, Tooltip,
    actions::{Cancel, Confirm},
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
        draw: overlays,
        first: |screens, _| Some(screens.bold.clone()),
    },
    // batch 2: calendar + date picker (dates lane).
    Screen {
        tab: "tab-dates",
        label: "Dates",
        draw: |_, _, cx| coming("screen-dates", "Calendar and Date picker", cx),
        first: |_, _| None,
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
    /// Overlays: what the menu, dialog or sheet last did (a polite live status), the menu's check row, and the
    /// tooltip's trigger (the screen's first control).
    last: &'static str,
    wrap: bool,
    bold: FocusHandle,
}

impl Screens {
    pub fn new(cx: &mut Context<Demo>) -> Self {
        Self {
            saved: 0,
            save: cx.focus_handle().tab_stop(true),
            name: cx.new(|cx| TextField::new("field-name", "Name", cx)),
            last: "none",
            wrap: false,
            bold: cx.focus_handle().tab_stop(true),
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

/// Records what an overlay did into the screen's live status.
fn record(demo: &Entity<Demo>, last: &'static str, cx: &mut App) {
    demo.update(cx, |demo, cx| {
        demo.screens.last = last;
        cx.notify();
    });
}

/// A button that dispatches `action` from inside the dialog it sits in (its focus is there), so the dialog's own
/// decision and close order run.
fn dispatching(id: &'static str, label: &'static str, action: impl Action + Clone) -> Button {
    Button::new(id)
        .accessibility_id(id)
        .accessibility_label(label)
        .child(label)
        .on_click(move |_, window, cx| window.dispatch_action(action.boxed_clone(), cx))
}

/// Tooltip, menu, dialog and sheet: "Bold" has a tooltip; "Edit" opens a menu (Cut, a Word wrap check row, a Share
/// submenu with Mail); "Delete…" opens an alert dialog (Cancel, Delete); "Filters" opens a bottom sheet (Done). What
/// each did shows in the live status `overlay-status`.
fn overlays(demo: &Demo, _: &mut Window, cx: &mut Context<Demo>) -> AnyElement {
    let entity = cx.entity();
    let on = |last: &'static str| {
        let entity = entity.clone();
        move |_: &mut Window, cx: &mut App| record(&entity, last, cx)
    };
    let wrap = demo.screens.wrap;
    let toggle_wrap = {
        let entity = entity.clone();
        move |_: &mut Window, cx: &mut App| {
            entity.update(cx, |demo, cx| {
                demo.screens.wrap = !demo.screens.wrap;
                demo.screens.last = if demo.screens.wrap {
                    "Word wrap on"
                } else {
                    "Word wrap off"
                };
                cx.notify();
            })
        }
    };
    let bold = Tooltip::new("tooltip-bold", "Bold text")
        .accessibility_id("tooltip-bold")
        .trigger(
            Button::new("button-bold")
                .accessibility_id("button-bold")
                .accessibility_label("Bold")
                .track_focus(&demo.screens.bold)
                .child("B")
                .on_click({
                    let entity = entity.clone();
                    move |_, _, cx| record(&entity, "Bold", cx)
                }),
        );
    let menu = DropdownMenu::new("menu-edit")
        .label("Edit")
        .accessibility_id("menu-edit")
        .trigger(
            Button::new("menu-edit-button")
                .accessibility_id("menu-edit-button")
                .accessibility_label("Edit")
                .variant(ButtonVariant::Secondary)
                .child("Edit"),
        )
        .items([
            MenuItem::new("Cut")
                .shortcut("Ctrl+X")
                .accessibility_id("menu-cut")
                .on_select(on("Cut")),
            MenuItem::checkbox("Word wrap", wrap)
                .accessibility_id("menu-wrap")
                .on_select(toggle_wrap),
            MenuItem::separator(),
            MenuItem::submenu(
                "Share",
                [MenuItem::new("Mail")
                    .accessibility_id("menu-mail")
                    .on_select(on("Mail"))],
            )
            .accessibility_id("menu-share"),
        ]);
    // What a dialog's close reason records: `done` when confirmed, `kept` otherwise.
    let closed = |kept: &'static str, done: &'static str| {
        let entity = entity.clone();
        Rc::new(move |reason: CloseReason, cx: &mut App| {
            let last = match reason {
                CloseReason::Confirm => done,
                CloseReason::Cancel | CloseReason::ScrimPress | CloseReason::Drag => kept,
            };
            record(&entity, last, cx);
        })
    };
    let delete = {
        let closed = closed("Kept", "Deleted");
        Button::new("dialog-open")
            .accessibility_id("dialog-open")
            .accessibility_label("Delete")
            .variant(ButtonVariant::Danger)
            .child("Delete…")
            .on_click(move |_, window, cx| {
                let closed = closed.clone();
                let opened = Modals::open(window, cx, move |dialog: Dialog, _, _| {
                    let closed = closed.clone();
                    dialog
                        .alert()
                        .title("Delete the file?")
                        .description("This cannot be undone.")
                        .accessibility_id("dialog-delete")
                        .footer(dispatching("dialog-cancel", "Cancel", Cancel))
                        .footer(dispatching(
                            "dialog-confirm",
                            "Delete",
                            Confirm { secondary: false },
                        ))
                        .on_close(move |reason, _, cx| closed(reason, cx))
                });
                if let Err(error) = opened {
                    log::error!("widgets: cannot open the dialog: {error}");
                }
            })
    };
    let sheet = {
        let closed = closed("Filters closed", "Filters applied");
        Button::new("sheet-open")
            .accessibility_id("sheet-open")
            .accessibility_label("Filters")
            .variant(ButtonVariant::Secondary)
            .child("Filters")
            .on_click(move |_, window, cx| {
                let closed = closed.clone();
                let opened = Modals::open(window, cx, move |dialog: Dialog, _, _| {
                    let closed = closed.clone();
                    dialog
                        .sheet(Placement::Bottom)
                        .title("Filters")
                        .accessibility_id("sheet-filters")
                        .child("Drag the handle down, or press Done.")
                        .footer(dispatching(
                            "sheet-done",
                            "Done",
                            Confirm { secondary: false },
                        ))
                        .on_close(move |reason, _, cx| closed(reason, cx))
                });
                if let Err(error) = opened {
                    log::error!("widgets: cannot open the dialog: {error}");
                }
            })
    };
    let last = format!("Last: {}", demo.screens.last);
    let gap = cx.theme().size.overlay_padding;
    column("screen-overlays", "Tooltip, Menu, Dialog and Sheet", cx)
        .child(
            div()
                .flex()
                .flex_wrap()
                .items_center()
                .gap(gap)
                .child(bold)
                .child(menu)
                .child(delete)
                .child(sheet),
        )
        .child(
            node("overlay-status")
                .role(Role::Status)
                .aria_live(Live::Polite)
                .aria_label(last.clone())
                .child(last),
        )
        .into_any_element()
}
