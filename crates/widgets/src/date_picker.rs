// Ported from longbridge/gpui-kit crates/base/src/date_picker.rs @ 57db94a. Copyright 2024 - 2026 Longbridge.
// Apache-2.0, see third_party/gpui-kit/LICENSE.
//
// Dropped: the app-owned children, style and test-support observation of the unstyled root, and its own Enter/Escape
// handlers (the foundation's `Popover` owns opening, Escape and focus return). Added: `DatePickerState` (after
// gpui-kit's styled `crates/component/src/time/date_picker.rs`, without its time, presets and clear button): the
// value, the open state and the calendar it shows; the trigger as a themed `Button` with gpui-base's combo box role,
// the calendar in a `Popover` that closes on a complete pick.

//! A date picker: a trigger showing the value and a popover holding a [`Calendar`]. See docs/widgets-calendar.md.

use gpui::{
    App, AppContext as _, Context, ElementId, Entity, EventEmitter, FocusHandle,
    InteractiveElement as _, IntoElement, ParentElement as _, Render, RenderOnce, Role,
    SharedString, StatefulInteractiveElement as _, StyleRefinement, Styled, Subscription, Window,
    prelude::FluentBuilder as _,
};
use jiff::civil::Weekday;

use crate::{
    Button, Calendar, CalendarEvent, CalendarState, Date, Matcher, Popover, StyledExt as _,
};

/// Events emitted by [`DatePickerState`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DatePickerEvent {
    /// The user picked a complete value (a day, or a range's second end).
    Change(Date),
}

/// A date picker's value, open state and calendar.
pub struct DatePickerState {
    calendar: Entity<CalendarState>,
    open: bool,
    date_format: SharedString,
    _subscription: Subscription,
}

impl DatePickerState {
    /// A picker for one date.
    pub fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        Self::with_value(Date::Single(None), window, cx)
    }

    /// A picker for a range: it stays open until both ends are picked.
    pub fn range(window: &mut Window, cx: &mut Context<Self>) -> Self {
        Self::with_value(Date::Range(None, None), window, cx)
    }

    fn with_value(value: Date, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let calendar = cx.new(|cx| {
            let mut calendar = CalendarState::new(window, cx);
            calendar.apply_date(value);
            calendar
        });
        let subscription = cx.subscribe(&calendar, |this, _, event: &CalendarEvent, cx| {
            let CalendarEvent::Selected(date) = event;
            this.open = false;
            cx.emit(DatePickerEvent::Change(*date));
            cx.notify();
        });
        Self {
            calendar,
            open: false,
            date_format: "%Y-%m-%d".into(),
            _subscription: subscription,
        }
    }

    /// How the trigger shows the value: a jiff `strftime` format, `%Y-%m-%d` until set.
    pub fn date_format(mut self, format: impl Into<SharedString>) -> Self {
        self.date_format = format.into();
        self
    }

    /// Disables dates; `Matcher::interval(Some(min), Some(max))` keeps picks between a minimum and a maximum.
    pub fn disabled_matcher(self, matcher: impl Into<Matcher>, cx: &mut App) -> Self {
        let matcher = std::rc::Rc::new(matcher.into());
        self.calendar.update(cx, |calendar, _| {
            calendar.set_disabled_matcher_shared(Some(matcher))
        });
        self
    }

    pub fn date(&self, cx: &App) -> Date {
        self.calendar.read(cx).date()
    }

    /// Sets the value without emitting [`DatePickerEvent::Change`] (unless the matcher disables it).
    pub fn set_date(&mut self, date: impl Into<Date>, window: &mut Window, cx: &mut Context<Self>) {
        let date = date.into();
        self.calendar
            .update(cx, |calendar, cx| calendar.set_date(date, window, cx));
        cx.notify();
    }

    /// The calendar the popover shows.
    pub fn calendar(&self) -> &Entity<CalendarState> {
        &self.calendar
    }

    pub fn is_open(&self) -> bool {
        self.open
    }

    /// Opens or closes the popover; opening shows the value's month with the keyboard day on it.
    pub fn set_open(&mut self, open: bool, cx: &mut Context<Self>) {
        if open && !self.open {
            self.calendar
                .update(cx, |calendar, _| calendar.reset_cursor());
        }
        self.open = open;
        cx.notify();
    }
}

impl EventEmitter<DatePickerEvent> for DatePickerState {}

