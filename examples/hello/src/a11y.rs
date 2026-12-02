//! hello's accessibility screen: one of each control a screen reader must read and drive, every node with an
//! explicit, stable id (also its `accessibility_id`, so platform dumps can find it). `text!()`'s ids come from the
//! source location and move with every edit, so this screen draws plain strings and names nodes with `aria_label`.
//! Patterns (focusable tab stops, the switch, list items' position in set) follow upstream GPUI's
//! `examples/a11y.rs` @ ec7624f (Apache-2.0, Zed Industries).
//!
//! What every adapter must expose is the table in `a11y/expected.json`; `tests` below checks GPUI's own tree
//! against it (docs/examples-a11y.md).

use parallax::gpui::{
    AccessibleAction, App, Context, Div, EventEmitter, FocusHandle, IntoElement, Role,
    SharedString, Stateful, Toggled, Window,
    accesskit::{ActionData, Live},
    div,
    prelude::*,
    px, relative, rgb, rgba,
};

use parallax::parallax_widgets::text_field::TextField;

use crate::{field, text_px, watch_field};

#[cfg(test)]
mod tests;

/// Rows in the list: more than a phone screen holds, so a screen reader has to scroll it.
const ROWS: usize = 60;

/// The slider's range and step.
const VOLUME: (i32, i32, i32) = (0, 100, 10);

/// The screen's colours. None is one the smoke scripts look for (they look only at the main screen).
const PANEL: u32 = 0x313244;
const BUTTON: u32 = 0x45475a;
const ON: u32 = 0x89b4fa;

/// Text size per heading level, from level 1. Add a row to use a deeper level.
const HEADING_SIZES: [f32; 2] = [24., 20.];

/// A press of a control, by pointer, key or screen reader.
type Press = fn(&mut A11yDemo, Option<&ActionData>, &mut Window, &mut Context<A11yDemo>);

pub struct A11yDemo {
    /// What "Add one" counted; the polite live counter reads it.
    count: usize,
    /// The check box.
    reports: bool,
    /// The switch.
    dark_mode: bool,
    /// The slider, within `VOLUME`.
    volume: i32,
    name: parallax::gpui::Entity<TextField>,
    /// Logs its selections and submits.
    _name: parallax::gpui::Subscription,
    dialog: Dialog,
    /// The dialog's Close button: focused when the dialog opens.
    close: FocusHandle,
}

/// Whether the modal dialog shows.
#[derive(Clone, Copy, PartialEq)]
enum Dialog {
    Closed,
    Open,
}

/// "Back" was pressed: hello shows its main screen.
pub struct Back;

impl EventEmitter<Back> for A11yDemo {}

impl A11yDemo {
    pub fn new(cx: &mut Context<Self>) -> Self {
        let name = cx.new(|cx| field("Name", cx));
        Self {
            count: 0,
            reports: false,
            dark_mode: false,
            volume: 50,
            _name: watch_field(&name, cx),
            name,
            dialog: Dialog::Closed,
            close: cx.focus_handle(),
        }
    }

    fn set_volume(&mut self, volume: f64, cx: &mut Context<Self>) {
        let (min, max, step) = VOLUME;
        let stepped = (volume / f64::from(step)).round() as i32 * step;
        self.volume = stepped.clamp(min, max);
        cx.notify();
    }
}

/// A node with `id` as both its GPUI element id and its accessibility id.
fn node(id: impl Into<SharedString>) -> Stateful<Div> {
    let id = id.into();
    div().id(id.clone()).accessibility_id(id)
}

/// A focusable control `press` runs for on a click or a tap; a screen reader's `Click` reaches it through GPUI's
/// fallback, a mouse click at the node's bounds.
fn pressable(element: Stateful<Div>, press: Press, cx: &mut Context<A11yDemo>) -> Stateful<Div> {
    element
        .focusable()
        .tab_stop(true)
        .cursor_pointer()
        .on_click(cx.listener(move |demo, _, window, cx| press(demo, None, window, cx)))
}

fn heading(id: &'static str, level: usize, text: &'static str, cx: &App) -> Stateful<Div> {
    node(id)
        .role(Role::Heading)
        .aria_level(level)
        .aria_label(text)
        .text_size(text_px(HEADING_SIZES[level - 1], cx))
        .child(text)
}

/// A button's look and node (the start screen's "Accessibility" button too).
pub(crate) fn button(id: &'static str, label: &'static str) -> Stateful<Div> {
    node(id)
        .role(Role::Button)
        .aria_label(label)
        .px(px(16.))
        .py(px(8.))
        .rounded_md()
        .bg(rgb(BUTTON))
        .child(label)
}

