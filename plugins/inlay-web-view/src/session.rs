//! What a `web_session` is on the targets whose native code is Rust: the props that matter together, its page's links,
//! padding and folder.

use std::path::PathBuf;

use parallax::gpui::{Edges, SharedString};
use url::Url;

use crate::WebSessionProps;

/// The props that load another page.
pub const PAGE: u64 = WebSessionProps::URL | WebSessionProps::HTML;
/// The props that are the engine's settings.
pub const SETTINGS: u64 = WebSessionProps::USER_AGENT
    | WebSessionProps::JAVASCRIPT_ENABLED
    | WebSessionProps::DEVELOPER_TOOLS_ENABLED
    | WebSessionProps::SWIPE_NAVIGATION_ENABLED;

/// `url` as the engines take it: a file's path (`parallax_inlay::bundled_asset_address`) as a `file:` URL.
pub fn address(url: &str) -> String {
    Url::from_file_path(url).map_or_else(|()| url.to_owned(), String::from)
}

/// The page's word on which ways it can still scroll, as `ScrollableEdges`'s edges; kept where macOS's Swift has it too.
pub fn scrollable_edges_script() -> &'static str {
    let file = include_str!("../apple/ScrollableEdgesScript.swift");
    file.split("\"\"\"").nth(1).unwrap_or_default()
}

/// Whether the app takes links with `url`'s scheme.
pub fn external(schemes: &[SharedString], url: &str) -> bool {
    url.split_once(':').is_some_and(|(scheme, _)| {
        schemes
            .iter()
            .any(|external| external.eq_ignore_ascii_case(scheme))
    })
}

/// Neither engine has content insets, so the document gets them as padding. None leaves it its own.
pub fn inset(insets: Edges<f64>) -> String {
    let padding = match insets == Edges::default() {
        true => String::new(),
        false => [insets.top, insets.right, insets.bottom, insets.left]
            .map(|side| format!("{side}px"))
            .join(" "),
    };
    // A document that has just come may have no element yet.
    format!(
        "{{ const set = () => {{ const s = document.documentElement.style; s.padding = s.scrollPadding = '{padding}'; }}; document.documentElement ? set() : document.addEventListener('DOMContentLoaded', set, {{ once: true }}); }}"
    )
}

/// The app's folder in `base`, by its executable's name: where its cookies, storage and caches are kept.
pub fn folder(base: Option<PathBuf>) -> Option<PathBuf> {
    let app = std::env::current_exe().ok()?;
    Some(base?.join(app.file_stem()?))
}
