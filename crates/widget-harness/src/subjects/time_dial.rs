//! The elastic time dial on the harness: the hand arcs between values and faces.

use parallax::gpui::{App, Window};
use parallax::widgets::time_dial::elastic::{DialInput as In, DialMetrics, DialModel, DialTuning, Face};

use super::picker_kit::{Spec, boxed, ramp};
use crate::subject::{DynSubject, Path};

/// Script name → inputs (seconds, input). Add a row for another motion.
fn path(name: &str) -> Path<In> {
    // A drag from angle `a` to `b` (turns) between t0 and t1, then let go.
    let drag = |t0: f64, t1: f64, a: f32, b: f32| {
        let mut out = vec![(t0, In::Grab(a))];
        out.extend(ramp(t0, t1, (a, 0.), (b, 0.)).into_iter().map(|(t, (x, _))| (t, In::Drag(x.rem_euclid(1.)))));
        out.push((t1 + 0.02, In::Release));
        out
    };
    match name {
        "minutes" => vec![(0.1, In::Show(Face::Minute))],
        "hours" => vec![(0.1, In::Show(Face::Minute)), (1.0, In::Show(Face::Hour))],
        "pick-hour" => drag(0.1, 0.5, 0.75, 0.25),
        "across-noon" => drag(0.1, 0.4, 0.92, 1.08),
        "interrupt" => vec![(0.1, In::Show(Face::Minute)), (0.2, In::Show(Face::Hour)), (0.3, In::Show(Face::Minute))],
        "period" => vec![(0.1, In::Period(true)), (0.7, In::Period(false))],
        "keys" => vec![(0.1, In::Step(1)), (0.3, In::Step(1)), (0.5, In::Step(-1))],
        _ => Vec::new(),
    }
}

pub fn new(_window: &mut Window, cx: &mut App) -> Box<dyn DynSubject> {
    boxed(
        Spec {
            name: "Time dial",
            width: 256.,
            scripts: &[
                ("minutes", "To minutes"),
                ("hours", "Back to hours"),
                ("pick-hour", "Drag an hour"),
                ("across-noon", "Drag across 12"),
                ("interrupt", "Interrupted"),
                ("period", "AM / PM"),
                ("keys", "Arrow keys"),
            ],
            fresh: || DialModel::new(DialTuning::default(), 0.),
            path,
            derived: |m: &DialMetrics| {
                let d = DialMetrics::derive(m.base);
                (d, DialTuning::derive(&d))
            },
            graphed: ("knob", "tile-hl"),
        },
        cx,
    )
}