/// The two kinds of toggle the screen shows.
#[derive(Clone, Copy)]
enum Toggle {
    CheckBox,
    Switch,
}

/// A check box or switch: the control's look, then its label, the whole row one node.
fn toggle(id: &'static str, kind: Toggle, label: &'static str, on: bool) -> Stateful<Div> {
    let (role, look) = match kind {
        Toggle::Switch => (
            Role::Switch,
            div()
                .w(px(44.))
                .h(px(24.))
                .rounded_full()
                .bg(rgb(if on { ON } else { BUTTON }))
                .child(
                    div()
                        .size(px(20.))
                        .mt(px(2.))
                        .ml(px(if on { 22. } else { 2. }))
                        .rounded_full()
                        .bg(rgb(0xcdd6f4)),
                ),
        ),
        Toggle::CheckBox => (
            Role::CheckBox,
            div()
                .size(px(24.))
                .rounded_sm()
                .border_2()
                .border_color(rgb(ON))
                .flex()
                .items_center()
                .justify_center()
                // A filled square, not a ✓: the web's embedded fonts have no check mark.
                .when(on, |look| {
                    look.child(div().size(px(12.)).rounded_sm().bg(rgb(ON)))
                }),
        ),
    };
    node(id)
        .role(role)
        .aria_label(label)
        .aria_toggled(if on { Toggled::True } else { Toggled::False })
        .flex()
        .items_center()
        .gap(px(12.))
        .child(look)
        .child(label)
}

impl Render for A11yDemo {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let controls = div()
            .flex()
            .flex_col()
            .gap(px(16.))
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(16.))
                    .child(pressable(
                        button("a11y-increment", "Add one"),
                        |demo, _, _, cx| {
                            demo.count += 1;
                            cx.notify();
                        },
                        cx,
                    ))
                    // A polite live region: screen readers read the new count without moving focus (patch 0074).
                    .child({
                        let count = format!("Count: {}", self.count);
                        node("a11y-counter")
                            .role(Role::Status)
                            .aria_live(Live::Polite)
                            .aria_label(count.clone())
                            .child(count)
                    }),
            )
            .child(pressable(
                toggle(
                    "a11y-checkbox",
                    Toggle::CheckBox,
                    "Send reports",
                    self.reports,
                ),
                |demo, _, _, cx| {
                    demo.reports = !demo.reports;
                    cx.notify();
                },
                cx,
            ))
            .child(pressable(
                toggle("a11y-switch", Toggle::Switch, "Dark mode", self.dark_mode),
                |demo, _, _, cx| {
                    demo.dark_mode = !demo.dark_mode;
                    cx.notify();
                },
                cx,
            ))
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(8.))
                    .child(format!("Volume: {}", self.volume))
                    .child(self.slider(cx)),
            );
        let screen = node("a11y-screen")
            .role(Role::ScrollView)
            .aria_label("Accessibility")
            .size_full()
            .overflow_y_scroll()
            .flex()
            .flex_col()
            .gap(px(20.))
            .p(px(24.))
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(16.))
                    .child(pressable(
                        button("a11y-back", "Back"),
                        |_, _, _, cx| cx.emit(Back),
                        cx,
                    ))
                    .child(heading("a11y-title", 1, "Accessibility", cx)),
            )
            .child(heading("a11y-controls", 2, "Controls", cx))
            .child(controls)
            .child(heading("a11y-text", 2, "Text", cx))
            .child(crate::fields_line(cx).child(self.name.clone()))
            .child(heading("a11y-image-heading", 2, "Image", cx))
            .child(
                // The image is drawn, not loaded: three offset squares, Parallax's mark.
                node("a11y-image")
                    .role(Role::Image)
                    .flex_none()
                    .aria_label("Three offset squares")
                    .relative()
                    .size(px(64.))
                    .children(
                        [(0., ON), (12., 0xcba6f7), (24., 0xf38ba8)].map(|(at, colour)| {
                            div()
                                .absolute()
                                .left(px(at))
                                .top(px(at))
                                .size(px(40.))
                                .rounded_sm()
                                .bg(rgb(colour))
                        }),
                    ),
            )
            .child(heading("a11y-list-heading", 2, "List", cx))
            .child(
                node("a11y-list")
                    .role(Role::List)
                    .aria_label("Rows")
                    .flex_none()
                    .h(px(200.))
                    .overflow_y_scroll()
                    .rounded_md()
                    .bg(rgb(PANEL))
                    .children((1..=ROWS).map(|row| {
                        let label = format!("Row {row}");
                        node(format!("a11y-row-{row}"))
                            .role(Role::ListItem)
                            .aria_label(label.clone())
                            .aria_position_in_set(row)
                            .aria_size_of_set(ROWS)
                            .px(px(12.))
                            .py(px(6.))
                            .child(label)
                    })),
            )
            // In a row, so the button keeps its own width.
            .child(div().flex().child(pressable(
                button("a11y-open-dialog", "Open dialog"),
                |demo, _, window, cx| {
                    demo.dialog = Dialog::Open;
                    window.focus(&demo.close, cx);
                    cx.notify();
                },
                cx,
            )));
        div()
            .size_full()
            .relative()
            .child(screen)
            .when(self.dialog == Dialog::Open, |root| {
                root.child(self.dialog(cx))
            })
    }
}

