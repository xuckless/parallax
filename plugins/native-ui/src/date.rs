//! The date and time picker.

use parallax::gpui::{App, Bounds, Pixels, Task, Window};
use parallax::widgets::jiff::civil::DateTime;

use crate::fallback;
use crate::pending::{self, Answer};
use crate::route::{Drawn, require};
#[cfg(not(target_os = "macos"))]
use crate::web;
use crate::{Error, Item};

/// What [`pick_date`] asks for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum DateMode {
    /// A day; the answer keeps the initial time of day.
    Date,
    /// A time of day; the answer keeps the initial day.
    Time,
    /// A day, then a time of day.
    DateTime,
}

/// A date or time to pick ([`pick_date`]).
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub struct DatePick {
    /// What to pick.
    pub mode: DateMode,
    /// Shown first.
    pub initial: DateTime,
    /// The earliest the person may pick.
    pub min: Option<DateTime>,
    /// The latest the person may pick.
    pub max: Option<DateTime>,
    /// Minutes between the times offered (iOS's and Android's wheels); 1 offers every minute.
    pub minute_interval: u8,
    /// The element it opened from, in window coordinates: where a popover points (iPad, macOS).
    pub anchor: Option<Bounds<Pixels>>,
}

impl DatePick {
    /// Picks a `mode` value starting at `initial`, unbounded, every minute.
    pub fn new(mode: DateMode, initial: DateTime) -> Self {
        Self {
            mode,
            initial,
            min: None,
            max: None,
            minute_interval: 1,
            anchor: None,
        }
    }

    /// The earliest the person may pick.
    pub fn min(mut self, min: DateTime) -> Self {
        self.min = Some(min);
        self
    }

    /// The latest the person may pick.
    pub fn max(mut self, max: DateTime) -> Self {
        self.max = Some(max);
        self
    }

    /// Minutes between the times offered.
    pub fn minute_interval(mut self, minutes: u8) -> Self {
        self.minute_interval = minutes.max(1);
        self
    }

    /// Where a popover points.
    pub fn anchor(mut self, anchor: Bounds<Pixels>) -> Self {
        self.anchor = Some(anchor);
        self
    }
}

/// Shows a date, time or date-and-time picker. Answers the picked value, or `None` when the person dismissed it.
pub fn pick_date(
    window: &mut Window,
    cx: &mut App,
    pick: DatePick,
) -> Task<Result<Option<DateTime>, Error>> {
    // Native on the web (`showPicker()`) and macOS (NSDatePicker); the lanes that land UIDatePicker and
    // Date/TimePickerDialog add their target to the native arm.
    let drawn = match require(Item::PickDate) {
        Ok(drawn) => drawn,
        Err(error) => return Task::ready(Err(error)),
    };
    pending::present(
        window,
        cx,
        Item::PickDate,
        move |token, window, cx| match drawn {
            #[cfg(target_os = "macos")]
            Drawn::Native => crate::macos::pick_date(token, window, pick),
            #[cfg(not(target_os = "macos"))]
            Drawn::Native => web::pick_date(token, pick),
            Drawn::Fallback => fallback::date(window, cx, token, pick),
        },
        |answer| match answer {
            Answer::Date(date) => Some(Some(date)),
            _ => None,
        },
        None,
    )
}
