//! Finger drags in a field whose text overflows: they scroll the text (GPUI's scroll view, the platform's physics),
//! as `UITextView`, `EditText`, Flutter's `EditableText` and React Native's `TextInput` do; selection stays on long
//! press, double tap and handles; at the text's edge the drag goes on to the scroll view around the field.

use std::time::Duration;

use gpui::{
    Context, Entity, IntoElement, Pixels, Point, PointerDevice, Render, ScrollHandle,
    TestAppContext, TouchEvent, TouchId, TouchPhase, VisualTestContext, Window, div, point,
    prelude::*, px,
};
use parallax_ext::text_selection::{Selection, TextSelection};
use parallax_platform::{Target, behaviour::behaviour};

use super::TextField;

const LINES: &str = "one\ntwo\nthree\nfour\nfive\nsix\nseven\neight\nnine\nten";
const LONG: &str =
    "a single line long enough to run past the right edge of the field, twice at least over";

/// A tall scrolling page with the field near its top.
struct Page {
    field: Entity<TextField>,
    page: ScrollHandle,
}

impl Render for Page {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div()
            .id("page")
            .size_full()
            .overflow_y_scroll()
            .track_scroll(&self.page)
            .child(div().w(px(300.)).child(self.field.clone()))
            .child(div().h(px(3000.)))
    }
}

/// Opens a page holding a field on Android's row (Flutter's selection engine), with `text` and the caret at 0.
fn page<'a>(
    cx: &'a mut TestAppContext,
    multi_line: bool,
    text: &'static str,
) -> (Entity<TextField>, ScrollHandle, &'a mut VisualTestContext) {
    cx.update(crate::test_support::init_with_theme);
    let android = behaviour(Some(Target::Android)).expect("Android has a row");
    // Android's gesture feel (touch slop, clamping physics, flings), as the facade sets it at launch.
    cx.update(|cx| cx.set_gesture_tuning(android.gesture_tuning(None)));
    let (page, cx) = cx.add_window_view(|_, cx| Page {
        field: cx.new(|cx| {
            let field = TextField {
                selection_ui: TextSelection::for_behaviour(android),
                ..TextField::new("field", cx)
            };
            match multi_line {
                true => field.multi_line(1, Some(3), None),
                false => field,
            }
        }),
        page: ScrollHandle::new(),
    });
    cx.update(|window, _| window.activate_window());
    cx.run_until_parked();
    let (field, handle) = page.read_with(cx, |page, _| (page.field.clone(), page.page.clone()));
    cx.update(|window, cx| {
        field.update(cx, |field, cx| {
            field.set_text(text, window, cx);
            field.set_selection(Selection::collapsed(0), window, cx);
        })
    });
    frame(cx);
    (field, handle, cx)
}

/// Draws a frame (the test platform draws on demand).
fn frame(cx: &mut VisualTestContext) {
    cx.update(|window, _| window.refresh());
    cx.run_until_parked();
}

/// A finger down at `from`, moved to `to` in `steps` moves `ms` apart, then lifted.
fn drag(cx: &mut VisualTestContext, from: Point<Pixels>, to: Point<Pixels>, steps: usize, ms: u64) {
    let send = |cx: &mut VisualTestContext, phase, position| {
        cx.simulate_event(TouchEvent {
            id: TouchId(7),
            phase,
            position,
            predicted_position: None,
            force: None,
            device: PointerDevice::Touch,
            time_stamp: None,
        });
        cx.executor().advance_clock(Duration::from_millis(ms));
        cx.run_until_parked();
    };
    send(cx, TouchPhase::Started, from);
    for step in 1..=steps {
        send(
            cx,
            TouchPhase::Moved,
            from + (to - from) * (step as f32 / steps as f32),
        );
    }
    send(cx, TouchPhase::Ended, to);
}

/// The text's scroll offset, the page's, and the selection.
fn state(
    field: &Entity<TextField>,
    page: &ScrollHandle,
    cx: &mut VisualTestContext,
) -> (Point<Pixels>, Point<Pixels>, Selection) {
    let (text, selection) =
        field.read_with(cx, |field, _| (field.scroll.offset(), field.selection));
    (text, page.offset(), selection)
}

