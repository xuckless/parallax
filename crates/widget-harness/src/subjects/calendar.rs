//! The elastic calendar on the harness: the indicator travels between days, months slide.

use jiff::civil::date;
use parallax::gpui::{App, Window};
use parallax::widgets::calendar::elastic::{CalendarInput as In, CalendarMetrics, CalendarModel, CalendarTuning, Level};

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
        "to-years" => vec![(0.1, In::Show(Level::Months)), (0.9, In::Show(Level::Years))],
        "pick-year" => vec![(0.1, In::Show(Level::Months)), (0.9, In::Show(Level::Years)), (1.8, In::Jump(2019 * 12 + 11, Level::Months)), (2.6, In::Jump(2019 * 12 + 5, Level::Days))],
        "year-pages" => vec![(0.1, In::Show(Level::Years)), (1.0, In::Month(288)), (1.6, In::Month(-288))],
        "interrupt-zoom" => vec![(0.1, In::Show(Level::Years)), (0.25, In::Show(Level::Months)), (0.4, In::Show(Level::Days))],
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
                ("to-years", "Zoom to years"),
                ("pick-year", "Pick a past year"),
                ("year-pages", "Year pages"),
                ("interrupt-zoom", "Interrupted zoom"),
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
