//! A build target with no platform: no OS colours, so every role is its table's fixed value.

use futures::channel::mpsc::UnboundedSender;
use gpui::{App, Hsla, Window};

use super::{Contrast, Signal};

#[derive(Debug, Clone, Copy)]
pub(super) struct State;

/// Nothing to keep: every read asks the OS.
pub(super) const INITIAL: State = State;

pub(super) fn read(_: &Window, _: &State, _: &str) -> Option<Hsla> {
    None
}

pub(super) fn contrast(_: &Window, _: &State) -> Contrast {
    Contrast::Standard
}

pub(super) struct Watch;

pub(super) fn watch(_: &Window, _: &App, _: UnboundedSender<Signal>) -> Watch {
    Watch
}
