//! Flutter's page snap, the drag and dot maths and the keys as rows; the carousel driven by keys and a mouse drag;
//! its nodes; the dots; and the styling contract's rows.

use std::{cell::RefCell, rc::Rc};

use gpui::{
    AppContext as _, Modifiers, MouseButton, TestAppContext, VisualTestContext,
    accesskit::Role as A11yRole, point, px, size,
};

use super::*;
use crate::test_support::{init_with_theme, redraw_with_sheet};

/// `_getTargetPixels` in pages, kept within a page of where the drag began. (name, position, velocity, from, page)
#[test]
fn a_release_snaps_to_the_page_flutter_picks() {
    let rows = [
        ("slow, under half: back", 1.3, 0., 1., 1),
        ("slow, past half: on", 1.6, 0., 1., 2),
        ("a fling on from a small move", 1.1, 5., 1., 2),
        ("a fling back from a small move", 0.9, -5., 1., 0),
        ("under the tolerance: rounds", 1.4, 0.05, 1., 1),
        ("no long swipes", 2.4, 5., 1., 2),
        ("not past the last page", 3.8, 5., 4., 4),
        ("not before the first", 0.1, -5., 0., 0),
    ];
    for (name, position, velocity, from, page) in rows {
        assert_eq!(
            target_page(position, velocity, 0.1, from, 5),
            page,
            "{name}"
        );
    }
}

/// (name, from, dx, rtl, position)
#[test]
fn a_drag_moves_against_the_finger() {
    let rows = [
        ("left drag: on", 1., -50., false, 1.5),
        ("right drag: back", 1., 50., false, 0.5),
        ("right to left mirrors", 1., 50., true, 1.5),
        ("stops at the first page", 0., 80., false, 0.),
        ("stops at the last page", 4., -80., false, 4.),
    ];
    for (name, from, dx, rtl, position) in rows {
        assert_eq!(dragged(from, px(dx), px(100.), rtl, 5), position, "{name}");
    }
    assert_eq!(
        dragged(1., px(-50.), px(0.), false, 5),
        1.,
        "unmeasured: no move"
    );
}

/// (name, dot, position, weight) and (name, key, page, rtl, next)
#[test]
fn dots_weigh_by_distance_and_keys_move_a_page() {
    let dots = [
        ("on its page", 2, 2., 1.),
        ("half a page off", 2, 1.5, 0.5),
        ("a page off", 2, 1., 0.),
        ("further off", 2, 0., 0.),
    ];
    for (name, ix, position, weight) in dots {
        assert_eq!(dot_weight(ix, position), weight, "{name}");
    }
    let keys = [
        ("right", "right", 1, false, Some(2)),
        ("left", "left", 1, false, Some(0)),
        ("right in rtl goes back", "right", 1, true, Some(0)),
        ("left at the start stays", "left", 0, false, Some(0)),
        ("right at the end stays", "right", 4, false, Some(4)),
        ("home", "home", 3, false, Some(0)),
        ("end", "end", 1, false, Some(4)),
        ("another key", "up", 1, false, None),
    ];
    for (name, key, page, rtl, next) in keys {
        assert_eq!(key_page(key, page, 5, rtl), next, "{name}");
    }
}

struct Host {
    state: Entity<CarouselState>,
}

impl gpui::Render for Host {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div()
            .w(px(200.))
            .flex()
            .flex_col()
            .child(
                Carousel::new("photos", &self.state)
                    .accessibility_label("Photos")
                    .h(px(100.))
                    .children((0..3).map(|ix| {
                        div()
                            .debug_selector(move || format!("photo-{ix}"))
                            .size_full()
                            .child(format!("Photo {ix}"))
                    })),
            )
            .child(CarouselDots::new(&self.state))
    }
}

/// A carousel of three pages; `start` is asked for with `scroll_to` before the first render.
fn harness(
    cx: &mut TestAppContext,
    start: usize,
) -> (
    VisualTestContext,
    Entity<CarouselState>,
    Rc<RefCell<Vec<usize>>>,
) {
    cx.update(|cx| {
        init_with_theme(cx);
        cx.set_reduce_motion(true);
    });
    let seen = Rc::new(RefCell::new(Vec::new()));
    let slot: Rc<RefCell<Option<Entity<CarouselState>>>> = Rc::default();
    let (_, mut cx) = cx.add_window_view({
        let (seen, slot) = (seen.clone(), slot.clone());
        move |_, cx| {
            let state = cx.new(CarouselState::new);
            state.update(cx, |s, cx| {
                s.scroll_to(start, parallax_motion::Spring::default(), cx)
            });
            cx.subscribe(&state, move |_, _, event: &CarouselEvent, _| {
                let CarouselEvent::PageChanged(page) = event;
                seen.borrow_mut().push(*page);
            })
            .detach();
            slot.replace(Some(state.clone()));
            Host { state }
        }
    });
    cx.simulate_resize(size(px(400.), px(300.)));
    cx.simulate_a11y_activation();
    cx.update(|window, cx| window.draw(cx).clear(cx));
    cx.update(|window, cx| window.draw(cx).clear(cx));
    let state = slot.borrow().clone().expect("the state");
    (cx, state, seen)
}

fn draw(cx: &mut VisualTestContext) {
    cx.update(|window, cx| window.draw(cx).clear(cx));
}

