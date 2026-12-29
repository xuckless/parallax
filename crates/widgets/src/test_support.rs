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
    // The design's sizes on every target, so a test's px are the ones the widgets were drawn at.
    let sizing = crate::Sizing::design(row);
    Theme::neutral_sized(Appearance::Light, row, &sizing).set(cx);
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

/// Draws the frames of the next `ms` milliseconds, 16 ms each: a spring moves by the frames it is drawn in, so one jump
/// of the clock does not finish it.
pub(crate) fn pass(cx: &mut VisualTestContext, ms: u64) {
    for _ in 0..ms.div_ceil(16) {
        cx.advance_clock(Duration::from_millis(16));
        cx.run_until_parked_with_frame();
        cx.update(|window, cx| window.draw(cx).clear(cx));
    }
}

/// One display frame 16 ms on, as a display would deliver it: (frames the window asked for after a draw, paint
/// animations painted at a present). An endless widget paints at presents and asks for no frame, so its view is not
/// rendered again; one under reduced motion does neither.
pub(crate) fn endless_frame(cx: &mut VisualTestContext) -> (usize, usize) {
    cx.advance_clock(Duration::from_millis(16));
    cx.update(|window, cx| window.draw(cx).clear(cx));
    let asked = cx.update(|window, cx| window.run_next_frame_callbacks(cx));
    let painted = cx.update(|window, cx| window.simulate_present(cx));
    (asked, painted)
}

/// A window 400 × 300 showing `build` in a 200 px wide box, the neutral theme set, motion reduced (so a value lands
/// at once) and accessibility on: the harness of the GNOME parity widgets' tests.
pub(crate) fn open_still(
    cx: &mut gpui::TestAppContext,
    build: impl Fn() -> gpui::AnyElement + 'static,
) -> VisualTestContext {
    use gpui::{ParentElement as _, Styled as _};
    struct Host(std::rc::Rc<dyn Fn() -> gpui::AnyElement>);
    impl gpui::Render for Host {
        fn render(
            &mut self,
            _: &mut gpui::Window,
            _: &mut gpui::Context<Self>,
        ) -> impl gpui::IntoElement {
            gpui::div().w(gpui::px(200.)).child((self.0)())
        }
    }
    cx.update(|cx| {
        init_with_theme(cx);
        cx.set_reduce_motion(true);
    });
    let build: std::rc::Rc<dyn Fn() -> gpui::AnyElement> = std::rc::Rc::new(build);
    let (_, mut cx) = cx.add_window_view(move |_, _| Host(build.clone()));
    cx.simulate_resize(gpui::size(gpui::px(400.), gpui::px(300.)));
    cx.simulate_a11y_activation();
    cx.update(|window, cx| window.draw(cx).clear(cx));
    cx
}

/// The last tree update's node with `role` and `label`.
pub(crate) fn a11y_node(
    cx: &mut VisualTestContext,
    role: gpui::accesskit::Role,
    label: &str,
) -> gpui::accesskit::Node {
    let update = cx.a11y_tree_updates().pop().expect("a tree update");
    update
        .nodes
        .into_iter()
        .map(|(_, node)| node)
        .find(|node| node.role() == role && node.label() == Some(label))
        .expect("a node with that role and label")
}
