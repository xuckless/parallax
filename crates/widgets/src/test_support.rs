//! Test set-up shared by the widget tests: what an app does at start-up, with a fixed behaviour row so results do
//! not depend on the host.

use gpui::App;
use parallax_platform::{Target, behaviour::behaviour};

use crate::{Appearance, Theme};

/// `crate::init` plus the neutral light theme with Linux's behaviour row (48 px touch targets).
pub(crate) fn init_with_theme(cx: &mut App) {
    crate::init(cx);
    let row = behaviour(Some(Target::Linux)).expect("every target has a behaviour row");
    Theme::neutral(Appearance::Light, row).set(cx);
}
