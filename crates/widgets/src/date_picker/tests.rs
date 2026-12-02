//! The date picker (gpui-base's file has no tests): WAI-ARIA date picker dialog rows (open by Enter, Space, click or
//! tap; keyboard pick closes and returns focus; Escape closes and returns focus), ranges, disabled, and the tree.

use std::{cell::RefCell, collections::HashMap, rc::Rc, time::Duration};

use gpui::{
    Context, Entity, FocusHandle, IntoElement, Modifiers, Render, Subscription, TestAppContext,
    VisualTestContext, Window, accesskit::Action as A11yAction, accesskit::Role as A11yRole, div,
};
use jiff::civil::date;

use super::*;
use crate::{button::tests::tap, test_support::init_with_theme};

struct PickerHarness {
    picker: Entity<DatePickerState>,
    disabled: bool,
    events: Rc<RefCell<Vec<Date>>>,
    _subscription: Subscription,
}

impl Render for PickerHarness {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div().size_full().child(
            DatePicker::new("due", &self.picker)
                .label("Due date")
                .disabled(self.disabled),
        )
    }
}

fn draw(cx: &mut VisualTestContext) {
    cx.update(|window, cx| window.draw(cx).clear(cx));
}

/// Lets the popover's open or close motion finish, then draws.
fn settle(cx: &mut VisualTestContext) {
    cx.executor().advance_clock(Duration::from_millis(400));
    cx.run_until_parked();
    draw(cx);
    draw(cx);
}

fn harness(
    cx: &mut TestAppContext,
    range: bool,
    disabled: bool,
) -> (Entity<PickerHarness>, &mut VisualTestContext) {
    cx.update(init_with_theme);
    let (view, cx) = cx.add_window_view(move |window, cx| {
        let picker = cx.new(|cx| {
            let mut state = if range {
                DatePickerState::range(window, cx)
            } else {
                DatePickerState::new(window, cx)
            };
            state.set_date(
                if range {
                    Date::Range(None, None)
                } else {
                    date(2026, 9, 7).into()
                },
                window,
                cx,
            );
            state
        });
        let events = Rc::new(RefCell::new(Vec::new()));
        let subscription = cx.subscribe(&picker, {
            let events = events.clone();
            move |_, _, event: &DatePickerEvent, _| {
                let DatePickerEvent::Change(date) = event;
                events.borrow_mut().push(*date);
            }
        });
        PickerHarness {
            picker,
            disabled,
            events,
            _subscription: subscription,
        }
    });
    draw(cx);
    (view, cx)
}

fn picker(view: &Entity<PickerHarness>, cx: &mut VisualTestContext) -> Entity<DatePickerState> {
    view.read_with(cx, |h, _| h.picker.clone())
}

fn calendar_focus(view: &Entity<PickerHarness>, cx: &mut VisualTestContext) -> FocusHandle {
    let picker = picker(view, cx);
    cx.update(|_, cx| picker.read(cx).calendar().read(cx).focus_handle.clone())
}

fn trigger_center(cx: &mut VisualTestContext) -> gpui::Point<gpui::Pixels> {
    cx.debug_bounds("date-picker-trigger")
        .expect("the trigger is drawn")
        .center()
}

/// Moves focus to the trigger, the window's only tab stop, as Tab does (the window has no `Root` binding it).
fn focus_trigger(cx: &mut VisualTestContext) {
    cx.update(|window, cx| window.focus_next(cx));
    draw(cx);
}

/// Every way to open: Enter, Space, a click, a tap. Each opens the dialog with focus on the calendar.
#[gpui::test]
fn every_input_opens_the_calendar(cx: &mut TestAppContext) {
    for input in ["enter", "space", "click", "tap"] {
        let (view, cx) = harness(cx, false, false);
        focus_trigger(cx);
        match input {
            "click" => {
                let at = trigger_center(cx);
                cx.simulate_click(at, Modifiers::default());
            }
            "tap" => {
                let at = trigger_center(cx);
                tap(cx, at);
            }
            key => cx.simulate_keystrokes(key),
        }
        draw(cx);
        let picker = picker(&view, cx);
        assert!(picker.read_with(cx, |p, _| p.is_open()), "{input}");
        let focus = calendar_focus(&view, cx);
        cx.update(|window, _| assert!(focus.is_focused(window), "{input}: the calendar has focus"));
    }
}

/// The dialog keys: arrows move, Enter picks, the picker closes, emits the value and gives focus back to the
/// trigger, which shows the new value.
#[gpui::test]
fn a_keyboard_pick_closes_and_returns_focus(cx: &mut TestAppContext) {
    let (view, cx) = harness(cx, false, false);
    focus_trigger(cx);
    let trigger = cx
        .update(|window, cx| window.focused(cx))
        .expect("the trigger has focus");
    cx.simulate_keystrokes("enter");
    draw(cx);
    cx.simulate_keystrokes("right down enter");
    settle(cx);
    let picker = picker(&view, cx);
    assert!(!picker.read_with(cx, |p, _| p.is_open()));
    let picked = date(2026, 9, 15);
    assert_eq!(picker.read_with(cx, |p, cx| p.date(cx)), picked.into());
    assert_eq!(
        view.read_with(cx, |h, _| h.events.borrow().clone()),
        vec![picked.into()]
    );
    cx.update(|window, _| assert!(trigger.is_focused(window), "focus returns to the trigger"));
    assert!(
        cx.debug_bounds("calendar-day-2026-09-15").is_none(),
        "the calendar is gone"
    );
}

