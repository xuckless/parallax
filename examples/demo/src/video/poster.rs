//! Linux, Windows and other targets: no player, so every video shows its poster with a play glyph (mod.rs).
//! Windows could play through Media Foundation into a composition swap chain or WebView2's `<video>`
//! (examples/native-view's windows.rs); not built yet.

use std::path::PathBuf;

use parallax::gpui::{App, NativeView, Window};

use super::{Error, Progress, Want};

/// Never made here; the type keeps mod.rs's `State::Native` one shape on every target.
pub enum Native {}

impl Native {
    pub fn new(_: Want, _: bool, _: &mut Window, _: &mut App) -> Result<Native, Error> {
        Err(Error::Unsupported("Linux and Windows show the poster"))
    }

    pub fn view(&self) -> &NativeView {
        match *self {}
    }

    pub fn play(&self, _: bool) {
        match *self {}
    }

    pub fn set_muted(&self, _: bool) {
        match *self {}
    }

    pub fn progress(&self) -> Progress {
        match *self {}
    }
}

/// `assets/` next to the binary (`cargo parallax run|build linux|windows` copies it there), if it is.
pub fn asset_root() -> Option<PathBuf> {
    let root = std::env::current_exe().ok()?.parent()?.join("assets");
    root.is_dir().then_some(root)
}
