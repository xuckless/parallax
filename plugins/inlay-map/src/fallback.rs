//! Where the target has no OS view for a kind, Parallax has no widget that could stand in: its poster stays.

use parallax::gpui::{AnyElement, App, SharedString, Window};
use parallax_inlay::Emit;

use crate::{MapView, MapViewEvent};

pub fn map_view(
    _: &MapView,
    _: Option<&SharedString>,
    _: Emit<MapViewEvent>,
    _: &mut Window,
    _: &mut App,
) -> Option<AnyElement> {
    None
}
