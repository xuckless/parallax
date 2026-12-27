//! gpui-base's time field tests, one per source test (named after it), then the date segments, React Aria's
//! PageUp/PageDown/Home/End rows, and the widget on the test platform: keys, typing, presses, spin button semantics.

use std::{cell::RefCell, collections::HashMap, rc::Rc};

use gpui::{
    Context, Entity, IntoElement, Modifiers, Render, Subscription, TestAppContext,
    VisualTestContext, Window,
    accesskit::{Action as A11yAction, Node, NodeId, Role as A11yRole},
    div, px,
};
use jiff::civil::date;

use super::*;
use crate::{
    DateField, DateFieldEvent, DateFieldState,
    test_support::{init_with_theme, redraw_with_sheet},
};

fn hms(h: i8, m: i8, s: i8) -> Time {
    Time::new(h, m, s, 0).expect("a valid time")
}

fn editor(precision: TimePrecision, hour_cycle: HourCycle) -> SegmentEditor {
    let mut editor = SegmentEditor::new();
    editor.set_precision(precision);
    editor.set_hour_cycle(hour_cycle);
    editor
}

fn type_keys(editor: &mut SegmentEditor, keys: &str) {
    for ch in keys.chars() {
        match ch {
            'a' => editor.input_period(false),
            'p' => editor.input_period(true),
            _ => editor.input_digit(ch.to_digit(10).expect("a digit")),
        };
    }
}

#[test]
fn typing_fills_segments_and_advances() {
    let mut editor = editor(TimePrecision::Second, HourCycle::H23);
    type_keys(&mut editor, "093015");
    assert_eq!(editor.time(), hms(9, 30, 15));
    // The last segment stays selected once it is complete.
    assert_eq!(editor.segment, Segment::Second);
}

#[test]
fn a_digit_that_cannot_start_two_digits_completes_the_segment() {
    let mut editor = editor(TimePrecision::Minute, HourCycle::H23);
    type_keys(&mut editor, "7");
    assert_eq!(editor.time(), hms(7, 0, 0));
    assert_eq!(editor.segment, Segment::Minute);
    type_keys(&mut editor, "8");
    assert_eq!(editor.time(), hms(7, 8, 0));
}

#[test]
fn an_out_of_range_pair_restarts_from_the_second_digit() {
    let mut editor = editor(TimePrecision::Minute, HourCycle::H23);
    // 2 then 5 cannot form 25 hours, so 5 starts a new entry and completes it.
    type_keys(&mut editor, "25");
    assert_eq!(editor.time(), hms(5, 0, 0));
    assert_eq!(editor.segment, Segment::Minute);
}

#[test]
fn stepping_wraps_without_carry() {
    let mut editor = editor(TimePrecision::Minute, HourCycle::H23);
    editor.set_time(hms(23, 59, 0));
    editor.step(1);
    assert_eq!(editor.time(), hms(0, 59, 0));
    editor.select_segment(Segment::Minute);
    editor.step(1);
    assert_eq!(editor.time(), hms(0, 0, 0));
    editor.step(-1);
    assert_eq!(editor.time(), hms(0, 59, 0));
}

#[test]
fn segment_movement_stops_at_the_ends() {
    let mut editor = editor(TimePrecision::Minute, HourCycle::H23);
    assert!(!editor.move_segment(-1));
    assert!(editor.move_segment(1));
    assert!(!editor.move_segment(1));
    assert!(!editor.select_segment(Segment::Second));
    assert!(!editor.select_segment(Segment::Period));
}

#[test]
fn precision_truncates_seconds() {
    let mut editor = editor(TimePrecision::Second, HourCycle::H23);
    editor.set_time(hms(9, 30, 15));
    editor.select_segment(Segment::Second);
    editor.set_precision(TimePrecision::Minute);
    assert_eq!(editor.time(), hms(9, 30, 0));
    assert_eq!(editor.segment, Segment::Hour);
}

