//! The generic progress ring on the harness: the bar's model and scripts, drawn as a ring.

use parallax::gpui::{App, Window};
use parallax::widgets::progress::elastic::Shape;

use super::progress::ProgressW;
use super::feedback::boxed;
use crate::subject::DynSubject;

pub fn new(_window: &mut Window, cx: &mut App) -> Box<dyn DynSubject> {
    boxed(ProgressW(Shape::Ring), cx)
}
