//! The kinds drawn by Parallax, where the target has no OS view for them. Empty until their lane lands.

use parallax::gpui::{AnyElement, App, Empty, IntoElement, Window};
use parallax_inlay::Emit;

use crate::{
    Button, ButtonEvent, ColorWell, ColorWellEvent, DatePicker, DatePickerEvent, MenuButton,
    MenuButtonEvent, Segmented, SegmentedEvent, Slider, SliderEvent, Stepper, StepperEvent, Switch,
    SwitchEvent,
};

pub fn button(_: &Button, _: Emit<ButtonEvent>, _: &mut Window, _: &mut App) -> AnyElement {
    Empty.into_any_element()
}

pub fn color_well(
    _: &ColorWell,
    _: Emit<ColorWellEvent>,
    _: &mut Window,
    _: &mut App,
) -> AnyElement {
    Empty.into_any_element()
}

pub fn date_picker(
    _: &DatePicker,
    _: Emit<DatePickerEvent>,
    _: &mut Window,
    _: &mut App,
) -> AnyElement {
    Empty.into_any_element()
}

pub fn menu_button(
    _: &MenuButton,
    _: Emit<MenuButtonEvent>,
    _: &mut Window,
    _: &mut App,
) -> AnyElement {
    Empty.into_any_element()
}

pub fn segmented(
    _: &Segmented,
    _: Emit<SegmentedEvent>,
    _: &mut Window,
    _: &mut App,
) -> AnyElement {
    Empty.into_any_element()
}

pub fn slider(_: &Slider, _: Emit<SliderEvent>, _: &mut Window, _: &mut App) -> AnyElement {
    Empty.into_any_element()
}

pub fn stepper(_: &Stepper, _: Emit<StepperEvent>, _: &mut Window, _: &mut App) -> AnyElement {
    Empty.into_any_element()
}

pub fn switch(_: &Switch, _: Emit<SwitchEvent>, _: &mut Window, _: &mut App) -> AnyElement {
    Empty.into_any_element()
}
