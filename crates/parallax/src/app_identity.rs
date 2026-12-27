//! The app's identity on Windows, from the file `cargo parallax` puts beside the executable.

use gpui::App;

/// Tells Windows which app this is, so it shows the app's notifications: `app.id` and `app.name` of parallax.toml, from
/// `<bin>.app-identity` (crates/cli/src/desktop.rs writes it). Without the file, as after a plain `cargo run`, nothing is
/// set. An app that calls `App::set_app_identity` itself does so later and keeps its own, and one installed from an MSIX
/// has the package's, which GPUI leaves alone.
pub(crate) fn set_from_file(cx: &App) {
    let file = std::env::current_exe().map(|program| program.with_extension("app-identity"));
    let Ok(text) = file.and_then(std::fs::read_to_string) else {
        return;
    };
    if let Some((id, name)) = text.trim_end().split_once('\n') {
        cx.set_app_identity(id, name);
    }
}
