//! The elastic segmented control on the harness: three segments.

use parallax::gpui::{App, IntoElement as _, Pixels, Point, SharedString, Window};
use parallax::widgets::ActiveTheme as _;
use parallax::widgets::segmented::elastic::{
    self as sg, ElasticSegmented, SegmentedInput, SegmentedMetrics, SegmentedModel, SegmentedTuning,
};
use parallax::widgets::slider::elastic::{Part, elastic_font};

use crate::choice_subject::{ChoiceSubject, Row, Spec, state, tap};
use crate::subject::{DynSubject, Registered};

const LABELS: [&str; 3] = ["Day", "Week", "Month"];

pub fn new(_window: &mut Window, cx: &mut App) -> Box<dyn DynSubject> {
    Registered::boxed(ChoiceSubject::new(
        SPEC,
        state(cx, |t| SegmentedModel::new(3, 0, t)),
        SegmentedTuning::calm(),
    ))
}

/// Script name → start segment and path. Add a row for another motion.
fn script(name: &str, _live: &SegmentedModel) -> (SegmentedModel, Vec<(f64, SegmentedInput)>) {
    let pick = |t, i| tap(t, SegmentedInput::Press(i), SegmentedInput::Release(i));
    let (start, path) = match name {
        "tap-next" => (0, pick(0.1, 1).to_vec()),
        "tap-far" => (0, pick(0.1, 2).to_vec()),
        "tap-back" => (2, pick(0.1, 0).to_vec()),
        "tap-selected" => (1, pick(0.1, 1).to_vec()),
        "keys" => (
            0,
            vec![(0.1, SegmentedInput::Set(1)), (0.3, SegmentedInput::Set(2))],
        ),
        "press-cancel" => (
            0,
            tap(0.1, SegmentedInput::Press(2), SegmentedInput::Cancel).to_vec(),
        ),
        "interrupt" => (0, [pick(0.1, 2), pick(0.2, 1)].concat()),
        _ => (0, Vec::new()),
    };
    (SegmentedModel::new(3, start, 0.), path)
}

const ROWS: [Row<SegmentedTuning>; 6] = [
    (
        "stretch max",
        |t| t.stretch_max,
        |t, v| t.stretch_max = v,
        0.01,
    ),
    (
        "stretch speed",
        |t| t.stretch_speed,
        |t, v| t.stretch_speed = v,
        0.1,
    ),
    ("press", |t| t.press, |t, v| t.press = v, 0.01),
    ("tug", |t| t.tug, |t, v| t.tug = v, 0.02),
    ("settle k", |t| t.settle.0, |t, v| t.settle.0 = v, 20.),
    ("settle c", |t| t.settle.1, |t, v| t.settle.1 = v, 1.),
];

const SPEC: Spec<SegmentedModel> = Spec {
    name: "Segmented",
    size: (3. * 72. + 12., 56.),
    scripts: &[
        ("tap-next", "Tap next"),
        ("tap-far", "Tap far"),
        ("tap-back", "Tap back"),
        ("tap-selected", "Tap selected"),
        ("keys", "Arrow keys"),
        ("press-cancel", "Press, cancel"),
        ("interrupt", "Interrupted"),
    ],
    element: |state, tuning, hook| {
        let labels: Vec<SharedString> = LABELS.iter().map(|l| (*l).into()).collect();
        ElasticSegmented::new(state, labels)
            .tuning(tuning)
            .on_parts(hook)
            .into_any_element()
    },
    parts: |m: &SegmentedModel, origin: Point<Pixels>, window: &Window, cx: &App| {
        let metrics = cx.theme().parts.elastic_segmented.metrics;
        let font = elastic_font(window, cx);
        let widths: Vec<f32> = LABELS
            .iter()
            .map(|l| super::text_width(window, &font, l, metrics.font))
            .collect();
        sg::segmented_parts(
            m,
            &sg::Frame {
                origin,
                scale: window.scale_factor(),
                label_widths: &widths,
                ring: false,
                metrics,
            },
        )
    },
    rules: |cx, tuning| {
        let m = cx.theme().parts.elastic_segmented.metrics;
        let d = SegmentedMetrics::derive(m.base);
        (
            sg::geometry(&m, &tuning),
            sg::geometry(&d, &SegmentedTuning::derive(&d)),
        )
    },
    script,
    rows: &ROWS,
    graphed: ("indicator", "label-1"),
    value: |m| LABELS[m.value].to_lowercase(),
    checks: |_: &[Part]| Vec::new(),
    variants: &[],
    variant: |_, m| m.clone(),
};
