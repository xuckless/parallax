//! The demo's screens, one row of `SCREENS` each: a widget group with every widget's accessibility node named by a
//! stable id, the ids a11y/expected.json's rows use (docs/examples-widgets.md).

use parallax::gpui::{
    AnyElement, Context, Div, Entity, FocusHandle, Focusable, Role, Stateful, Window,
    accesskit::Live, div, prelude::*,
};
use parallax::parallax_widgets::{
    ActiveTheme, Button, ButtonVariant, Combobox, ComboboxState, Popover, Select, SelectItem,
    SelectState, text_field,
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
    Screen {
        tab: "tab-select",
        label: "Select",
        draw: select,
        first: |screens, cx| Some(screens.fruit.focus_handle(cx)),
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
    /// Select and combobox: a fruit (Cherry chosen, Blueberry disabled) and a language typed with suggestions.
    fruit: Entity<SelectState>,
    language: Entity<ComboboxState>,
}

impl Screens {
    pub fn new(window: &mut Window, cx: &mut Context<Demo>) -> Self {
        let fruits = ["Apple", "Banana", "Blueberry", "Cherry", "Grape", "Kiwi"]
            .map(|label| SelectItem::new(label).disabled(label == "Blueberry"));
        let languages = ["Rust", "Ruby", "Python", "Perl", "PHP", "Swift"].map(SelectItem::new);
        Self {
            saved: 0,
            save: cx.focus_handle().tab_stop(true),
            name: cx.new(|cx| TextField::new("field-name", "Name", cx)),
            fruit: cx.new(|cx| SelectState::new(fruits.to_vec(), Some(3), cx)),
            language: cx.new(|cx| {
                ComboboxState::new(
                    languages.to_vec(),
                    None,
                    |cx| {
                        text_field::TextField::new("combobox-language-field", cx).label("Language")
                    },
                    window,
                    cx,
                )
            }),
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

/// A select (Enter, Space or a press opens it; arrows, Home/End and letters move; Enter chooses) and a combobox
/// (typing filters the languages; Down and Enter choose one).
fn select(demo: &Demo, _: &mut Window, cx: &mut Context<Demo>) -> AnyElement {
    column("screen-select", "Select and Combobox", cx)
        .child(
            Select::new("select-fruit", &demo.screens.fruit)
                .label("Fruit")
                .placeholder("Pick a fruit")
                .accessibility_id("select-fruit"),
        )
        .child(
            Combobox::new("combobox-language", &demo.screens.language)
                .label("Language")
                .accessibility_id("combobox-language"),
        )
        .into_any_element()
}

/// The text field, alone: what is typed shows in it and is its accessible value.
fn text_field(demo: &Demo, _: &mut Window, cx: &mut Context<Demo>) -> AnyElement {
    column("screen-text-field", "Text fields", cx)
        .child(demo.screens.name.clone())
        .into_any_element()
}
