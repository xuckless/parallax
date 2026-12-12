//! `date_picker`: Parallax's date and time widgets, controlled by `unix_seconds` (seconds since 1970, UTC). The widgets
//! work in the person's calendar days and clock, so it goes through the system time zone both ways.
//!
//! | displayed components, style | drawn |
//! |---|---|
//! | date or date_and_time, compact | the date picker button; for date_and_time it holds its own time field |
//! | date or date_and_time, inline | the calendar, and for date_and_time a time field below it |
//! | time, either | the time field |
//!
//! `min_unix_seconds` and `max_unix_seconds` bound the days; the time of day is not bounded. A state that depends on
//! the bounds is keyed on them, so new bounds are a new state (an open picker closes).

use std::rc::Rc;

use parallax::gpui::{
    AnyElement, App, IntoElement, ParentElement as _, SharedString, Styled as _, Window, div,
    prelude::FluentBuilder as _, px,
};
use parallax::widgets as w;
use parallax::widgets::jiff::{
    Timestamp,
    civil::{Date, DateTime, Time},
    tz::TimeZone,
};
use parallax::widgets::time_field::{TimeField, TimeFieldEvent, TimeFieldState};
use parallax_inlay::SendEventToApp;

use super::bound;
use crate::generated::{DatePicker, DatePickerComponents, DatePickerEvent, DatePickerStyle};

/// The value in the person's calendar, to the minute, as the widgets hold it: a finer one would never compare equal to
/// theirs. The epoch when it is out of range.
fn local(seconds: f64) -> DateTime {
    Timestamp::from_second(seconds.floor() as i64)
        .map(|at| TimeZone::system().to_datetime(at))
        .map(|at| at.date().at(at.hour(), at.minute(), 0, 0))
        .unwrap_or_default()
}

/// A calendar time back to seconds; `None` when it is out of range.
fn seconds(at: DateTime) -> Option<f64> {
    Some(TimeZone::system().to_timestamp(at).ok()?.as_second() as f64)
}

fn changed(at: DateTime) -> Option<DatePickerEvent> {
    seconds(at).map(DatePickerEvent::DateChanged)
}

pub(crate) fn date_picker(
    props: &DatePicker,
    accessibility_label: Option<&SharedString>,
    send_event: SendEventToApp<DatePickerEvent>,
    window: &mut Window,
    cx: &mut App,
) -> Option<AnyElement> {
    let value = local(props.unix_seconds);
    let (day, clock) = (value.date(), value.time());
    let bounds = w::calendar::DateBounds::new(
        props.min_unix_seconds.map(|min| local(min).date()),
        props.max_unix_seconds.map(|max| local(max).date()),
    );
    let key = format!("{bounds:?}");
    let disabled = !props.enabled;
    let timed = props.displayed_components != DatePickerComponents::Date;

    // Each widget's own: what it picked, joined with the part of the value it does not edit.
    let on_time: SendEventToApp<Time> = {
        let send_event = send_event.clone();
        Rc::new(move |time, window, cx| {
            if let Some(event) = changed(day.to_datetime(time)) {
                send_event(event, window, cx);
            }
        })
    };
    let time_field = timed.then(|| {
        let state = bound(
            "time",
            &on_time,
            |event: &TimeFieldEvent| match *event {
                TimeFieldEvent::Change(time) => Some(time),
                _ => None,
            },
            TimeFieldState::new,
            window,
            cx,
        );
        if state.read(cx).time(cx) != clock {
            state.update(cx, |state, cx| state.set_time(clock, window, cx));
        }
        TimeField::new("time-field", &state)
            .disabled(disabled)
            .when_some(accessibility_label.cloned(), |c, label| c.label(label))
    });

    Some(match (props.displayed_components, props.style) {
        (DatePickerComponents::Time, _) => div().children(time_field).into_any_element(),
        (_, DatePickerStyle::Inline) => {
            let on_day: SendEventToApp<Date> = {
                let send_event = send_event.clone();
                Rc::new(move |picked, window, cx| {
                    if let Some(event) = changed(picked.to_datetime(clock)) {
                        send_event(event, window, cx);
                    }
                })
            };
            let state = bound(
                format!("calendar-{key}"),
                &on_day,
                |event: &w::CalendarEvent| match *event {
                    w::CalendarEvent::Selected(picked) => picked.start(),
                    _ => None,
                },
                |window, cx| w::CalendarState::new(window, cx).bounds(bounds),
                window,
                cx,
            );
            if state.read(cx).date() != w::Date::Single(Some(day)) {
                state.update(cx, |state, cx| state.set_date(day, window, cx));
            }
            div()
                .flex()
                .flex_col()
                .gap(px(8.))
                .child(w::Calendar::new("calendar", &state))
                .children(time_field)
                .into_any_element()
        }
        (_, DatePickerStyle::Compact) => {
            let on_pick: SendEventToApp<DateTime> = {
                let send_event = send_event.clone();
                Rc::new(move |picked, window, cx| {
                    if let Some(event) = changed(picked) {
                        send_event(event, window, cx);
                    }
                })
            };
            let state = bound(
                format!("picker-{key}-{timed}"),
                &on_pick,
                |event: &w::DatePickerEvent| match *event {
                    w::DatePickerEvent::Change(picked) => picked.start(),
                    _ => None,
                },
                |window, cx| {
                    let picker = w::DatePickerState::new(window, cx).bounds(bounds, cx);
                    match timed {
                        true => picker.granularity(w::Granularity::Minute, cx),
                        false => picker,
                    }
                },
                window,
                cx,
            );
            if state.read(cx).date_time() != w::calendar::DateTime::Single(Some(value)) {
                state.update(cx, |state, cx| state.set_date_time(value, window, cx));
            }
            w::DatePicker::new("picker", &state)
                .disabled(disabled)
                .when_some(accessibility_label.cloned(), |c, label| c.label(label))
                .into_any_element()
        }
    })
}
