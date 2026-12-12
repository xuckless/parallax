//! Where the target has no OS view for a kind, Parallax has no widget that could stand in: its poster stays.

use parallax::gpui::{AnyElement, App, SharedString, Window};
use parallax_inlay::Emit;

use crate::{Video, VideoControls, VideoControlsEvent, VideoEvent};

pub fn video(
    _: &Video,
    _: Option<&SharedString>,
    _: Emit<VideoEvent>,
    _: &mut Window,
    _: &mut App,
) -> Option<AnyElement> {
    None
}

pub fn video_controls(
    _: &VideoControls,
    _: Option<&SharedString>,
    _: Emit<VideoControlsEvent>,
    _: &mut Window,
    _: &mut App,
) -> Option<AnyElement> {
    None
}
