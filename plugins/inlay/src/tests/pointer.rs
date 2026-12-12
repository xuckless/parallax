//! Presses over a view on Windows and Wayland, where the window hears them and the view's element passes on what the
//! policy grants (hear.rs). Around the view is a page that logs the presses it hears.

use parallax::gpui::{
    DragAxes, Modifiers, MouseButton, NativeViewPointerInput, TestAppContext, point, px,
};

use super::fake::*;

#[parallax::gpui::test]
fn a_press_goes_where_the_policy_says(cx: &mut TestAppContext) {
    let shared = NativeViewPointerInput::SharedWithPage {
        drags_kept_by_view: DragAxes::default(),
    };
    /// In a view at 0, pressed at 10, 10 and released outside it: it keeps what it was given until the release.
    const VIEW: [&str; 2] = ["down (10px, 10px)", "up (10px, 300px)"];
    // (policy, the view uses what it hears, the view hears the press, the page around it too)
    let rows = [
        (NativeViewPointerInput::PageOnly, false, false, true),
        (NativeViewPointerInput::PageOnly, true, false, true),
        (shared, false, true, true),
        (shared, true, true, false),
        (NativeViewPointerInput::ViewOnly, false, true, false),
        (NativeViewPointerInput::ViewOnly, true, true, false),
    ];
    for (policy, uses, view, page) in rows {
        let log = match uses {
            true => press::<USES_INPUT>(policy, cx),
            false => press::<CONTROL>(policy, cx),
        };
        let name = if uses { "uses1" } else { "control1" };
        let mut expected = Vec::new();
        if view {
            expected.push(format!("{name} {}", VIEW[0]));
        }
        if page {
            expected.push("page down".to_owned());
        }
        if view {
            expected.push(format!("{name} {}", VIEW[1]));
        }
        assert_eq!(log, expected, "{policy:?}, the view uses input: {uses}");
    }
}

fn press<const KIND: usize>(
    policy: NativeViewPointerInput,
    cx: &mut TestAppContext,
) -> Vec<String> {
    let (page, world, cx) = open::<KIND>(&[("a", VISIBLE)], cx);
    page.update(cx, |page, cx| {
        page.pointer_input = Some(policy);
        cx.notify();
    });
    cx.run_until_parked();
    world.take_log();
    let none = Modifiers::none();
    cx.simulate_mouse_down(point(px(10.), px(10.)), MouseButton::Left, none);
    cx.simulate_mouse_up(point(px(10.), px(300.)), MouseButton::Left, none);
    world.take_log()
}