#[test]
fn clearing_resets_only_the_selected_segment() {
    let mut editor = editor(TimePrecision::Minute, HourCycle::H23);
    editor.set_time(hms(9, 30, 0));
    editor.select_segment(Segment::Minute);
    assert!(editor.clear_segment());
    assert_eq!(editor.time(), hms(9, 0, 0));
}

#[test]
fn twelve_hour_labels_map_midnight_and_noon_to_twelve() {
    let mut editor = editor(TimePrecision::Minute, HourCycle::H12);
    for (hour, label, period) in [
        (0, "12", "AM"),
        (9, "09", "AM"),
        (12, "12", "PM"),
        (23, "11", "PM"),
    ] {
        editor.set_time(hms(hour, 0, 0));
        assert_eq!(editor.label(Segment::Hour, &english_segment_label), label);
        assert_eq!(
            editor.label(Segment::Period, &english_segment_label),
            period
        );
    }
}

#[test]
fn twelve_hour_typing_keeps_the_period_until_it_is_typed() {
    let mut editor = editor(TimePrecision::Minute, HourCycle::H12);
    // "1" may start 10–12, so it waits; "2" makes 12, which is midnight in AM.
    type_keys(&mut editor, "12");
    assert_eq!(editor.time(), hms(0, 0, 0));
    type_keys(&mut editor, "30p");
    assert_eq!(editor.time(), hms(12, 30, 0));
    assert_eq!(editor.segment, Segment::Period);
    editor.select_segment(Segment::Hour);
    type_keys(&mut editor, "9");
    assert_eq!(editor.time(), hms(21, 30, 0));
    // "00" is not an hour on a 12-hour clock.
    editor.select_segment(Segment::Hour);
    type_keys(&mut editor, "00");
    assert_eq!(editor.segment, Segment::Hour);
}

#[test]
fn twelve_hour_stepping_wraps_within_the_period() {
    let mut editor = editor(TimePrecision::Minute, HourCycle::H12);
    editor.set_time(hms(11, 0, 0));
    editor.step(1);
    assert_eq!(editor.time(), hms(0, 0, 0), "11 AM steps to 12 AM");
    editor.select_segment(Segment::Period);
    editor.step(1);
    assert_eq!(editor.time(), hms(12, 0, 0));
    editor.step(1);
    assert_eq!(editor.time(), hms(0, 0, 0));
    assert!(!editor.input_digit(1), "digits do not edit the period");
}

/// React Aria's spin button keys: (name, cycle, time, segment, key, time after).
#[test]
fn page_home_and_end_follow_react_aria() {
    use HourCycle::{H12, H23};
    let rows = [
        (
            "pageup: hours by 2",
            H23,
            hms(9, 0, 0),
            Segment::Hour,
            SegmentKey::Page(1),
            hms(11, 0, 0),
        ),
        (
            "pagedown: minutes by 15, wrapping",
            H23,
            hms(9, 10, 0),
            Segment::Minute,
            SegmentKey::Page(-1),
            hms(9, 55, 0),
        ),
        (
            "home: minute 0",
            H23,
            hms(9, 40, 0),
            Segment::Minute,
            SegmentKey::ToMin,
            hms(9, 0, 0),
        ),
        (
            "end: hour 23",
            H23,
            hms(9, 0, 0),
            Segment::Hour,
            SegmentKey::ToMax,
            hms(23, 0, 0),
        ),
        (
            "home on a 12-hour clock: 12",
            H12,
            hms(15, 0, 0),
            Segment::Hour,
            SegmentKey::ToMin,
            hms(12, 0, 0),
        ),
        (
            "end on a 12-hour clock: 11",
            H12,
            hms(3, 0, 0),
            Segment::Hour,
            SegmentKey::ToMax,
            hms(11, 0, 0),
        ),
    ];
    for (name, cycle, time, segment, key, after) in rows {
        let mut editor = editor(TimePrecision::Minute, cycle);
        editor.set_time(time);
        editor.select_segment(segment);
        match key {
            SegmentKey::Page(d) => editor.page(d),
            SegmentKey::ToMin => editor.jump_to_edge(false),
            SegmentKey::ToMax => editor.jump_to_edge(true),
            _ => unreachable!("only page and edge rows"),
        };
        assert_eq!(editor.time(), after, "{name}");
    }
}

