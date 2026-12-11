//! Windows and other targets: no native view in this demo, so the card says why.

use parallax::gpui::{App, Window};

use super::Native;

/// Why there is none, per target. To add a target: a row.
const WHY: [(bool, &str); 1] = [(
    cfg!(target_os = "windows"),
    "Windows: examples/native-view shows a swap chain and WebView2; not in this demo yet",
)];

pub fn make(_: &mut Window, _: &mut App) -> Result<Native, String> {
    let why = WHY
        .iter()
        .find(|row| row.0)
        .map_or("no native views on this target", |row| row.1);
    Err(why.into())
}
