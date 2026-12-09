//! The elastic time field on the harness: one highlight travels between the segments.

use parallax::gpui::{App, Window};
use parallax::widgets::time_field::elastic::{FieldInput as In, FieldMetrics, FieldModel, FieldTuning};
use parallax::widgets::time_field::Segment;

use super::picker_kit::{Spec, boxed};
use crate::subject::{DynSubject, Path};

/// Script name → inputs (seconds, input). Add a row for another motion.
fn path(name: &str) -> Path<In> {
    match name {
        "focus" => vec![(0.1, In::Focus(true))],
        "tab-through" => vec![(0.1, In::Focus(true)), (0.6, In::Move(1)), (1.1, In::Move(1)), (1.6, In::Move(-2))],
        "interrupt" => vec![(0.1, In::Focus(true)), (0.5, In::Move(1)), (0.62, In::Move(1))],
        "type-day" => vec![(0.1, In::Focus(true)), (0.4, In::Select(Segment::Minute)), (0.8, In::Digit(2)), (1., In::Digit(5))],
        "step" => vec![(0.1, In::Focus(true)), (0.4, In::Step(1)), (0.6, In::Step(1)), (0.8, In::Step(-1))],
        "blur" => vec![(0.1, In::Focus(true)), (0.7, In::Focus(false))],
        _ => Vec::new(),
    }
}

pub fn new(_window: &mut Window, cx: &mut App) -> Box<dyn DynSubject> {
    boxed(
        Spec {
            name: "Time field",
            width: 160.,
            scripts: &[
                ("focus", "Focus"),
                ("tab-through", "Through segments"),
                ("interrupt", "Interrupted"),
                ("type-day", "Type minutes"),
                ("step", "Step value"),
                ("blur", "Focus, blur"),
            ],
            fresh: || FieldModel::time(FieldTuning::default(), 0.),
            path,
            derived: |m: &FieldMetrics| {
                let d = FieldMetrics::derive(m.base);
                (d, FieldTuning::derive(&d))
            },
            graphed: ("segment-hl", "seg"),
        },
        cx,
    )
}
