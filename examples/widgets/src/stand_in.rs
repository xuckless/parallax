//! Stand-ins for widgets whose lanes have not landed, so the demo and its checks run before them. Each is the
//! smallest thing with the accessibility node and the input behaviour the check table (a11y/expected.json) names,
//! its look read from the theme; the real widget replaces it and the table stays.
//!
//! - switch (the theme switch): stand-in until the toggles lane (batch 2) lands.
//! - text field: stand-in until text-field lands (parallax-widgets' `TextField`).

use parallax::gpui::{
    App, Context, Div, FocusHandle, KeyDownEvent, Role, SharedString, Stateful, Toggled, Window,
    accesskit::{Action, ActionData},
    div,
    prelude::*,
    px,
};
use parallax::parallax_widgets::ActiveTheme;

/// A node with `id` as both its GPUI element id and its accessibility id (the table finds nodes by it).
pub fn node(id: impl Into<SharedString>) -> Stateful<Div> {
    let id = id.into();
    div().id(id.clone()).accessibility_id(id)
}

/// A switch with its label, the whole row one node. stand-in until the toggles lane lands.
pub fn switch(id: &'static str, label: &'static str, on: bool, cx: &App) -> Stateful<Div> {
    let theme = cx.theme();
    let (colors, size) = (theme.colors, theme.size);
    node(id)
        .role(Role::Switch)
        .aria_label(label)
        .aria_toggled(if on { Toggled::True } else { Toggled::False })
        .focusable()
        .tab_stop(true)
        .cursor_pointer()
        .min_h(size.min_touch_target)
        .flex()
        .items_center()
        .gap(size.overlay_offset)
        .child(
            div()
                .w(px(44.))
                .h(px(24.))
                .rounded(theme.radius.full)
                .bg(if on { colors.primary } else { colors.muted })
                .child(
                    div()
                        .size(px(20.))
                        .mt(px(2.))
                        .ml(px(if on { 22. } else { 2. }))
                        .rounded(theme.radius.full)
                        .bg(colors.primary_foreground),
                ),
        )
        .child(label)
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
        let theme = cx.theme();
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
            .min_h(theme.size.min_touch_target)
            .p(theme.size.overlay_offset)
            .rounded(theme.radius.md)
            .border(theme.size.border_width)
            .border_color(theme.colors.input)
            .child(if self.text.is_empty() {
                self.label.to_string()
            } else {
                self.text.clone()
            })
    }
}