fn date_editor(order: DateOrder) -> SegmentEditor {
    SegmentEditor::for_date(order, date(2026, 12, 2))
}

/// Typed dates, by order: (name, order, keys, the date once complete, the segment left selected).
#[test]
fn typing_fills_date_segments() {
    let rows = [
        (
            "year first",
            DateOrder::Ymd,
            "20261224",
            Some(date(2026, 12, 24)),
            Segment::Day,
        ),
        (
            "day first",
            DateOrder::Dmy,
            "24122026",
            Some(date(2026, 12, 24)),
            Segment::Year,
        ),
        (
            "month first",
            DateOrder::Mdy,
            "12242026",
            Some(date(2026, 12, 24)),
            Segment::Year,
        ),
        (
            "a month digit over 1 completes it",
            DateOrder::Mdy,
            "3",
            None,
            Segment::Day,
        ),
        (
            "a leading zero waits",
            DateOrder::Mdy,
            "09",
            None,
            Segment::Day,
        ),
        (
            "incomplete: no date",
            DateOrder::Ymd,
            "2026",
            None,
            Segment::Month,
        ),
    ];
    for (name, order, keys, date_after, segment) in rows {
        let mut editor = date_editor(order);
        type_keys(&mut editor, keys);
        assert_eq!(editor.date(), date_after, "{name}");
        assert_eq!(editor.segment, segment, "{name}");
    }
}

/// The day is kept inside its month only once an entry is committed (React Aria constrains on commit), never while
/// a segment is half-typed: (name, order, keys, (year, month, day) after). Keys: digits type, `<` / `>` move,
/// `B` is Backspace.
#[test]
fn days_are_constrained_on_commit() {
    let rows = [
        (
            "typing 2024 over 29 February keeps the 29th",
            DateOrder::Ymd,
            ">0229<<2024",
            (Some(2024), Some(2), Some(29)),
        ),
        (
            "2000 is a leap year",
            DateOrder::Dmy,
            "29022000",
            (Some(2000), Some(2), Some(29)),
        ),
        (
            "a committed non-leap year takes the 28th",
            DateOrder::Dmy,
            "29022026",
            (Some(2026), Some(2), Some(28)),
        ),
        (
            "a half-typed year keeps the 29th",
            DateOrder::Dmy,
            "2902202",
            (Some(202), Some(2), Some(29)),
        ),
        (
            "moving off a half-typed year commits it",
            DateOrder::Dmy,
            "2902202<",
            (Some(202), Some(2), Some(28)),
        ),
        (
            "31 into a 30-day month once the month completes",
            DateOrder::Dmy,
            "314",
            (None, Some(4), Some(30)),
        ),
        (
            "a half-typed month keeps the 31st",
            DateOrder::Dmy,
            "311",
            (None, Some(1), Some(31)),
        ),
        (
            "the completed month 11 takes the 30th",
            DateOrder::Dmy,
            "3111",
            (None, Some(11), Some(30)),
        ),
        (
            "a half-typed day waits for its second digit",
            DateOrder::Mdy,
            "021",
            (None, Some(2), Some(1)),
        ),
        (
            "Backspace on the year keeps the 29th",
            DateOrder::Dmy,
            "29022024B",
            (None, Some(2), Some(29)),
        ),
        (
            "a non-leap year retyped after Backspace takes the 28th",
            DateOrder::Dmy,
            "29022024B2023",
            (Some(2023), Some(2), Some(28)),
        ),
    ];
    for (name, order, keys, after) in rows {
        let mut editor = date_editor(order);
        for ch in keys.chars() {
            match ch {
                '<' => editor.move_segment(-1),
                '>' => editor.move_segment(1),
                'B' => editor.clear_segment(),
                _ => editor.input_digit(ch.to_digit(10).expect("a digit")),
            };
        }
        let value = |segment| editor.value(segment);
        assert_eq!(
            (
                value(Segment::Year),
                value(Segment::Month),
                value(Segment::Day)
            ),
            after,
            "{name}"
        );
    }
}

