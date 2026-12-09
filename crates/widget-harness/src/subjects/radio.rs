//! The elastic radio group on the harness: three radios.

use parallax::gpui::{App, IntoElement as _, Pixels, Point, SharedString, Window};
use parallax::widgets::ActiveTheme as _;
use parallax::widgets::radio::elastic::{
    self as rd, ElasticRadioGroup, RadioInput, RadioMetrics, RadioModel, RadioTuning,
};
use parallax::widgets::slider::elastic::{Part, elastic_font};

use crate::choice_subject::{ChoiceSubject, Row, Spec, centred, state, tap};
use crate::subject::{DynSubject, Registered};

const LABELS: [&str; 3] = ["Small", "Medium", "Large"];

pub fn new(_window: &mut Window, cx: &mut App) -> Box<dyn DynSubject> {
    Registered::boxed(ChoiceSubject::new(
        SPEC,
        state(cx, |t| RadioModel::new(3, Some(0), t)),
        RadioTuning::calm(),
    ))
}

/// Script name → start value and path. Add a row for another motion.
fn script(name: &str, _live: &RadioModel) -> (RadioModel, Vec<(f64, RadioInput)>) {
    let pick = |t, i| tap(t, RadioInput::Press(i), RadioInput::Release(i));
    let (start, path) = match name {
        "tap-last" => (Some(0), pick(0.1, 2).to_vec()),
        "tap-next" => (Some(0), pick(0.1, 1).to_vec()),
        "from-none" => (None, pick(0.1, 1).to_vec()),
        "keys" => (
            Some(0),
            vec![
                (0.1, RadioInput::Set(1)),
                (0.3, RadioInput::Set(2)),
                (0.5, RadioInput::Set(0)),
            ],
        ),
        "press-cancel" => (
            Some(0),
            tap(0.1, RadioInput::Press(2), RadioInput::Cancel).to_vec(),
        ),
        "interrupt" => (Some(0), [pick(0.1, 1), pick(0.24, 2)].concat()),
        _ => (Some(0), Vec::new()),
    };
    (RadioModel::new(3, start, 0.), path)
}

const ROWS: [Row<RadioTuning>; 5] = [
    ("settle k", |t| t.settle.0, |t, v| t.settle.0 = v, 20.),
    ("settle c", |t| t.settle.1, |t, v| t.settle.1 = v, 1.),
    (
        "exit k",
        |t| t.settle_exit.0,
        |t, v| t.settle_exit.0 = v,
        20.,
    ),
    ("dot k", |t| t.detail.0, |t, v| t.detail.0 = v, 20.),
    ("ring k", |t| t.ring.0, |t, v| t.ring.0 = v, 20.),
];

const SPEC: Spec<RadioModel> = Spec {
    name: "Radio",
    size: (300., RadioMetrics::DESIGN.height * 3.),
    scripts: &[
        ("tap-next", "Tap next"),
        ("tap-last", "Tap last"),
        ("from-none", "From none"),
        ("keys", "Arrow keys"),
        ("press-cancel", "Press, cancel"),
        ("interrupt", "Interrupted"),
    ],
    element: |state, tuning, hook| {
        let labels: Vec<SharedString> = LABELS.iter().map(|l| (*l).into()).collect();
        ElasticRadioGroup::new(state, labels)
            .width(300.)
            .tuning(tuning)
            .on_parts(hook)
            .into_any_element()
    },
    parts: |m: &RadioModel, origin: Point<Pixels>, window: &Window, cx: &App| {
        let metrics = cx.theme().parts.elastic_radio.metrics;
        let font = elastic_font(window, cx);
        let labels: Vec<SharedString> = LABELS.iter().map(|l| (*l).into()).collect();
        let widths: Vec<f32> = LABELS
            .iter()
            .map(|l| super::text_width(window, &font, l, metrics.font))
            .collect();
        rd::radio_parts(
            m,
            &rd::Frame {
                origin,
                scale: window.scale_factor(),
                labels: &labels,
                label_widths: &widths,
                ring: false,
                metrics,
            },
        )
    },
    rules: |cx, tuning| {
        let m = cx.theme().parts.elastic_radio.metrics;
        let d = RadioMetrics::derive(m.base);
        (
            rd::geometry(&m, &tuning),
            rd::geometry(&d, &RadioTuning::derive(&d)),
        )
    },
    script,
    rows: &ROWS,
    graphed: ("radio-1", "dot-1"),
    value: |m| m.value.map_or("none".into(), |i| LABELS[i].to_lowercase()),
    checks: |parts: &[Part]| {
        centred(
            parts,
            &[
                ("dot-0", "radio-0"),
                ("dot-1", "radio-1"),
                ("dot-2", "radio-2"),
            ],
        )
    },
    variants: &[],
    variant: |_, m| m.clone(),
};
