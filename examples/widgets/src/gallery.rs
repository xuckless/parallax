//! The Gallery screen (docs/examples-widgets.md, docs/presets-checks.md): every widget in its static states, side by
//! side, each under a stable id, for Gate 10's screenshots. Nothing on it moves or takes focus when it opens, so a
//! capture of it is still. A reference app shows the same rows under the same ids (refapps/), and
//! examples/widgets/a11y/gallery.json names which crop compares with which.

use parallax::gpui::{AnyElement, Context, Entity, Window, div, prelude::*};
use parallax::widgets::{
    ActiveTheme, Button, ButtonVariant, Checkbox, CheckboxState, ProgressBar, Radio, RadioGroup,
    Slider, SliderState, Switch,
};

use crate::{Demo, screens::column};

/// The Gallery's state: its slider's value.
pub struct Gallery {
    slider: Entity<SliderState>,
}

impl Gallery {
    pub fn new(cx: &mut Context<Demo>) -> Self {
        Self {
            slider: cx.new(|_| {
                SliderState::new()
                    .min(0.)
                    .max(100.)
                    .step(1.)
                    .default_value(40.)
            }),
        }
    }
}

/// The buttons: (id, label, variant, disabled). To add a state or variant: a row, and its row in gallery.json.
const BUTTONS: [(&str, &str, ButtonVariant, bool); 6] = [
    (
        "gallery-button-primary",
        "Primary",
        ButtonVariant::Primary,
        false,
    ),
    (
        "gallery-button-secondary",
        "Secondary",
        ButtonVariant::Secondary,
        false,
    ),
    (
        "gallery-button-outline",
        "Outline",
        ButtonVariant::Outline,
        false,
    ),
    ("gallery-button-ghost", "Ghost", ButtonVariant::Ghost, false),
    (
        "gallery-button-danger",
        "Danger",
        ButtonVariant::Danger,
        false,
    ),
    (
        "gallery-button-disabled",
        "Disabled",
        ButtonVariant::Primary,
        true,
    ),
];

/// The switches: (id, label, on, disabled).
const SWITCHES: [(&str, &str, bool, bool); 3] = [
    ("gallery-switch-off", "Off", false, false),
    ("gallery-switch-on", "On", true, false),
    ("gallery-switch-disabled", "Disabled", true, true),
];

/// The check boxes: (id, label, state, disabled).
const CHECKBOXES: [(&str, &str, CheckboxState, bool); 4] = [
    (
        "gallery-checkbox-unchecked",
        "Unchecked",
        CheckboxState::Unchecked,
        false,
    ),
    (
        "gallery-checkbox-checked",
        "Checked",
        CheckboxState::Checked,
        false,
    ),
    (
        "gallery-checkbox-mixed",
        "Mixed",
        CheckboxState::Indeterminate,
        false,
    ),
    (
        "gallery-checkbox-disabled",
        "Disabled",
        CheckboxState::Checked,
        true,
    ),
];

/// The radio buttons, the first selected: (id, label).
const RADIOS: [(&str, &str); 2] = [("gallery-radio-a", "First"), ("gallery-radio-b", "Second")];

/// Every row of widgets, one flex row each.
pub fn gallery(demo: &Demo, _: &mut Window, cx: &mut Context<Demo>) -> AnyElement {
    let gap = cx.theme().size.overlay_padding;
    let row = || div().flex().flex_wrap().items_center().gap(gap);
    let buttons = BUTTONS.map(|(id, label, variant, disabled)| {
        Button::new(id)
            .accessibility_id(id)
            .accessibility_label(label)
            .variant(variant)
            .disabled(disabled)
            .child(label)
    });
    let switches = SWITCHES.map(|(id, label, on, disabled)| {
        Switch::new(id)
            .accessibility_id(id)
            .accessibility_label(label)
            .checked(on)
            .disabled(disabled)
            .child(label)
    });
    let checkboxes = CHECKBOXES.map(|(id, label, state, disabled)| {
        Checkbox::new(id)
            .accessibility_id(id)
            .accessibility_label(label)
            .state(state)
            .disabled(disabled)
            .child(label)
    });
    let radios = RadioGroup::new("gallery-radio")
        .accessibility_id("gallery-radio")
        .accessibility_label("Choice")
        .selected_index(Some(0))
        .radios(RADIOS.map(|(id, label)| {
            Radio::new(id)
                .accessibility_id(id)
                .accessibility_label(label)
                .child(label)
        }));
    column("screen-gallery", "Gallery", cx)
        .child(row().children(buttons))
        .child(row().children(switches))
        .child(row().children(checkboxes))
        .child(radios)
        .child(
            Slider::new(&demo.screens.gallery.slider)
                .accessibility_id("gallery-slider")
                .accessibility_label("Level"),
        )
        .child(
            ProgressBar::new("gallery-progress")
                .accessibility_id("gallery-progress")
                .accessibility_label("Progress")
                .value(Some(60.)),
        )
        .into_any_element()
}
