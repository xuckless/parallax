//! gpui-kit's badge behaviour and Flutter's `Badge.count` cap as rows, the accessibility fold into the child, the
//! corner in both layout directions, and the styling contract.

use std::{cell::Cell, rc::Rc, time::Duration};

use gpui::{AnyElement, Context, Render, TestAppContext, VisualTestContext, px, size};

use super::*;
use crate::{
    Button,
    test_support::{init_with_theme, redraw_with_sheet},
};

type Build = Rc<dyn Fn() -> AnyElement>;

struct Host(Build);

impl Render for Host {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div().pl(px(100.)).pt(px(100.)).child((self.0)())
    }
}

fn harness(cx: &mut TestAppContext, build: impl Fn() -> AnyElement + 'static) -> VisualTestContext {
    cx.update(init_with_theme);
    let build: Build = Rc::new(build);
    let (_, mut cx) = cx.add_window_view(move |_, _| Host(build.clone()));
    cx.simulate_resize(size(px(400.), px(300.)));
    cx.simulate_a11y_activation();
    settle(&mut cx);
    cx
}

fn settle(cx: &mut VisualTestContext) {
    for _ in 0..30 {
        cx.advance_clock(Duration::from_millis(16));
        cx.update(|window, cx| window.draw(cx).clear(cx));
    }
}

fn inbox(content: BadgeContent) -> Badge<Button> {
    Badge::new(
        "inbox-badge",
        content,
        Button::new("inbox")
            .accessibility_label("Inbox")
            .debug_selector(|| "inbox".into())
            .child("Inbox"),
    )
}

/// What a badge shows: gpui-kit hides a zero count and caps at `max` as "{max}+" (Flutter's `maxCount`):
/// (name, content, max, shown, text).
#[test]
fn badge_text_follows_gpui_kit() {
    let rows = [
        ("zero hides", BadgeContent::Count(0), 99, false, None),
        ("a count", BadgeContent::Count(5), 99, true, Some("5")),
        (
            "over the cap",
            BadgeContent::Count(100),
            99,
            true,
            Some("99+"),
        ),
        ("a lower cap", BadgeContent::Count(10), 9, true, Some("9+")),
        ("a dot has no text", BadgeContent::Dot, 99, true, None),
        (
            "text",
            BadgeContent::Text("New".into()),
            99,
            true,
            Some("New"),
        ),
    ];
    for (name, content, max, shown, text) in rows {
        let (visible, found) = badge_text(&content, max);
        assert_eq!(visible, shown, "{name}");
        assert_eq!(found.as_deref(), text, "{name}");
    }
}

/// The badge folds into its child's description; its own shape is no node: (name, content, label, description).
#[gpui::test]
fn the_badge_describes_its_child(cx: &mut TestAppContext) {
    let rows = [
        ("a count", BadgeContent::Count(3), None, Some("3")),
        (
            "an app label",
            BadgeContent::Count(3),
            Some("3 unread"),
            Some("3 unread"),
        ),
        (
            "a zero count says nothing",
            BadgeContent::Count(0),
            Some("0 unread"),
            None,
        ),
        (
            "a dot without a label says nothing",
            BadgeContent::Dot,
            None,
            None,
        ),
        (
            "a dot with one",
            BadgeContent::Dot,
            Some("New mail"),
            Some("New mail"),
        ),
    ];
    for (name, content, label, description) in rows {
        let cx = &mut harness(cx, move || {
            inbox(content.clone())
                .when_some(label, |badge, label| badge.accessibility_label(label))
                .into_any_element()
        });
        let nodes = cx.a11y_tree_updates().pop().expect("a tree update").nodes;
        let (_, button) = nodes
            .iter()
            .find(|(_, node)| node.label() == Some("Inbox"))
            .expect("the child");
        assert_eq!(button.description(), description, "{name}");
        assert_eq!(nodes.len(), 2, "{name}: only the window and the child");
    }
}

