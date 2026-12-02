//! Stylable widgets for GPUI: behaviour ported from GPUI Kit's `gpui-base`, every look read from a [`theme`] given as
//! data. See docs/widgets.md.
//!
//! Lanes fill the modules below (Wave 19); each module's doc names its owner until it lands.

// Foundation: theme, overlay infrastructure and shared helpers (docs/widgets-theme.md, docs/widgets-overlays.md).
mod a11y_disabled;
pub mod actions;
pub mod component_traits;
pub mod focus_trap;
pub mod geometry;
mod global_state;
pub mod layout_direction;
pub mod popup;
pub mod positioner;
pub mod root;
pub mod state_style;
pub mod styled;
pub mod text_field;
pub mod theme;
pub mod theme_tokens;

// Foundation widgets.
pub mod button;
pub mod popover;

// Toggles: slider, switch, check box, radio (docs/widgets-toggles.md).
pub mod checkbox;
pub mod radio;
pub mod slider;
pub mod switch;
mod toggle_control;

// Calendar and date picker (docs/widgets-calendar.md).
pub mod calendar;
pub mod date_picker;

// Select and combobox (docs/widgets-select.md).
pub mod combobox;
pub mod combobox_root;
pub mod select;
pub mod select_list;
pub mod select_root;
// Overlays lane (Wave 19 batch 2): tooltip, menu, dialog and sheet.
pub mod dialog;
pub mod menu;
pub mod tooltip;
// Navigation chrome (Wave 19 batch 3): app bar, tab bar and tab stacks, tabs, segmented control
// (docs/widgets-navigation.md).
pub mod app_bar;
mod indicator;
mod roving;
mod scroll_link;
pub mod segmented;
pub mod tab_bar;
pub mod tabs;

pub use a11y_disabled::A11yDisabledExt;
pub use app_bar::{AppBar, AppBarMotion, AppBarPart};
pub use button::{Button, ButtonMotion, ButtonPart, ButtonVariant};
pub use calendar::{
    Calendar, CalendarEvent, CalendarItemKind, CalendarState, CalendarView, Date, Matcher,
};
pub use checkbox::{Checkbox, CheckboxState};
pub use combobox::{Combobox, ComboboxEvent, ComboboxState};
pub use combobox_root::ComboboxRoot;
pub use component_traits::{Disableable, Selectable};
pub use date_picker::{DatePicker, DatePickerEvent, DatePickerState};
pub use dialog::{CloseReason, DIALOG_PRIORITY, Dialog, DialogKind, Modals, Presentation};
pub use focus_trap::FocusTrapElement;
pub use geometry::Placement;
pub use global_state::{DeferredPopover, GlobalState};
pub use jiff;
pub use layout_direction::LayoutDirection;
pub use menu::{ContextMenu, DropdownMenu, MenuItem, MenuState};
pub use popover::{Popover, PopoverMotion, PopoverPart, PopoverState};
pub use popup::{POPUP_PRIORITY, Popup, follow_active_item, logical_anchor};
pub use positioner::{Align, Positioner, ResolvedPosition, available_size, max_size};
pub use radio::{Radio, RadioGroup};
pub use root::{Root, RootPlugin};
pub use scroll_link::ScrollBehavior;
pub use segmented::{Segment, SegmentedControl, SegmentedMotion, SegmentedPart};
pub use select::{Select, SelectEvent, SelectState};
pub use select_list::{ListInput, ListPopup, SelectItem, Target};
pub use select_root::SelectRoot;
pub use slider::{Slider, SliderEvent, SliderState, SliderValue, Thumb};
pub use state_style::{Customize, PartStyles, State, StateStyle};
pub use styled::{RoleOverride, StyledExt};
pub use switch::Switch;
pub use tab_bar::{TabBar, TabBarItem, TabBarMotion, TabBarPart, TabStacks};
pub use tabs::{Activation, TabItem, Tabs, TabsMotion, TabsPart};
pub use theme::{ActiveTheme, Appearance, Theme};
pub use theme_tokens::{
    ColorTokens, ControlMetrics, ControlSize, Material, MaterialTokens, MotionTokens, NavMetrics,
    RadiusTokens, ShadowTokens, SizeTokens, ToggleMetrics,
};
pub use toggle_control::ToggleStyles;
pub use tooltip::{TOOLTIP_PRIORITY, Tooltip, TooltipLayer, TooltipMotion, TooltipPart};

use gpui::App;

/// Errors of parallax-widgets: one enum for the crate.
#[derive(Clone, Debug, thiserror::Error, PartialEq, Eq)]
pub enum Error {
    /// A widget or the app read the theme before the app set one with [`Theme::set`].
    #[error("no theme: call Theme::set before opening a window that shows widgets")]
    NoTheme,
    /// The window's root view is not a [`Root`].
    #[error("the window's root view is not a parallax_widgets::Root")]
    NoRoot,
}

/// Binds the widgets' keys and creates the globals their behaviour keeps (open popups, focus traps). Call once at
/// start-up, with [`Theme::set`], before opening a window.
pub fn init(cx: &mut App) {
    GlobalState::init(cx);
    focus_trap::init(cx);
    root::init(cx);
    popover::init(cx);
    select_root::init(cx);
    combobox_root::init(cx);
    select_list::init(cx);
    text_field::bind_keys(cx);
    tooltip::init(cx);
    dialog::init(cx);
    menu::init(cx);
}

#[cfg(test)]
mod test_support;
