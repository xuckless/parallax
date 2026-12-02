//! Stand-ins for widgets whose lanes have not landed, so the demo and its checks run before them. Each is the
//! smallest thing with the accessibility node and the input behaviour the check table (a11y/expected.json) names,
//! its look read from the theme; the real widget replaces it and the table stays.
//!
//! - text field: stand-in until text-field lands (parallax-widgets' `TextField`).

use parallax::gpui::{
    Context, Div, FocusHandle, KeyDownEvent, Role, SharedString, Stateful, Window,
    accesskit::{Action, ActionData},
    div,
    prelude::*,
};
use parallax::parallax_widgets::ActiveTheme;

/// A node with `id` as both its GPUI element id and its accessibility id (the table finds nodes by it).
pub fn node(id: impl Into<SharedString>) -> Stateful<Div> {
    let id = id.into();
    div().id(id.clone()).accessibility_id(id)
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
