//! Test set-up shared by the widget tests: what an app does at start-up, with a fixed behaviour row so results do
//! not depend on the host.

use std::time::Duration;

use gpui::{App, VisualTestContext};
use parallax_platform::{Target, behaviour::behaviour};

use crate::{ActiveTheme as _, Appearance, Theme, ThemeStyles};

/// `crate::init` plus the neutral light theme with Linux's behaviour row (48 px touch targets).
pub(crate) fn init_with_theme(cx: &mut App) {
    crate::init(cx);
    let row = behaviour(Some(Target::Linux)).expect("every target has a behaviour row");
    Theme::neutral(Appearance::Light, row).set(cx);
}

/// Fills the theme's sheet with `sheet` and redraws the window: the theme-sheet contract rows
/// (docs/widgets-styling.md), after a widget harness drew with the neutral theme.
pub(crate) fn redraw_with_sheet(cx: &mut VisualTestContext, sheet: fn(ThemeStyles) -> ThemeStyles) {
    cx.update(|window, cx| {
        let mut theme = cx.theme().clone();
        theme.styles = sheet(theme.styles);
        theme.set(cx);
        window.draw(cx).clear(cx);
    });
}

/// One display frame 16 ms on, as a display would deliver it: (frames the window asked for after a draw, paint
/// animations painted at a present). An endless widget paints at presents and asks for no frame, so its view is not
/// rendered again; one under reduced motion does neither.
pub(crate) fn endless_frame(cx: &mut VisualTestContext) -> (usize, usize) {
    cx.executor().advance_clock(Duration::from_millis(16));
    cx.update(|window, cx| window.draw(cx).clear(cx));
    let asked = cx.update(|window, cx| window.simulate_next_frame(cx));
    let painted = cx.update(|window, cx| window.simulate_present(cx));
    (asked, painted)
}
