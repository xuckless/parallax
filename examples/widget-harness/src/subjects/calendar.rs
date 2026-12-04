//! The elastic calendar on the harness: the indicator travels between days, months slide.

use jiff::civil::date;
use parallax::gpui::{App, Window};
use parallax::widgets::calendar::elastic::{CalendarInput as In, CalendarMetrics, CalendarModel, CalendarTuning};

use super::picker_kit::{Spec, boxed};
use crate::subject::{DynSubject, Path};

/// Script name → inputs (seconds, input). Add a row for another motion.
fn path(name: &str) -> Path<In> {
    match name {
        "next-day" => vec![(0.1, In::Step(1))],
        "same-month" => vec![(0.1, In::Select(date(2026, 12, 22)))],
        "next-month" => vec![(0.1, In::Month(1))],
        "across-months" => vec![(0.1, In::Select(date(2027, 1, 14)))],
        "interrupt" => vec![(0.1, In::Select(date(2026, 12, 22))), (0.22, In::Select(date(2026, 12, 9)))],
        "fast-months" => vec![(0.1, In::Month(1)), (0.2, In::Month(1)), (0.3, In::Month(-1))],
        "keys" => vec![(0.1, In::Step(7)), (0.3, In::Step(7)), (0.5, In::Step(1)), (0.7, In::Step(-7))],
        _ => Vec::new(),
    }
}

pub fn new(_window: &mut Window, cx: &mut App) -> Box<dyn DynSubject> {
    boxed(
        Spec {
            name: "Calendar",
            width: 308.,
            scripts: &[
                ("next-day", "Next day"),
                ("same-month", "Far day"),
                ("next-month", "Next month"),
                ("across-months", "Across months"),
                ("interrupt", "Interrupted"),
                ("fast-months", "Fast months"),
                ("keys", "Arrow keys"),
            ],
            fresh: || CalendarModel::new(CalendarTuning::default(), 0.),
            path,
            derived: |m: &CalendarMetrics| {
                let d = CalendarMetrics::derive(m.base);
                (d, CalendarTuning::derive(&d))
            },
            graphed: ("indicator", "title"),
        },
        cx,
    )
}
