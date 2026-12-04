//! The generic level bar in discrete mode: ten blocks, the same model and scripts.

use parallax::gpui::{App, Window};

use super::feedback::boxed;
use super::level_bar::LevelW;
use crate::subject::DynSubject;

pub fn new(_window: &mut Window, cx: &mut App) -> Box<dyn DynSubject> {
    boxed(LevelW(10), cx)
}