/// Date segment rules: an arrow on an empty segment takes the placeholder's value, days stay inside the month,
/// Backspace empties a segment.
#[test]
fn date_segments_step_clamp_and_empty() {
    let mut editor = date_editor(DateOrder::Ymd);
    assert!(editor.step(1), "empty year → the placeholder's");
    assert_eq!(editor.value(Segment::Year), Some(2026));
    editor.select_segment(Segment::Month);
    editor.step(-1);
    assert_eq!(editor.value(Segment::Month), Some(12));
    editor.select_segment(Segment::Day);
    editor.jump_to_edge(true);
    assert_eq!(editor.value(Segment::Day), Some(31));
    editor.select_segment(Segment::Month);
    editor.page(-1);
    editor.page(-1);
    editor.page(-1);
    editor.page(-1);
    editor.page(-1);
    assert_eq!(editor.value(Segment::Month), Some(2));
    assert_eq!(
        editor.date(),
        Some(date(2026, 2, 28)),
        "31 → February's last day"
    );
    editor.select_segment(Segment::Day);
    assert!(editor.clear_segment());
    assert_eq!((editor.value(Segment::Day), editor.date()), (None, None));
    assert_eq!(
        editor.label(Segment::Day, &english_segment_label),
        "dd",
        "an empty segment shows its placeholder"
    );
}

/// A time field and a date field, their events recorded.
struct Fields {
    time: Entity<TimeFieldState>,
    date: Entity<DateFieldState>,
    times: Rc<RefCell<Vec<Time>>>,
    dates: Rc<RefCell<Vec<Option<civil::Date>>>>,
    _subscriptions: Vec<Subscription>,
}

impl Render for Fields {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div()
            .flex()
            .flex_col()
            .child(
                TimeField::new("start", &self.time)
                    .label("Start")
                    .accessibility_id("start"),
            )
            .child(
                DateField::new("due", &self.date)
                    .label("Due")
                    .accessibility_id("due"),
            )
    }
}

fn fields(cx: &mut TestAppContext) -> (Entity<Fields>, VisualTestContext) {
    cx.update(init_with_theme);
    let (view, mut cx) = cx.add_window_view(|window, cx| {
        let time = cx.new(|cx| TimeFieldState::new(window, cx).hour_cycle(HourCycle::H12, cx));
        let date = cx.new(|cx| DateFieldState::new(window, cx));
        let (times, dates) = (Rc::new(RefCell::new(vec![])), Rc::new(RefCell::new(vec![])));
        let subscriptions = vec![
            cx.subscribe(&time, {
                let times = times.clone();
                move |_, _, TimeFieldEvent::Change(t): &TimeFieldEvent, _| {
                    times.borrow_mut().push(*t)
                }
            }),
            cx.subscribe(&date, {
                let dates = dates.clone();
                move |_, _, DateFieldEvent::Change(d): &DateFieldEvent, _| {
                    dates.borrow_mut().push(*d)
                }
            }),
        ];
        Fields {
            time,
            date,
            times,
            dates,
            _subscriptions: subscriptions,
        }
    });
    cx.simulate_a11y_activation();
    cx.update(|window, cx| window.draw(cx).clear(cx));
    (view, cx)
}

fn draw(cx: &mut VisualTestContext) {
    cx.update(|window, cx| window.draw(cx).clear(cx));
}

fn tree(cx: &mut VisualTestContext) -> HashMap<NodeId, Node> {
    cx.a11y_tree_updates()
        .into_iter()
        .flat_map(|update| update.nodes)
        .collect()
}

fn by_id<'a>(nodes: &'a HashMap<NodeId, Node>, id: &str) -> &'a Node {
    nodes
        .values()
        .find(|n| n.author_id() == Some(id))
        .expect("the node is in the tree")
}