/// The field's text area on screen.
fn view(field: &Entity<TextField>, cx: &mut VisualTestContext) -> gpui::Bounds<Pixels> {
    field.read_with(cx, |field, _| field.last_bounds.expect("drawn"))
}

#[gpui::test]
fn a_vertical_drag_scrolls_overflowing_lines_not_the_selection(cx: &mut TestAppContext) {
    let (field, page, cx) = page(cx, true, LINES);
    let view = view(&field, cx);
    let from = point(view.center().x, view.bottom() - px(4.));
    drag(cx, from, from - point(px(0.), px(50.)), 10, 16);
    frame(cx);
    let (text, page_offset, selection) = state(&field, &page, cx);
    assert!(text.y < px(0.), "the lines scrolled: {text:?}");
    assert_eq!(page_offset.y, px(0.), "the page stayed");
    assert_eq!(
        selection,
        Selection::collapsed(0),
        "the drag selected nothing"
    );
}

#[gpui::test]
fn a_horizontal_drag_scrolls_an_overflowing_line(cx: &mut TestAppContext) {
    let (field, _, cx) = page(cx, false, LONG);
    let view = view(&field, cx);
    let from = point(view.right() - px(10.), view.center().y);
    drag(cx, from, from - point(px(120.), px(0.)), 10, 16);
    frame(cx);
    let (text, _, selection) = state(&field, &ScrollHandle::new(), cx);
    assert!(text.x < px(0.), "the line scrolled: {text:?}");
    assert_eq!(
        selection,
        Selection::collapsed(0),
        "the drag selected nothing"
    );
}

#[gpui::test]
fn a_long_press_still_selects_a_word(cx: &mut TestAppContext) {
    let (field, _, cx) = page(cx, true, LINES);
    let view = view(&field, cx);
    let at = point(view.left() + px(6.), view.top() + px(4.));
    cx.simulate_event(TouchEvent {
        id: TouchId(1),
        phase: TouchPhase::Started,
        position: at,
        predicted_position: None,
        force: None,
        device: PointerDevice::Touch,
        time_stamp: None,
    });
    cx.executor().advance_clock(Duration::from_millis(700));
    cx.run_until_parked();
    cx.simulate_event(TouchEvent {
        id: TouchId(1),
        phase: TouchPhase::Ended,
        position: at,
        predicted_position: None,
        force: None,
        device: PointerDevice::Touch,
        time_stamp: None,
    });
    cx.run_until_parked();
    let selection = field.read_with(cx, |field, _| field.selection);
    assert_eq!(
        selection,
        Selection { base: 0, extent: 3 },
        "\"one\" is selected"
    );
}

#[gpui::test]
fn at_the_edge_the_drag_goes_on_to_the_page(cx: &mut TestAppContext) {
    let (field, page, cx) = page(cx, true, LINES);
    // The text scrolled to its end first.
    field.read_with(cx, |field, _| {
        let max = field.scroll.max_offset();
        field.scroll.set_offset(point(px(0.), -max.y));
    });
    frame(cx);
    let view = view(&field, cx);
    let from = point(view.center().x, view.bottom() - px(4.));
    drag(cx, from, from - point(px(0.), px(60.)), 10, 16);
    frame(cx);
    let (_, page_offset, _) = state(&field, &page, cx);
    assert!(page_offset.y < px(0.), "the page scrolled: {page_offset:?}");
}

#[gpui::test]
fn a_fling_keeps_scrolling_after_the_finger_lifts(cx: &mut TestAppContext) {
    let (field, page, cx) = page(cx, true, LINES);
    let view = view(&field, cx);
    let from = point(view.center().x, view.bottom() - px(4.));
    drag(cx, from, from - point(px(0.), px(40.)), 4, 8);
    let (lifted, _, _) = state(&field, &page, cx);
    for _ in 0..30 {
        cx.executor().advance_clock(Duration::from_millis(16));
        frame(cx);
    }
    let (settled, _, _) = state(&field, &page, cx);
    assert!(
        settled.y < lifted.y,
        "the fling went on: {lifted:?} → {settled:?}"
    );
}
