//! The elastic colour picker on the harness: thumbs as knobs that stretch 12% with speed.

use parallax::gpui::{App, Window};
use parallax::widgets::color_picker::elastic::{ColourInput as In, ColourMetrics, ColourModel, ColourTuning};

use super::picker_kit::{Spec, boxed, ramp};
use crate::subject::{DynSubject, Path};

/// Script name → inputs (seconds, input). Add a row for another motion.
fn path(name: &str) -> Path<In> {
    let area = |t0: f64, t1: f64, a: (f32, f32), b: (f32, f32)| {
        let mut out = vec![(t0, In::Area(a.0, a.1))];
        out.extend(ramp(t0, t1, a, b).into_iter().map(|(t, (s, v))| (t, In::Area(s, v))));
        out.push((t1 + 0.02, In::Release));
        out
    };
    let hue = |t0: f64, t1: f64, a: f32, b: f32| {
        let mut out = vec![(t0, In::Hue(a))];
        out.extend(ramp(t0, t1, (a, 0.), (b, 0.)).into_iter().map(|(t, (h, _))| (t, In::Hue(h))));
        out.push((t1 + 0.02, In::Release));
        out
    };
    match name {
        "drag-area" => area(0.1, 0.7, (0.7, 0.9), (0.2, 0.3)),
        "fling-area" => area(0.1, 0.25, (0.1, 0.1), (0.9, 0.9)),
        "drag-hue" => hue(0.1, 0.7, 0.6, 0.05),
        "fling-hue" => hue(0.1, 0.25, 0.05, 0.95),
        "keys" => vec![(0.1, In::Nudge(0., 0.2, 0.)), (0.5, In::Nudge(30., 0., -0.2))],
        "tap-area" => vec![(0.1, In::Area(0.3, 0.6)), (0.18, In::Release)],
        _ => Vec::new(),
    }
}

pub fn new(_window: &mut Window, cx: &mut App) -> Box<dyn DynSubject> {
    boxed(
        Spec {
            name: "Colour picker",
            width: 256.,
            scripts: &[
                ("drag-area", "Drag area"),
                ("fling-area", "Fling area"),
                ("drag-hue", "Drag hue"),
                ("fling-hue", "Fling hue"),
                ("keys", "Arrow keys"),
                ("tap-area", "Tap area"),
            ],
            fresh: || ColourModel::new(ColourTuning::default(), 0.),
            path,
            derived: |m: &ColourMetrics| {
                let d = ColourMetrics::derive(m.base);
                (d, ColourTuning::derive(&d))
            },
            graphed: ("area-thumb", "hue-thumb"),
        },
        cx,
    )
}