/// The keyboard on the test platform: Tab reaches the time field, typed digits fill it, arrows step, Tab walks the
/// segments and then leaves for the date field, where typing completes a date.
#[gpui::test]
fn the_keyboard_types_steps_and_walks(cx: &mut TestAppContext) {
    let (view, ref mut cx) = fields(cx);
    cx.update(|window, cx| window.focus_next(cx));
    draw(cx);
    cx.simulate_input("0945");
    draw(cx);
    let time = view.read_with(cx, |v, cx| v.time.read(cx).time(cx));
    assert_eq!(time, hms(9, 45, 0));
    cx.simulate_keystrokes("p");
    draw(cx);
    let selected = view.read_with(cx, |v, cx| v.time.read(cx).selected_segment(cx));
    assert_eq!(
        selected,
        Segment::Period,
        "the minute completed and moved on"
    );
    cx.simulate_keystrokes("up");
    draw(cx);
    assert_eq!(
        view.read_with(cx, |v, cx| v.time.read(cx).time(cx)),
        hms(9, 45, 0),
        "PM → AM"
    );
    cx.simulate_keystrokes("shift-tab");
    cx.simulate_keystrokes("down");
    draw(cx);
    assert_eq!(
        view.read_with(cx, |v, cx| v.time.read(cx).time(cx)),
        hms(9, 44, 0)
    );
    // Tab walks to the last segment, then is left to the window (no segment moves): the window's Tab (the Root's
    // binding, which this bare window lacks) moves focus on, here by hand.
    cx.simulate_keystrokes("tab tab");
    let selected = view.read_with(cx, |v, cx| v.time.read(cx).selected_segment(cx));
    assert_eq!(selected, Segment::Period);
    cx.update(|window, cx| window.focus_next(cx));
    draw(cx);
    cx.simulate_input("20261224");
    draw(cx);
    let typed = view.read_with(cx, |v, _| v.dates.borrow().last().copied().flatten());
    assert_eq!(typed, Some(date(2026, 12, 24)));
    assert!(!view.read_with(cx, |v, _| v.times.borrow().is_empty()));
}

/// Screen readers: the field is a group named by its label; each segment a spin button named "<segment>,
/// <label>", with its value text, numeric value and range, offering Increment and Decrement; the selected segment
/// is the focused node. An empty date segment reads "Empty".
#[gpui::test]
fn segments_are_spin_buttons(cx: &mut TestAppContext) {
    let (view, ref mut cx) = fields(cx);
    view.update(cx, |v, cx| {
        v.time.update(cx, |t, cx| {
            let segments = t.segments.clone();
            segments.update(cx, |s, _| s.editor.set_time(hms(21, 5, 0)));
        })
    });
    cx.update(|window, cx| window.focus_next(cx));
    draw(cx);
    let nodes = tree(cx);
    let group = by_id(&nodes, "start");
    assert_eq!(
        (group.role(), group.label()),
        (A11yRole::Group, Some("Start"))
    );
    let hour = by_id(&nodes, "start-hour");
    assert_eq!(hour.role(), A11yRole::SpinButton);
    assert_eq!(hour.label(), Some("Hour, Start"));
    assert_eq!(hour.value(), Some("09"));
    assert_eq!(hour.numeric_value(), Some(9.));
    assert_eq!(
        (hour.min_numeric_value(), hour.max_numeric_value()),
        (Some(1.), Some(12.))
    );
    assert!(hour.supports_action(A11yAction::Increment));
    assert_eq!(by_id(&nodes, "start-period").value(), Some("PM"));
    assert_eq!(by_id(&nodes, "due-year").value(), Some("Empty"));
    let focus = cx.a11y_tree_updates().last().map(|u| u.focus);
    let hour_id = nodes
        .iter()
        .find(|(_, n)| n.author_id() == Some("start-hour"))
        .map(|(id, _)| *id);
    assert_eq!(focus, hour_id, "the selected segment is the focused node");

    // A screen reader's increment on the minute.
    let minute = nodes
        .iter()
        .find(|(_, n)| n.author_id() == Some("start-minute"))
        .map(|(id, _)| *id)
        .expect("the minute");
    cx.simulate_a11y_action(gpui::accesskit::ActionRequest {
        action: A11yAction::Increment,
        target_tree: gpui::accesskit::TreeId::ROOT,
        target_node: minute,
        data: None,
    });
    draw(cx);
    assert_eq!(
        view.read_with(cx, |v, cx| v.time.read(cx).time(cx)),
        hms(21, 6, 0)
    );
}

