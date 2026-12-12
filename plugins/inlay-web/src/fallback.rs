//! The kinds drawn by Parallax, where the target has no OS view for them. Empty until their lane lands.

use parallax::gpui::{AnyElement, App, Empty, IntoElement, Window};
use parallax_inlay::Emit;

use crate::{WebView, WebViewEvent};

pub fn web_view(_: &WebView, _: Emit<WebViewEvent>, _: &mut Window, _: &mut App) -> AnyElement {
    Empty.into_any_element()
}
