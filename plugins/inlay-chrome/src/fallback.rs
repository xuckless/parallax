//! The chrome drawn by Parallax's own widgets, where the target has no OS view for it (docs/inlay.md): the tab bar
//! and toolbar of the widgets, a floating action button. One function per kind, called from the generated
//! `InlayViewKind::parallax_fallback`. The widgets are controlled: an event is the person's request, which the
//! app may refuse.
//!
//! Ids: a fallback has no id. It is laid out inside its inlay's element, so every id below sits in that element's
//! path and two inlays never collide. To add a kind: a file here, its `mod` and `use` lines.
//!
//! No glass: the widgets draw the theme's own bar material. `AboveGpuiContent` only matters where the OS samples
//! what is beneath the view, and GPUI paints it below elsewhere.

mod floating_action_button;
mod tab_bar;
mod toolbar;

pub(crate) use floating_action_button::floating_action_button;
pub(crate) use tab_bar::tab_bar;
pub(crate) use toolbar::toolbar;