/// Mouse and touch: a press on a segment focuses the field and selects it; a second press on AM/PM toggles it.
#[gpui::test]
fn presses_select_segments_and_toggle_the_period(cx: &mut TestAppContext) {
    let (view, ref mut cx) = fields(cx);
    let centre = |cx: &mut VisualTestContext, selector: &'static str| {
        cx.debug_bounds(selector).expect(selector).center()
    };
    let at = centre(cx, "segment-minute");
    cx.simulate_click(at, Modifiers::default());
    draw(cx);
    assert_eq!(
        view.read_with(cx, |v, cx| v.time.read(cx).selected_segment(cx)),
        Segment::Minute
    );
    let at = centre(cx, "segment-period");
    for _ in 0..2 {
        cx.simulate_click(at, Modifiers::default());
        draw(cx);
    }
    assert_eq!(
        view.read_with(cx, |v, cx| v.time.read(cx).time(cx)),
        hms(12, 0, 0),
        "AM → PM"
    );
}

#[gpui::test]
fn the_separator_is_a_colon_unless_set(cx: &mut TestAppContext) {
    let cx = &mut cx.add_empty_window();
    let state = cx.update(|window, cx| cx.new(|cx| TimeFieldState::new(window, cx)));
    assert_eq!(
        TimeField::new("time", &state).look.separator,
        None,
        "`:` when drawn"
    );
    assert_eq!(
        TimeField::new("time", &state)
            .separator(".")
            .look
            .separator
            .as_deref(),
        Some(".")
    );
}

/// A time field drawn with `build` applied, focused (the styling contract's rows).
struct StyledField {
    time: Entity<TimeFieldState>,
    build: Build,
}

impl Render for StyledField {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div()
            .size_full()
            .child((self.build)(TimeField::new("start", &self.time)))
    }
}

