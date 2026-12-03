//! The date and time picker.

use parallax::gpui::{App, Bounds, Pixels, Task, Window};
use parallax::widgets::jiff::civil::DateTime;

use crate::fallback;
use crate::pending::{self, Answer};
use crate::route::{Drawn, require};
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

    /// datetimepicker's `sharedPropsValidation` (src/utils.js): `min` must not be after `max`; either may be unset.
    fn validate(&self) -> Result<(), Error> {
        match (self.min, self.max) {
            (Some(min), Some(max)) if min > max => Err(Error::Invalid {
                reason: format!("pick_date: min ({min}) is after max ({max}). Ensure min < max."),
            }),
            _ => Ok(()),
        }
    }
}

/// Shows a date, time or date-and-time picker. Answers the picked value, or `None` when the person dismissed it.
pub fn pick_date(
    window: &mut Window,
    cx: &mut App,
    pick: DatePick,
) -> Task<Result<Option<DateTime>, Error>> {
    // Native on the web (`showPicker()`), iOS (UIDatePicker), macOS (NSDatePicker) and Android
    // (Date/TimePickerDialog, chained for DateTime).
    let drawn = match pick
        .validate()
        .and_then(|()| require(Item::PickDate, window))
    {
        Ok(drawn) => drawn,
        Err(error) => return Task::ready(Err(error)),
    };
    pending::present(
        window,
        cx,
        Item::PickDate,
        move |token, window, cx| match drawn {
            #[cfg(target_os = "ios")]
            Drawn::Native => crate::ios::pick_date(token, window, &pick),
            #[cfg(target_os = "macos")]
            Drawn::Native => crate::macos::pick_date(token, window, pick),
            #[cfg(not(any(target_os = "ios", target_os = "macos")))]
            Drawn::Native if cfg!(target_os = "android") => {
                crate::android::pick_date(window, token, pick)
            }
            #[cfg(not(any(target_os = "ios", target_os = "macos")))]
            Drawn::Native => crate::web::pick_date(token, pick),
            Drawn::Fallback => fallback::date(window, cx, token, pick),
        },
        |answer| match answer {
            Answer::Date(date) => Some(Some(date)),
            _ => None,
        },
        None,
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use parallax::widgets::jiff::civil::date;

    /// Ported from react-native-datetimepicker test/utils.test.js @ v9.3.0 (`sharedPropsValidation`, "minimumDate
    /// and maximumDate validation"); each row keeps its test's name.
    #[test]
    fn shared_props_validation_rows() {
        let day = |y, m, d| date(y, m, d).at(0, 0, 0, 0);
        let value = day(2023, 6, 15);
        // (the upstream `it(...)` name, min, max, error)
        let rows = [
            (
                "should not throw when dates are in correct order",
                Some(day(2023, 1, 1)),
                Some(day(2023, 12, 31)),
                None,
            ),
            (
                "should not throw when dates are equal",
                Some(value),
                Some(value),
                None,
            ),
            (
                "should not throw when only minimumDate is provided",
                Some(day(2023, 1, 1)),
                None,
                None,
            ),
            (
                "should not throw when only maximumDate is provided",
                None,
                Some(day(2023, 12, 31)),
                None,
            ),
            (
                "should not throw when neither minimumDate nor maximumDate is provided",
                None,
                None,
                None,
            ),
            (
                "should throw when minimumDate is after maximumDate",
                Some(day(2023, 12, 31)),
                Some(day(2023, 1, 1)),
                Some(
                    "pick_date: min (2023-12-31T00:00:00) is after max (2023-01-01T00:00:00). Ensure min < max.",
                ),
            ),
        ];
        for (name, min, max, error) in rows {
            let mut pick = DatePick::new(DateMode::Date, value);
            pick.min = min;
            pick.max = max;
            let want = error.map_or(Ok(()), |reason| {
                Err(Error::Invalid {
                    reason: reason.into(),
                })
            });
            assert_eq!(pick.validate(), want, "{name}");
        }
    }
}