/// Keys and a mouse drag past half a page move a page and report it; the pages lay out side by side.
#[gpui::test]
fn keys_and_drags_move_a_page(cx: &mut TestAppContext) {
    let (ref mut cx, state, seen) = harness(cx, 0);
    let viewport = cx.debug_bounds("carousel").expect("carousel");
    assert_eq!(viewport.size.width, px(200.));
    cx.simulate_click(viewport.center(), Modifiers::default());
    draw(cx);
    crate::button::tests::press(cx, "right");
    assert_eq!(state.read_with(cx, |s, _| s.page()), 1, "right");
    draw(cx);
    let page = cx.debug_bounds("carousel-page-1").expect("page 1");
    assert_eq!(page.left(), viewport.left(), "page 1 in view");
    crate::button::tests::press(cx, "end");
    crate::button::tests::press(cx, "home");

    let at = viewport.center();
    cx.simulate_mouse_down(at, MouseButton::Left, Modifiers::default());
    cx.simulate_mouse_move(
        point(at.x - px(130.), at.y),
        MouseButton::Left,
        Modifiers::default(),
    );
    cx.advance_clock(std::time::Duration::from_millis(200));
    cx.simulate_mouse_move(
        point(at.x - px(130.), at.y),
        MouseButton::Left,
        Modifiers::default(),
    );
    cx.simulate_mouse_up(
        point(at.x - px(130.), at.y),
        MouseButton::Left,
        Modifiers::default(),
    );
    draw(cx);
    assert_eq!(state.read_with(cx, |s, _| s.page()), 1, "dragged past half");
    assert_eq!(seen.borrow().as_slice(), &[1, 2, 0, 1]);
}

/// A group named by the label; each page a group "Page N of M", the hidden ones out of the tree at rest; the dots
/// mark the page.
#[gpui::test]
fn pages_are_named_and_dots_mark_the_page(cx: &mut TestAppContext) {
    let (ref mut cx, _, _) = harness(cx, 0);
    let update = cx.a11y_tree_updates().pop().expect("a tree update");
    let hidden = |label: &str| {
        update
            .nodes
            .iter()
            .find(|(_, n)| n.role() == A11yRole::Group && n.label() == Some(label))
            .map(|(_, n)| n.is_hidden())
    };
    assert_eq!(hidden("Photos"), Some(false), "the carousel");
    assert_eq!(hidden("Page 1 of 3"), Some(false), "the shown page");
    assert_ne!(hidden("Page 2 of 3"), Some(false), "a hidden page");
    let (on, off) = (
        cx.debug_bounds("carousel-dot-0").expect("dot 0"),
        cx.debug_bounds("carousel-dot-1").expect("dot 1"),
    );
    assert_eq!((on.size.width, off.size.width), (px(8.), px(6.)));
}

/// The styling contract: (b) a part over every page, (e) a theme sheet row with the app's dot row beating it.
#[gpui::test]
fn part_and_sheet_styles_take_effect(cx: &mut TestAppContext) {
    let (ref mut cx, _, _) = harness(cx, 0);
    redraw_with_sheet(cx, |s| crate::ThemeStyles {
        carousel: s
            .carousel
            .part(CarouselPart::Dot, |s| s.size(px(12.)))
            .part_state(CarouselPart::Dot, State::Selected, |s| s.size(px(14.))),
        ..s
    });
    assert_eq!(
        cx.debug_bounds("carousel-dot-0").map(|b| b.size.width),
        Some(px(14.)),
        "selected"
    );
    assert_eq!(
        cx.debug_bounds("carousel-dot-1").map(|b| b.size.width),
        Some(px(12.)),
        "rest"
    );
}

/// A page asked for before the first render is kept; one past the pages is clamped by the render, which reports it
/// (the ask itself came before the app subscribed). (name, asked, page, reported)
#[gpui::test]
fn a_page_asked_before_the_first_render_is_kept(cx: &mut TestAppContext) {
    let rows: [(&str, usize, usize, &[usize]); 2] = [
        ("among the pages", 2, 2, &[]),
        ("past the pages", 5, 2, &[2]),
    ];
    for (name, asked, page, reported) in rows {
        let (ref mut cx, state, seen) = harness(cx, asked);
        assert_eq!(state.read_with(cx, |s, _| s.page()), page, "{name}");
        assert_eq!(seen.borrow().as_slice(), reported, "{name}");
    }
}

/// Pages out of view at rest are not built (PageView's `cacheExtent` 0): no content, so no tab stops.
#[gpui::test]
fn pages_out_of_view_at_rest_are_not_built(cx: &mut TestAppContext) {
    let (ref mut cx, _, _) = harness(cx, 0);
    assert!(cx.debug_bounds("photo-0").is_some(), "the shown page");
    assert!(cx.debug_bounds("photo-1").is_none(), "a page out of view");
    assert!(
        cx.debug_bounds("carousel-page-1").is_some(),
        "its box keeps the layout"
    );
}

/// A held mouse drags only past the slop, so a click on a page stays a click. (name, travel, held)
#[gpui::test]
fn a_mouse_drags_only_past_the_slop(cx: &mut TestAppContext) {
    let rows = [("under the slop", px(1.), false), ("past it", px(3.), true)];
    for (name, travel, held) in rows {
        let (ref mut cx, state, seen) = harness(cx, 0);
        let at = cx.debug_bounds("carousel").expect("carousel").center();
        cx.simulate_mouse_down(at, MouseButton::Left, Modifiers::default());
        cx.simulate_mouse_move(
            point(at.x - travel, at.y),
            MouseButton::Left,
            Modifiers::default(),
        );
        let drag = state.read_with(cx, |s, _| s.drag);
        assert_eq!(matches!(drag, Drag::Held { .. }), held, "{name}: {drag:?}");
        cx.simulate_mouse_up(
            point(at.x - travel, at.y),
            MouseButton::Left,
            Modifiers::default(),
        );
        assert_eq!(state.read_with(cx, |s, _| s.drag), Drag::Idle, "{name}");
        assert!(seen.borrow().is_empty(), "{name}: no page change");
    }
}