/// The styling contract (docs/widgets-styling.md): (a) a root style, (b) a part style, (c) a part × state style that
/// applies only in its state (the selected segment), each read from layout; the field runs no transitions, so it has
/// no motion row. Rows: (name, build, selector, expected width).
#[gpui::test]
fn root_part_and_state_styles_take_effect(cx: &mut TestAppContext) {
    let rows: [(&str, Build, &'static str, f32); 4] = [
        ("root width", |f| f.w(px(300.)), "field", 300.),
        (
            "the visible box",
            |f| f.part(FieldPart::Field, |s| s.w(px(200.))),
            "field-box",
            200.,
        ),
        (
            "the selected segment",
            |f| f.part_state(FieldPart::Segment, State::Selected, |s| s.w(px(50.))),
            "segment-hour",
            50.,
        ),
        (
            "a selected-segment style leaves the others",
            |f| f.part_state(FieldPart::Segment, State::Selected, |s| s.w(px(50.))),
            "segment-minute",
            0.,
        ),
    ];
    for (name, build, selector, width) in rows {
        cx.update(init_with_theme);
        let (view, ref mut cx) = cx.add_window_view(move |window, cx| StyledField {
            time: cx.new(|cx| TimeFieldState::new(window, cx)),
            build,
        });
        let time = view.read_with(cx, |v, _| v.time.clone());
        cx.update(|window, cx| {
            let focus = time.read(cx).focus_handle(cx);
            focus.focus(window, cx);
        });
        draw(cx);
        let bounds = cx.debug_bounds(selector).expect(selector);
        if width > 0. {
            assert_eq!(bounds.size.width, px(width), "{name}");
        } else {
            assert_ne!(bounds.size.width, px(50.), "{name}");
        }
    }
}

/// C4: a sheet's `Focused` and `Hovered` rows for the field's box apply, as a look's fill rows do. (name, focused,
/// pointer over the box, expected width of the box)
#[gpui::test]
fn the_box_takes_the_focused_and_hovered_rows(cx: &mut TestAppContext) {
    let rows = [
        ("focused", true, false, 220.),
        ("hovered", false, true, 210.),
        ("neither", false, false, 0.),
    ];
    for (name, focused, hovered, width) in rows {
        cx.update(init_with_theme);
        let (view, ref mut cx) = cx.add_window_view(|window, cx| StyledField {
            time: cx.new(|cx| TimeFieldState::new(window, cx)),
            build: |f| {
                f.part_state(FieldPart::Field, State::Focused, |s| s.w(px(220.)))
                    .part_state(FieldPart::Field, State::Hovered, |s| s.w(px(210.)))
            },
        });
        let time = view.read_with(cx, |v, _| v.time.clone());
        if focused {
            cx.update(|window, cx| time.read(cx).focus_handle(cx).focus(window, cx));
        }
        draw(cx);
        if hovered {
            let at = cx.debug_bounds("field-box").expect("the box").center();
            cx.simulate_mouse_move(at, None, Modifiers::default());
            draw(cx);
        }
        let got = cx.debug_bounds("field-box").expect("the box").size.width;
        match width > 0. {
            true => assert_eq!(got, px(width), "{name}"),
            false => assert!(got != px(220.) && got != px(210.), "{name}: {got:?}"),
        }
    }
}

/// The segment slot draws each segment's content; the segment stays a spin button.
#[gpui::test]
fn the_segment_slot_draws_segments(cx: &mut TestAppContext) {
    cx.update(init_with_theme);
    let (_, ref mut cx) = cx.add_window_view(|window, cx| StyledField {
        time: cx.new(|cx| TimeFieldState::new(window, cx)),
        build: |f| {
            f.accessibility_id("start").render_segment(|cell, _, _| {
                div()
                    .debug_selector(move || format!("slot-{:?}", cell.segment))
                    .child(cell.text)
                    .into_any_element()
            })
        },
    });
    cx.simulate_a11y_activation();
    draw(cx);
    assert!(cx.debug_bounds("slot-Hour").is_some());
    let nodes = tree(cx);
    assert_eq!(by_id(&nodes, "start-hour").role(), A11yRole::SpinButton);
}

/// A builder applied to the widget under test.
type Build = fn(TimeField) -> TimeField;

/// iOS's text input types only inside the document a handler reports (gpui_ios `allowed_range`): the segments report
/// an empty one, so typed digits reach them (they read none before, and every digit was dropped on iOS).
#[gpui::test]
fn segments_report_an_empty_document(cx: &mut TestAppContext) {
    let (view, ref mut cx) = fields(cx);
    let segments = view.read_with(cx, |v, cx| v.time.read(cx).segments.clone());
    let length =
        cx.update(|window, cx| segments.update(cx, |s, cx| s.text_length_utf16(window, cx)));
    assert_eq!(length, Some(0));
}

/// The theme sheet (docs/widgets-styling.md): a row in `theme.styles.time_field` (and `date_field` for a date field)
/// takes effect, and the app's own row beats it. (name, date field, the app's row, the visible box's width)
#[gpui::test]
fn a_theme_sheet_row_takes_effect_and_an_app_row_beats_it(cx: &mut TestAppContext) {
    struct Sheeted {
        time: Entity<TimeFieldState>,
        date: Entity<DateFieldState>,
        date_field: bool,
        own: bool,
    }
    impl Render for Sheeted {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            let own = |s: StateStyle| s.w(px(240.));
            div().size_full().child(match self.date_field {
                true => DateField::new("due", &self.date)
                    .when(self.own, |f| f.part(FieldPart::Field, own))
                    .into_any_element(),
                false => TimeField::new("start", &self.time)
                    .when(self.own, |f| f.part(FieldPart::Field, own))
                    .into_any_element(),
            })
        }
    }
    let rows = [
        ("time field: the sheet's row", false, false, 200.),
        ("time field: the app's row beats it", false, true, 240.),
        ("date field: the sheet's row", true, false, 210.),
        ("date field: the app's row beats it", true, true, 240.),
    ];
    for (name, date_field, own, width) in rows {
        cx.update(init_with_theme);
        let (_, ref mut cx) = cx.add_window_view(move |window, cx| Sheeted {
            time: cx.new(|cx| TimeFieldState::new(window, cx)),
            date: cx.new(|cx| DateFieldState::new(window, cx)),
            date_field,
            own,
        });
        redraw_with_sheet(cx, |s| crate::ThemeStyles {
            time_field: s.time_field.part(FieldPart::Field, |s| s.w(px(200.))),
            date_field: s.date_field.part(FieldPart::Field, |s| s.w(px(210.))),
            ..s
        });
        let bounds = cx.debug_bounds("field-box").expect("the field's box");
        assert_eq!(bounds.size.width, px(width), "{name}");
    }
}

