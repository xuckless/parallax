//! What a `web_session` is on the targets whose native code is Rust: its events, the props that matter together, its
//! commands.

use std::path::PathBuf;

use parallax::gpui::{Edges, SharedString};
use parallax_inlay::value::{Reader, Value};

use crate::WebScript;

/// `web_session`'s events, in the spec's order.
pub mod say {
    pub const STATE: u16 = 0;
    pub const PROGRESS: u16 = 1;
    pub const MESSAGE: u16 = 2;
    pub const OPENED: u16 = 3;
    pub const EVALUATED: u16 = 4;
    pub const FAILED: u16 = 5;
}

/// The bits of `web_session`'s props that load another page: `url`, `html`.
pub const PAGE: u64 = 0b11;
/// `user_agent`, `javascript`, `inspectable`, `swipe_navigation`.
pub const SETTINGS: u64 = 0b101_1100;
pub const SCRIPTS: u64 = 1 << 7;

/// `web_session`'s commands, in the spec's order.
pub enum Command {
    Load(SharedString),
    Back,
    Forward,
    Reload,
    Stop,
    Evaluate(WebScript),
}

impl Command {
    pub fn take(index: u16, from: &mut Reader) -> Option<Self> {
        Some(match index {
            0 => Self::Load(Value::take(from)?),
            1 => Self::Back,
            2 => Self::Forward,
            3 => Self::Reload,
            4 => Self::Stop,
            5 => Self::Evaluate(Value::take(from)?),
            _ => return None,
        })
    }
}

/// The page's word on which ways it can still scroll, as `ScrollRoom`'s edges; kept where macOS's Swift has it too.
pub fn scroll_room_script() -> &'static str {
    let file = include_str!("../apple/ScrollRoomScript.swift");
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
