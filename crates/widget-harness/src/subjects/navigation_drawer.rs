//! The generic navigation_drawer on the harness (see `overlay_kind`).

use parallax::gpui::{App, Window};
use parallax::widgets::overlays::OverlayKind;

use crate::subject::DynSubject;

pub fn new(_window: &mut Window, cx: &mut App) -> Box<dyn DynSubject> {
    super::overlay_kind::boxed(OverlayKind::Drawer, cx)
}