/// G22: the stepper part. The default look has no buttons; with `parts.stepper` each field has an Increment and a
/// Decrement button (a11y: buttons that click and step), and a click steps the segment typing goes to, leaving the
/// segment as it was. (name, stepper on, buttons in the tree)
#[gpui::test]
fn the_stepper_steps_the_selected_segment(cx: &mut TestAppContext) {
    for (name, on, buttons) in [("default: none", false, 0), ("stepper", true, 2)] {
        let (view, ref mut cx) = fields(cx);
        cx.update(|window, cx| {
            let mut theme = cx.theme().clone();
            theme.parts.stepper.enabled = on;
            theme.set(cx);
            window.draw(cx).clear(cx);
        });
        let nodes = tree(cx);
        let found = |label: &str| {
            nodes
                .values()
                .filter(|n| n.role() == A11yRole::Button && n.label() == Some(label))
                .count()
        };
        assert_eq!(
            (found("Increment"), found("Decrement")),
            (buttons, buttons),
            "{name}"
        );
        for (label, own) in [
            ("Increment", A11yAction::Increment),
            ("Decrement", A11yAction::Decrement),
        ] {
            let button = nodes
                .values()
                .find(|n| n.role() == A11yRole::Button && n.label() == Some(label));
            if let Some(button) = button {
                for action in [A11yAction::Click, own] {
                    assert!(
                        button.supports_action(action),
                        "{name}: {label} offers {action:?}"
                    );
                }
            }
        }
        if !on {
            assert!(cx.debug_bounds("start-stepper-1").is_none(), "{name}");
            continue;
        }
        // Select the minute, then step: up twice, down once.
        let at = cx.debug_bounds("segment-minute").expect("minute").center();
        cx.simulate_click(at, Modifiers::default());
        draw(cx);
        for (selector, minute) in [
            ("start-stepper-1", 1),
            ("start-stepper-1", 2),
            ("start-stepper--1", 1),
        ] {
            let at = cx.debug_bounds(selector).expect(selector).center();
            cx.simulate_click(at, Modifiers::default());
            draw(cx);
            assert_eq!(
                view.read_with(cx, |v, cx| v.time.read(cx).time(cx)),
                hms(0, minute, 0),
                "{name}: {selector}"
            );
        }
        assert_eq!(
            view.read_with(cx, |v, cx| v.time.read(cx).selected_segment(cx)),
            Segment::Minute,
            "{name}: the selection stays"
        );
        // The date field has its own stepper, which steps its selected segment.
        let at = cx.debug_bounds("segment-day").expect("day").center();
        cx.simulate_click(at, Modifiers::default());
        draw(cx);
        assert!(
            cx.debug_bounds("due-stepper-1").is_some(),
            "{name}: the date field too"
        );
    }
}

/// G22: the part takes its style (the sheet's width on the stepper box).
#[gpui::test]
fn the_stepper_part_takes_its_style(cx: &mut TestAppContext) {
    let (_, ref mut cx) = fields(cx);
    cx.update(|window, cx| {
        let mut theme = cx.theme().clone();
        theme.parts.stepper.enabled = true;
        theme.styles.time_field = theme
            .styles
            .time_field
            .clone()
            .part(FieldPart::Stepper, |s| s.w(px(30.)));
        theme.set(cx);
        window.draw(cx).clear(cx);
    });
    let stepper = cx.debug_bounds("start-stepper").expect("the stepper");
    assert_eq!(stepper.size.width, px(30.));
}
