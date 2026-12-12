//! The kinds drawn by Parallax, where the target has no OS view for them. Empty until their lane lands.

use parallax::gpui::{AnyElement, App, Empty, IntoElement, Window};
use parallax_inlay::Emit;

use crate::{FloatingButton, FloatingButtonEvent, TabBar, TabBarEvent, Toolbar, ToolbarEvent};

pub fn floating_button(
    _: &FloatingButton,
    _: Emit<FloatingButtonEvent>,
    _: &mut Window,
    _: &mut App,
) -> AnyElement {
    Empty.into_any_element()
}

pub fn tab_bar(_: &TabBar, _: Emit<TabBarEvent>, _: &mut Window, _: &mut App) -> AnyElement {
    Empty.into_any_element()
}

pub fn toolbar(_: &Toolbar, _: Emit<ToolbarEvent>, _: &mut Window, _: &mut App) -> AnyElement {
    Empty.into_any_element()
}