/// gpui-kit anchors the badge with logical insets: the top end corner is the right in left to right, the left in
/// right to left; a count's centre sits on the corner. (name, corner, rtl, badge centre on the child's (right, top))
#[gpui::test]
fn the_corner_follows_the_layout_direction(cx: &mut TestAppContext) {
    let rows = [
        (
            "top end, left to right",
            BadgeCorner::TopEnd,
            false,
            (true, true),
        ),
        (
            "top end, right to left",
            BadgeCorner::TopEnd,
            true,
            (false, true),
        ),
        (
            "bottom start, left to right",
            BadgeCorner::BottomStart,
            false,
            (false, false),
        ),
        (
            "bottom start, right to left",
            BadgeCorner::BottomStart,
            true,
            (true, false),
        ),
    ];
    for (name, corner, rtl, (right, top)) in rows {
        let cx = &mut harness(cx, move || {
            inbox(BadgeContent::Count(4))
                .corner(corner)
                .into_any_element()
        });
        cx.update(|_, cx| {
            let direction = if rtl {
                LayoutDirection::Rtl
            } else {
                LayoutDirection::Ltr
            };
            direction.set_global(cx);
        });
        settle(cx);
        let child = cx.debug_bounds("inbox").expect("the child");
        let badge = cx.debug_bounds("badge").expect("the badge").center();
        let x = if right { child.right() } else { child.left() };
        let y = if top { child.top() } else { child.bottom() };
        assert!(
            (badge.x - x).abs() < px(1.) && (badge.y - y).abs() < px(1.),
            "{name}: {badge:?}"
        );
        cx.update(|_, cx| LayoutDirection::Ltr.set_global(cx));
    }
}

/// The styling contract: (a) root style, (b) badge and label part styles, (d) a longer fade-in override is still
/// running when the default one has ended. The badge sets no state of its own, so (c) has no row.
#[gpui::test]
fn root_part_and_motion_overrides_take_effect(cx: &mut TestAppContext) {
    let cx = &mut harness(cx, || {
        div()
            .debug_selector(|| "wrapper".into())
            .child(
                inbox(BadgeContent::Count(7))
                    .p(px(6.))
                    .part(BadgePart::Badge, |s| s.min_w(px(30.))),
            )
            .into_any_element()
    });
    let wrapper = cx.debug_bounds("wrapper").expect("the box");
    let child = cx.debug_bounds("inbox").expect("the child");
    assert_eq!(child.left() - wrapper.left(), px(6.), "root style");
    assert_eq!(
        cx.debug_bounds("badge").expect("badge").size.width,
        px(30.),
        "part style"
    );

    for (long, moving) in [(false, false), (true, true)] {
        let count = Rc::new(Cell::new(0));
        let cx = &mut harness(cx, {
            let count = count.clone();
            move || {
                inbox(BadgeContent::Count(count.get()))
                    .motion(move |m| match long {
                        true => m.show(parallax_motion::Timing::new(
                            Duration::from_secs(10),
                            parallax_motion::Curves::LINEAR,
                        )),
                        false => m,
                    })
                    .into_any_element()
            }
        });
        count.set(2);
        cx.update(|window, cx| window.draw(cx).clear(cx));
        cx.advance_clock(Duration::from_millis(300));
        cx.update(|window, cx| window.draw(cx).clear(cx));
        cx.update(|window, cx| window.run_next_frame_callbacks(cx));
        cx.update(|window, cx| window.draw(cx).clear(cx));
        let frames = cx.update(|window, cx| window.run_next_frame_callbacks(cx));
        assert_eq!(frames > 0, moving, "long fade {long}");
    }
}

/// The theme sheet (docs/widgets-styling.md): a row in `theme.styles.badge` takes effect, and the app's own row beats
/// it. (name, the app's row, badge width)
#[gpui::test]
fn a_theme_sheet_row_takes_effect_and_an_app_row_beats_it(cx: &mut TestAppContext) {
    let rows: [(&str, bool, f32); 2] = [
        ("the sheet's row", false, 30.),
        ("the app's row beats it", true, 40.),
    ];
    for (name, own, width) in rows {
        let cx = &mut harness(cx, move || {
            inbox(BadgeContent::Count(7))
                .when(own, |badge| {
                    badge.part(BadgePart::Badge, |s| s.min_w(px(40.)))
                })
                .into_any_element()
        });
        redraw_with_sheet(cx, |s| crate::ThemeStyles {
            badge: s.badge.part(BadgePart::Badge, |s| s.min_w(px(30.))),
            ..s
        });
        assert_eq!(
            cx.debug_bounds("badge").expect("badge").size.width,
            px(width),
            "{name}"
        );
    }
}
