//! Stand-ins for batch 1's widgets, so the demo and its checks run before the lanes land. Each is the smallest thing
//! with the accessibility node and the input behaviour the check table (a11y/expected.json) names; the real widget
//! replaces it and the table stays.
//!
//! - theme, button, popover: stand-in until foundation lands (parallax-widgets' theme, `Button`, `Popover`).
//! - text field: stand-in until text-field lands (parallax-widgets' `TextField`).

use parallax::gpui::{
    AnyElement, App, Context, Div, FocusHandle, KeyDownEvent, Role, SharedString, Stateful,
    Toggled, Window,
    accesskit::{Action, ActionData},
    anchored, deferred, div,
    prelude::*,
    px, rgb,
};

/// The demo's two looks. stand-in until foundation lands: its theme module gives these as data.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Mode {
    Light = 0,
    Dark = 1,
}

/// One look's colours. stand-in until foundation lands.
pub struct Palette {
    pub background: u32,
    pub surface: u32,
    pub text: u32,
    pub accent: u32,
    pub on_accent: u32,
}

/// Each mode's palette, in `Mode`'s order. stand-in until foundation lands. To add a look, add a variant and its row.
const PALETTES: [Palette; 2] = [
    Palette {
        background: 0xf5f5f7,
        surface: 0xe2e2e8,
        text: 0x1c1c22,
        accent: 0x3a5bd0,
        on_accent: 0xffffff,
    },
    Palette {
        background: 0x18181c,
        surface: 0x2c2c34,
        text: 0xf0f0f4,
        accent: 0x7d97f0,
        on_accent: 0x10101a,
    },
];

pub fn palette(mode: Mode) -> &'static Palette {
    &PALETTES[mode as usize]
}

/// A node with `id` as both its GPUI element id and its accessibility id (the table finds nodes by it).
pub fn node(id: impl Into<SharedString>) -> Stateful<Div> {
    let id = id.into();
    div().id(id.clone()).accessibility_id(id)
}

/// A labelled, focusable button: click, tap, Enter or Space and a screen reader's Click reach its `on_click`
/// (GPUI's keyboard click and a11y fallback). stand-in until foundation lands.
pub fn button(
    id: &'static str,
    label: &'static str,
    focus: &FocusHandle,
    palette: &Palette,
) -> Stateful<Div> {
    node(id)
        .role(Role::Button)
        .aria_label(label)
        .track_focus(focus)
        .cursor_pointer()
        .min_w(px(48.))
        .min_h(px(48.))
        .flex()
        .items_center()
        .justify_center()
        .px(px(16.))
        .rounded_md()
        .bg(rgb(palette.accent))
        .text_color(rgb(palette.on_accent))
        .child(label)
}

/// A switch with its label, the whole row one node. stand-in until batch 2's switch lands.
pub fn switch(id: &'static str, label: &'static str, on: bool, palette: &Palette) -> Stateful<Div> {
    node(id)
        .role(Role::Switch)
        .aria_label(label)
        .aria_toggled(if on { Toggled::True } else { Toggled::False })
        .focusable()
        .tab_stop(true)
        .cursor_pointer()
        .min_h(px(48.))
        .flex()
        .items_center()
        .gap(px(8.))
        .child(
            div()
                .w(px(44.))
                .h(px(24.))
                .rounded_full()
                .bg(rgb(if on { palette.accent } else { palette.surface }))
                .child(
                    div()
                        .size(px(20.))
                        .mt(px(2.))
                        .ml(px(if on { 22. } else { 2. }))
                        .rounded_full()
                        .bg(rgb(palette.on_accent)),
                ),
        )
        .child(label)
}

/// A popover's panel, drawn over everything below its trigger: a dialog named `label` that Escape closes (through
/// `on_escape`). stand-in until foundation lands.
pub fn popover(
    id: &'static str,
    label: &'static str,
    content: AnyElement,
    on_escape: impl Fn(&mut Window, &mut App) + 'static,
    palette: &Palette,
) -> AnyElement {
    deferred(
        anchored().child(
            node(id)
                .role(Role::Dialog)
                .aria_label(label)
                .occlude()
                .mt(px(8.))
                .p(px(16.))
                .rounded_md()
                .bg(rgb(palette.surface))
                .on_key_down(move |event: &KeyDownEvent, window, cx| {
                    if event.keystroke.key == "escape" {
                        on_escape(window, cx);
                        cx.stop_propagation();
                    }
                })
                .child(content),
        ),
    )
    .into_any_element()
}

/// A one-line text field: typed characters and Backspace edit it, a screen reader's SetValue replaces its text. No
/// IME, no selection. stand-in until text-field lands.
pub struct TextField {
    id: &'static str,
    label: &'static str,
    text: String,
    pub focus: FocusHandle,
}

impl TextField {
    pub fn new(id: &'static str, label: &'static str, cx: &mut Context<Self>) -> Self {
        Self {
            id,
            label,
            text: String::new(),
            focus: cx.focus_handle().tab_stop(true),
        }
    }

    fn key(&mut self, event: &KeyDownEvent, cx: &mut Context<Self>) {
        let keystroke = &event.keystroke;
        if keystroke.key == "backspace" {
            self.text.pop();
        } else if let Some(typed) = keystroke
            .key_char
            .as_ref()
            .filter(|_| !keystroke.modifiers.control)
        {
            self.text.push_str(typed);
        } else {
            return;
        }
        cx.stop_propagation();
        cx.notify();
    }
}

impl Render for TextField {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let entity = cx.entity();
        node(self.id)
            .role(Role::TextInput)
            .aria_label(self.label)
            .aria_value(self.text.clone())
            .track_focus(&self.focus)
            .on_key_down(cx.listener(|field, event, _, cx| field.key(event, cx)))
            .on_a11y_action(Action::SetValue, move |data, _, cx| {
                if let Some(ActionData::Value(value)) = data {
                    entity.update(cx, |field, cx| {
                        field.text = value.to_string();
                        cx.notify();
                    });
                }
            })
            .w_full()
            .min_h(px(48.))
            .p(px(8.))
            .rounded_md()
            .border_1()
            .child(if self.text.is_empty() {
                self.label.to_string()
            } else {
                self.text.clone()
            })
    }
}