/// Escape closes without picking and gives focus back to the trigger; reopening starts on the value again.
#[gpui::test]
fn escape_closes_and_returns_focus(cx: &mut TestAppContext) {
    let (view, cx) = harness(cx, false, false);
    focus_trigger(cx);
    let trigger = cx
        .update(|window, cx| window.focused(cx))
        .expect("the trigger has focus");
    cx.simulate_keystrokes("enter pagedown escape");
    settle(cx);
    let picker = picker(&view, cx);
    assert!(!picker.read_with(cx, |p, _| p.is_open()));
    assert_eq!(
        picker.read_with(cx, |p, cx| p.date(cx)),
        date(2026, 9, 7).into()
    );
    assert!(view.read_with(cx, |h, _| h.events.borrow().is_empty()));
    cx.update(|window, _| assert!(trigger.is_focused(window)));

    cx.simulate_keystrokes("enter");
    draw(cx);
    let day = picker.read_with(cx, |p, cx| p.calendar().read(cx).keyboard_day());
    assert_eq!(day, date(2026, 9, 7), "reopening starts on the value");
}

/// A range picker stays open after the first end and closes on the second.
#[gpui::test]
fn a_range_picker_closes_on_the_second_end(cx: &mut TestAppContext) {
    let (view, cx) = harness(cx, true, false);
    let picker = picker(&view, cx);
    picker.update(cx, |p, cx| {
        p.calendar().update(cx, |c, _| {
            c.apply_date(Date::Single(Some(date(2026, 9, 1))))
        });
        p.calendar()
            .update(cx, |c, _| _ = c.apply_date(Date::Range(None, None)));
    });
    let at = trigger_center(cx);
    cx.simulate_click(at, Modifiers::default());
    draw(cx);
    for (day, open) in [(date(2026, 9, 3), true), (date(2026, 9, 9), false)] {
        let at = cx
            .debug_bounds(format!("calendar-day-{day}").leak())
            .expect("the day is drawn")
            .center();
        cx.simulate_click(at, Modifiers::default());
        settle(cx);
        assert_eq!(picker.read_with(cx, |p, _| p.is_open()), open, "{day}");
    }
    let range = Date::Range(Some(date(2026, 9, 3)), Some(date(2026, 9, 9)));
    assert_eq!(
        view.read_with(cx, |h, _| h.events.borrow().clone()),
        vec![range]
    );
}

/// A disabled picker opens by no input.
#[gpui::test]
fn a_disabled_picker_stays_closed(cx: &mut TestAppContext) {
    let (view, cx) = harness(cx, false, true);
    let at = trigger_center(cx);
    cx.simulate_click(at, Modifiers::default());
    tap(cx, at);
    focus_trigger(cx);
    cx.simulate_keystrokes("enter space");
    draw(cx);
    assert!(!picker(&view, cx).read_with(cx, |p, _| p.is_open()));
}

/// Screen readers: the trigger is a combo box named by label and value, offering Click, expanded while open; the
/// popover is a dialog named by the label, holding the month grid.
#[gpui::test]
fn the_accessibility_tree_shows_trigger_and_dialog(cx: &mut TestAppContext) {
    let (_, cx) = harness(cx, false, false);
    cx.simulate_a11y_activation();
    draw(cx);
    let tree = |cx: &mut VisualTestContext| -> HashMap<_, _> {
        cx.a11y_tree_updates()
            .into_iter()
            .flat_map(|u| u.nodes)
            .collect()
    };
    let nodes = tree(cx);
    let (_, trigger) = nodes
        .iter()
        .find(|(_, n)| n.label() == Some("Due date, 2026-09-07"))
        .expect("the trigger");
    assert_eq!(trigger.role(), A11yRole::ComboBox);
    assert_eq!(trigger.is_expanded(), Some(false));
    assert!(
        trigger.supports_action(A11yAction::Click),
        "a screen reader can open it"
    );

    let at = trigger_center(cx);
    cx.simulate_click(at, Modifiers::default());
    draw(cx);
    let nodes = tree(cx);
    let trigger = nodes
        .values()
        .find(|n| n.role() == A11yRole::ComboBox)
        .map(|n| n.is_expanded());
    assert_eq!(trigger, Some(Some(true)));
    let dialog = nodes
        .values()
        .find(|n| n.role() == A11yRole::Dialog)
        .map(|n| n.label());
    assert_eq!(dialog, Some(Some("Due date")));
    assert!(
        nodes
            .values()
            .any(|n| n.role() == A11yRole::Grid && n.label() == Some("September 2026"))
    );
}