impl Render for DatePickerState {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        gpui::Empty
    }
}

/// A date picker: a combo box trigger showing the value (or the placeholder) and, while open, a popover dialog with
/// the calendar. Click, tap, Enter or Space on the trigger opens it and focuses the calendar's keyboard day; a
/// complete pick or Escape closes it and gives focus back to the trigger.
#[derive(IntoElement)]
pub struct DatePicker {
    id: ElementId,
    state: Entity<DatePickerState>,
    placeholder: SharedString,
    label: SharedString,
    disabled: bool,
    number_of_months: usize,
    first_day_of_week: Weekday,
    accessibility_id: Option<SharedString>,
    focus_handle: Option<FocusHandle>,
    style: StyleRefinement,
}

impl DatePicker {
    pub fn new(id: impl Into<ElementId>, state: &Entity<DatePickerState>) -> Self {
        Self {
            id: id.into(),
            state: state.clone(),
            placeholder: "Select a date".into(),
            label: "Choose date".into(),
            disabled: false,
            number_of_months: 1,
            first_day_of_week: Weekday::Sunday,
            accessibility_id: None,
            focus_handle: None,
            style: StyleRefinement::default(),
        }
    }

    /// What the trigger shows while there is no complete value.
    pub fn placeholder(mut self, placeholder: impl Into<SharedString>) -> Self {
        self.placeholder = placeholder.into();
        self
    }

    /// The accessible name of the trigger (followed by its value) and of the popover's dialog.
    pub fn label(mut self, label: impl Into<SharedString>) -> Self {
        self.label = label.into();
        self
    }

    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    pub fn number_of_months(mut self, count: usize) -> Self {
        self.number_of_months = count.max(1);
        self
    }

    /// The trigger's focus handle, owned by the app (gpui-base's `DatePicker::new` takes one), so it can focus the
    /// trigger itself.
    pub fn track_focus(mut self, focus_handle: &FocusHandle) -> Self {
        self.focus_handle = Some(focus_handle.clone());
        self
    }

    pub fn first_day_of_week(mut self, day: Weekday) -> Self {
        self.first_day_of_week = day;
        self
    }

    /// Names the trigger's accessibility node `id` and the calendar's `id-calendar` (see
    /// [`Calendar::accessibility_id`]), for tests and automation.
    pub fn accessibility_id(mut self, id: impl Into<SharedString>) -> Self {
        self.accessibility_id = Some(id.into());
        self
    }
}

impl Styled for DatePicker {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}

impl RenderOnce for DatePicker {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let picker = self.state.read(cx);
        let calendar = picker.calendar.clone();
        let open = picker.open && !self.disabled;
        let shown = calendar
            .read(cx)
            .date()
            .format(&picker.date_format)
            .unwrap_or(self.placeholder);
        let focus = calendar.read(cx).focus_handle.clone();
        let state = self.state.clone();
        let (months, first_day) = (self.number_of_months, self.first_day_of_week);
        let calendar_id = self
            .accessibility_id
            .as_ref()
            .map(|id| format!("{id}-calendar"));
        Popover::new(self.id)
            .label(self.label.clone())
            .open(open)
            .on_open_change(move |open, _, cx| {
                state.update(cx, |state, cx| state.set_open(*open, cx));
            })
            .track_focus(&focus)
            .trigger(
                Button::new("trigger")
                    .when_some(self.focus_handle, |this, focus| this.track_focus(&focus))
                    .debug_selector(|| "date-picker-trigger".into())
                    .when_some(self.accessibility_id, |this, id| this.accessibility_id(id))
                    .role(Role::ComboBox)
                    .accessibility_label(format!("{}, {shown}", self.label))
                    .disabled(self.disabled)
                    .child(shown)
                    // The popover opens on the press (mouse, a tap through touch to mouse, a screen reader's click,
                    // which GPUI sends as a press and release) and on Enter or Space; this handler only gives the
                    // trigger its Click action in the accessibility tree.
                    .on_click(|_, _, _| {}),
            )
            .content(move |_, _, _| {
                Calendar::new("calendar", &calendar)
                    .number_of_months(months)
                    .first_day_of_week(first_day)
                    .when_some(calendar_id, |this, id| this.accessibility_id(id))
            })
            .refine_style(&self.style)
    }
}

#[cfg(test)]
mod tests;
