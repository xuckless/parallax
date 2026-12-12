//! The kinds drawn by Parallax, where the target has no OS view for them. Empty until their lane lands.

use parallax::gpui::{AnyElement, App, Empty, IntoElement, Window};
use parallax_inlay::Emit;

use crate::{Video, VideoControls, VideoControlsEvent, VideoEvent};

pub fn video(_: &Video, _: Emit<VideoEvent>, _: &mut Window, _: &mut App) -> AnyElement {
    Empty.into_any_element()
}

pub fn video_controls(
    _: &VideoControls,
    _: Emit<VideoControlsEvent>,
    _: &mut Window,
    _: &mut App,
) -> AnyElement {
    Empty.into_any_element()
}
