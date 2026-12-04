//! The elastic search bar on the harness: the elastic field with a magnifier that morphs into a clear ×.

use parallax::gpui::{App, Window};
use parallax::widgets::search_bar::elastic::CONFIG;

use super::text_field::FieldSubject;
use crate::subject::DynSubject;

pub fn new(_window: &mut Window, cx: &mut App) -> Box<dyn DynSubject> {
    FieldSubject::with("Search bar", "", "Search", CONFIG, cx)
}
