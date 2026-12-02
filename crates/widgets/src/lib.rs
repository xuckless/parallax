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
pub mod theme;
pub mod theme_tokens;

// Foundation widgets.
pub mod button;
pub mod popover;

// Overlays lane (Wave 19 batch 2): tooltip, menu, dialog and sheet.
pub mod dialog;
pub mod menu;
pub mod tooltip;

pub use a11y_disabled::A11yDisabledExt;
pub use button::{Button, ButtonStyles, ButtonVariant};
pub use component_traits::{Disableable, Selectable};
pub use dialog::{CloseReason, DIALOG_PRIORITY, Dialog, DialogKind, Modals, Presentation};
pub use focus_trap::FocusTrapElement;
pub use geometry::Placement;
pub use global_state::{DeferredPopover, GlobalState};
pub use layout_direction::LayoutDirection;
pub use menu::{ContextMenu, DropdownMenu, MenuItem, MenuState};
pub use popover::{Popover, PopoverState};
pub use popup::{POPUP_PRIORITY, Popup, logical_anchor};
pub use positioner::{Align, Positioner, ResolvedPosition};
pub use root::{Root, RootPlugin};
pub use state_style::StateStyle;
pub use styled::{RoleOverride, StyledExt};
pub use theme::{ActiveTheme, Appearance, Theme};
pub use theme_tokens::{
    ColorTokens, ControlMetrics, ControlSize, Material, MaterialTokens, MotionTokens, RadiusTokens,
    ShadowTokens, SizeTokens,
};
pub use tooltip::{TOOLTIP_PRIORITY, Tooltip, TooltipLayer};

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
    tooltip::init(cx);
    dialog::init(cx);
    menu::init(cx);
}

#[cfg(test)]
mod test_support;