impl A11yDemo {
    /// Volume: a screen reader's Increment, Decrement and SetValue move it; a tap on the track's left or right half
    /// steps it down or up.
    fn slider(&self, cx: &mut Context<Self>) -> Stateful<Div> {
        let (min, max, step) = VOLUME;
        let fill = f64::from(self.volume - min) / f64::from(max - min);
        let slider =
            node("a11y-slider")
                .role(Role::Slider)
                .aria_label("Volume")
                .aria_numeric_value(f64::from(self.volume))
                .aria_min_numeric_value(f64::from(min))
                .aria_max_numeric_value(f64::from(max))
                .aria_numeric_value_step(f64::from(step))
                .focusable()
                .tab_stop(true)
                .relative()
                .w_full()
                .h(px(32.))
                .rounded_full()
                .bg(rgb(BUTTON))
                .child(
                    div()
                        .absolute()
                        .left_0()
                        .top_0()
                        .h_full()
                        .w(relative(fill as f32))
                        .rounded_full()
                        .bg(rgb(ON)),
                )
                .child(div().absolute().size_full().flex().children(
                    [("a11y-slider-down", -1), ("a11y-slider-up", 1)].map(|(id, direction)| {
                        div().id(id).h_full().flex_1().on_click(cx.listener(
                            move |demo, _, _, cx| {
                                demo.set_volume(f64::from(demo.volume + direction * step), cx)
                            },
                        ))
                    }),
                ));
        // (action, what it does): one row per action a screen reader may send; each runs when it requests it.
        let actions: [(AccessibleAction, Press); 3] = [
            (AccessibleAction::Increment, |demo, _, _, cx| {
                demo.set_volume(f64::from(demo.volume + VOLUME.2), cx)
            }),
            (AccessibleAction::Decrement, |demo, _, _, cx| {
                demo.set_volume(f64::from(demo.volume - VOLUME.2), cx)
            }),
            (AccessibleAction::SetValue, |demo, data, _, cx| {
                if let Some(ActionData::NumericValue(value)) = data {
                    demo.set_volume(*value, cx)
                }
            }),
        ];
        actions.into_iter().fold(slider, |slider, (action, press)| {
            let demo = cx.entity().downgrade();
            slider.on_a11y_action(action, move |data, window, cx| {
                if let Err(error) = demo.update(cx, |demo, cx| press(demo, data, window, cx)) {
                    log::error!("a11y screen gone: {error:#}");
                }
            })
        })
    }

    /// The modal dialog over the screen: it takes every pointer event, and its Close button takes focus.
    fn dialog(&self, cx: &mut Context<Self>) -> Div {
        div()
            .absolute()
            .top_0()
            .left_0()
            .size_full()
            .occlude()
            .flex()
            .items_center()
            .justify_center()
            .bg(rgba(0x11111bcc))
            .child(
                node("a11y-dialog")
                    .role(Role::Dialog)
                    .aria_label("Close the dialog?")
                    // GPUI's aria API has no `modal`; the node's own builder sets it.
                    .a11y_synthetic_children(|subtree| subtree.parent_node().set_modal())
                    .flex()
                    .flex_col()
                    .gap(px(16.))
                    .p(px(24.))
                    .rounded_lg()
                    .bg(rgb(PANEL))
                    .child("Close the dialog?")
                    .child(pressable(
                        button("a11y-dialog-close", "Close").track_focus(&self.close),
                        |demo, _, _, cx| {
                            demo.dialog = Dialog::Closed;
                            cx.notify();
                        },
                        cx,
                    )),
            )
    }
}
