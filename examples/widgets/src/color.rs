//! The Colour screen (docs/examples-widgets.md): parallax-widgets' colour picker with alpha and four named swatches,
//! and a live status with its hex, every node named by a stable id for a11y/expected.json; below it, the OS's live
//! system colours (parallax-platform's `observe_system_colors`, docs/system-colors.md), whose accent and label also
//! show beside the theme switch on every screen.

use std::{cell::Cell, rc::Rc};

use parallax::gpui::{
    AnyElement, App, Context, Entity, FocusHandle, Hsla, Role, Subscription, Window,
    accesskit::Live, div, prelude::*, px, rgb,
};
use parallax::platform::{Contrast, SystemColors, observe_system_colors};
use parallax::widgets::{ActiveTheme as _, ColorPicker, ColorPickerEvent, ColorPickerState};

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

/// The OS's system colours for the demo's window, kept in step while it lives.
pub struct System {
    /// The observer's latest snapshot. A cell, not the demo's own field: the observer runs at once, while the demo is
    /// still being made, so it cannot update the demo's entity.
    colors: Rc<Cell<Option<SystemColors>>>,
    _sync: Subscription,
}

impl System {
    pub fn new(window: &mut Window, cx: &mut App) -> Self {
        let colors = Rc::new(Cell::new(None));
        let sync = observe_system_colors(window, cx, {
            let colors = colors.clone();
            move |snapshot, window, _| {
                log::info!("widgets: system colours {}", describe(&snapshot));
                colors.set(Some(snapshot));
                window.refresh();
            }
        });
        Self {
            colors,
            _sync: sync,
        }
    }
}

/// `#RRGGBB`, or `#RRGGBBAA` when not opaque.
fn hex(color: Hsla) -> String {
    let rgba = color.to_rgb();
    let byte = |c: f32| (c.clamp(0., 1.) * 255.).round() as u8;
    let rgb = format!(
        "#{:02X}{:02X}{:02X}",
        byte(rgba.r),
        byte(rgba.g),
        byte(rgba.b)
    );
    match byte(rgba.a) {
        255 => rgb,
        alpha => format!("{rgb}{alpha:02X}"),
    }
}

/// Reads one role of a snapshot.
type RoleOf = fn(&SystemColors) -> Hsla;

/// The swatches the screen shows, by role. Add one with a row.
const SYSTEM: [(&str, RoleOf); 9] = [
    ("Accent", |c| c.accent),
    ("Accent text", |c| c.accent_text),
    ("Label", |c| c.label),
    ("Secondary label", |c| c.secondary_label),
    ("Background", |c| c.background),
    ("Secondary background", |c| c.secondary_background),
    ("Separator", |c| c.separator),
    ("Selection", |c| c.selection),
    ("Link", |c| c.link),
];

/// One line for the log: each role's hex and the contrast.
fn describe(colors: &SystemColors) -> String {
    let roles: Vec<String> = SYSTEM
        .iter()
        .map(|(name, role)| format!("{name} {}", hex(role(colors))))
        .collect();
    let contrast = match colors.contrast {
        Contrast::Standard => "standard",
        Contrast::More => "more",
    };
    format!("{}, contrast {contrast}", roles.join(", "))
}

/// A swatch of `color`, outlined in the theme's border.
fn swatch(color: Hsla, cx: &Context<Demo>) -> impl IntoElement {
    div()
        .size(px(20.))
        .rounded(px(4.))
        .border_1()
        .border_color(cx.theme().colors.border)
        .bg(color)
}

/// Beside the theme switch on every screen: an "Accent" chip (the accent with its accent text) and a label swatch.
/// Decorative: the Colour screen's list is what screen readers read.
pub fn system_strip(system: &System, cx: &Context<Demo>) -> impl IntoElement {
    let strip = div().id("system-strip").flex().items_center().gap(px(8.));
    match system.colors.get() {
        None => strip,
        Some(colors) => strip
            .child(
                div()
                    .id("system-accent")
                    .px(px(12.))
                    .py(px(6.))
                    .rounded(cx.theme().radius.md)
                    .bg(colors.accent)
                    .text_color(colors.accent_text)
                    .child("Accent"),
            )
            .child(div().id("system-label").child(swatch(colors.label, cx))),
    }
}

/// The OS's system colours: a swatch and its hex per role, then the contrast.
fn system_colors(system: &System, cx: &Context<Demo>) -> impl IntoElement {
    let body = match system.colors.get() {
        None => div().child("Waiting for the OS"),
        Some(colors) => {
            let rows = SYSTEM.iter().map(|(name, role)| {
                let color = role(&colors);
                div()
                    .flex()
                    .items_center()
                    .gap(px(8.))
                    .child(swatch(color, cx))
                    .child(format!("{name} {}", hex(color)))
            });
            let contrast = match colors.contrast {
                Contrast::Standard => "Contrast: standard",
                Contrast::More => "Contrast: more",
            };
            div()
                .flex()
                .flex_col()
                .gap(px(4.))
                .children(rows)
                .child(contrast)
        }
    };
    node("system-colors")
        .role(Role::Group)
        .aria_label("System colours")
        .flex()
        .flex_col()
        .gap(px(4.))
        .child(body)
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
        .child(system_colors(&demo.system, cx))
        .into_any_element()
}
