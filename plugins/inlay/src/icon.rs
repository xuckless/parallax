//! Draws an `Icon` record's `path` (SVG path data in a 24 × 24 box) with Parallax's icon stroker, for the kinds'
//! fallbacks. The colour is the text colour around it.

use std::sync::Arc;

use parallax::gpui::{AnyElement, IntoElement, Pixels, Styled as _, div};
use parallax::icons::{Icon, parse_path};

/// `path` stroked `size` wide; nothing (and a warning) when it does not parse.
pub fn path_icon(path: &str, size: Pixels) -> AnyElement {
    match parse_path(path) {
        Ok(segments) => Icon::paths(Arc::from(vec![segments]))
            .size(size)
            .into_any_element(),
        Err(error) => {
            log::warn!("inlay: icon path does not parse: {error}");
            div().size(size).into_any_element()
        }
    }
}
