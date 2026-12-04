//! The elastic date picker on the harness: the field grows into the calendar.

use jiff::civil::date;
use parallax::gpui::{App, Window};
use parallax::widgets::calendar::elastic::{CalendarInput as Cal, Level};
use parallax::widgets::date_picker::elastic::{
    DatePickerInput as In, DatePickerMetrics, DatePickerModel, DatePickerTuning,
};
use parallax::widgets::time_field::elastic::FieldInput as Fld;

use super::picker_kit::{Spec, boxed};
use crate::subject::{DynSubject, Path};

/// Script name → inputs (seconds, input). Add a row for another motion.
fn path(name: &str) -> Path<In> {
    match name {
        "open" => vec![(0.1, In::Open(true))],
        "open-close" => vec![(0.1, In::Open(true)), (1.0, In::Open(false))],
        "interrupt" => vec![(0.1, In::Open(true)), (0.25, In::Open(false)), (0.4, In::Open(true))],
        "pick" => vec![(0.1, In::Open(true)), (1.0, In::Calendar(Cal::Select(date(2026, 12, 22))))],
        "next-month" => vec![(0.1, In::Open(true)), (1.0, In::Calendar(Cal::Month(1)))],
        "type" => vec![(0.1, In::Field(Fld::Focus(true))), (0.4, In::Field(Fld::Step(1)))],
        "pick-year" => vec![
            (0.1, In::Open(true)),
            (1.0, In::Calendar(Cal::Show(Level::Months))),
            (1.8, In::Calendar(Cal::Show(Level::Years))),
            (2.7, In::Calendar(Cal::Jump(2014 * 12 + 11, Level::Months))),
            (3.5, In::Calendar(Cal::Jump(2014 * 12 + 2, Level::Days))),
            (4.3, In::Calendar(Cal::Select(date(2014, 3, 12)))),
        ],
        _ => Vec::new(),
    }
}

pub fn new(_window: &mut Window, cx: &mut App) -> Box<dyn DynSubject> {
    boxed(
        Spec {
            name: "Date picker",
            width: 316.,
            scripts: &[
                ("open", "Open"),
                ("open-close", "Open, close"),
                ("interrupt", "Interrupted"),
                ("pick", "Pick a day"),
                ("next-month", "Next month"),
                ("type", "Step the field"),
                ("pick-year", "Pick a past year"),
            ],
            fresh: || DatePickerModel::new(DatePickerTuning::default(), 0.),
            path,
            derived: |m: &DatePickerMetrics| {
                let d = DatePickerMetrics::derive(m.base);
                (d, DatePickerTuning::derive(&d))
            },
            graphed: ("card", "day"),
        },
        cx,
    )
}
