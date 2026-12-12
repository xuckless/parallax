//! An `Icon` record's `path` (SVG path data in a 24 × 24 box): [`icon_path`] has Parallax's own icons as one, and
//! [`path_icon`] draws one with Parallax's icon stroker, for the kinds' fallbacks. The colour is the text colour around it.

use std::sync::Arc;

use parallax::gpui::{AnyElement, IntoElement, Pixels, SharedString, Styled as _, div};
use parallax::icons::{Icon, lookup, parse_path};

/// Parallax's icon `name` (Lucide's: "house") as an `Icon` record's `path`; empty, which draws nothing, for an unknown
/// name.
pub fn icon_path(name: &str) -> SharedString {
    lookup(name)
        .map(|icon| icon.paths.join(" ").into())
        .unwrap_or_default()
}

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
