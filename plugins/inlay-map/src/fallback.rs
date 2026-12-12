//! The kinds drawn by Parallax, where the target has no OS view for them. Empty until their lane lands.

use parallax::gpui::{AnyElement, App, Empty, IntoElement, Window};
use parallax_inlay::Emit;

use crate::{MapView, MapViewEvent};

pub fn map_view(_: &MapView, _: Emit<MapViewEvent>, _: &mut Window, _: &mut App) -> AnyElement {
    Empty.into_any_element()
}
