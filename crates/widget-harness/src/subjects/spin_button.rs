//! The elastic spin button on the harness: 0 to 20 by 1, from 7.

use parallax::gpui::{App, IntoElement as _, Pixels, Point, Window};
use parallax::widgets::ActiveTheme as _;
use parallax::widgets::slider::elastic::Part;
use parallax::widgets::spin_button::elastic::{
    self as sb, ElasticSpinButton, MINUS_AT, PLUS_AT, SpinInput, SpinMetrics, SpinModel, SpinTuning,
};

use crate::choice_subject::{ChoiceSubject, Row, Spec, centred, state};
use crate::subject::{DynSubject, Registered};

const LABEL: &str = "Quantity";
const RANGE: (i32, i32, i32) = (0, 20, 1);

pub fn new(_window: &mut Window, cx: &mut App) -> Box<dyn DynSubject> {
    Registered::boxed(ChoiceSubject::new(
        SPEC,
        state(cx, |t| SpinModel::new(RANGE.0, RANGE.1, RANGE.2, 7, t)),
        SpinTuning::calm(),
    ))
}

/// Script name → start value and path. Add a row for another motion.
fn script(name: &str, _live: &SpinModel) -> (SpinModel, Vec<(f64, SpinInput)>) {
    let tap = |t: f64, i| vec![(t, SpinInput::Press(i)), (t + 0.08, SpinInput::Release)];
    let (start, path) = match name {
        "plus" => (7, tap(0.1, PLUS_AT)),
        "minus" => (7, tap(0.1, MINUS_AT)),
        "hold-plus" => (
            3,
            vec![(0.1, SpinInput::Press(PLUS_AT)), (1.3, SpinInput::Release)],
        ),
        "jump-end" => (7, vec![(0.1, SpinInput::Set(RANGE.1))]),
        "jump-start" => (7, vec![(0.1, SpinInput::Set(RANGE.0))]),
        "to-limit" => (19, [tap(0.1, PLUS_AT), tap(0.5, PLUS_AT)].concat()),
        "interrupt" => (
            7,
            [tap(0.1, PLUS_AT), tap(0.18, PLUS_AT), tap(0.26, MINUS_AT)].concat(),
        ),
        _ => (7, Vec::new()),
    };
    (SpinModel::new(RANGE.0, RANGE.1, RANGE.2, start, 0.), path)
}

const ROWS: [Row<SpinTuning>; 5] = [
    ("roll k", |t| t.roll.0, |t, v| t.roll.0 = v, 20.),
    ("roll c", |t| t.roll.1, |t, v| t.roll.1 = v, 1.),
    ("limit k", |t| t.avail.0, |t, v| t.avail.0 = v, 20.),
    (
        "repeat delay",
        |t| t.repeat_delay,
        |t, v| t.repeat_delay = v,
        0.05,
    ),
    (
        "repeat every",
        |t| t.repeat_every,
        |t, v| t.repeat_every = v,
        0.01,
    ),
];

const SPEC: Spec<SpinModel> = Spec {
    name: "SpinButton",
    size: (300., SpinMetrics::DESIGN.group.height + 2. * (2. * 2. + 2.)),
    scripts: &[
        ("plus", "Plus"),
        ("minus", "Minus"),
        ("hold-plus", "Hold plus"),
        ("jump-end", "Jump to end"),
        ("jump-start", "Jump to start"),
        ("to-limit", "Into the limit"),
        ("interrupt", "Interrupted"),
    ],
    element: |state, tuning, hook| {
        ElasticSpinButton::new(state, LABEL)
            .width(300.)
            .tuning(tuning)
            .on_parts(hook)
            .into_any_element()
    },
    parts: |_: &SpinModel, origin: Point<Pixels>, window: &Window, cx: &App| {
        let metrics = cx.theme().parts.elastic_spin_button.metrics;
        sb::spin_parts(&sb::Frame {
            origin,
            width: 300.,
            scale: window.scale_factor(),
            ring: false,
            metrics,
        })
    },
    rules: |cx, tuning| {
        let m = cx.theme().parts.elastic_spin_button.metrics;
        let d = SpinMetrics::derive(m.group.base);
        (
            sb::geometry(&m, &tuning),
            sb::geometry(&d, &SpinTuning::derive(&d)),
        )
    },
    script,
    rows: &ROWS,
    graphed: ("value", "plus"),
    value: |m| m.value.to_string(),
    checks: |parts: &[Part]| {
        centred(
            parts,
            &[
                ("minus-icon", "minus"),
                ("plus-icon", "plus"),
                ("digits", "value"),
            ],
        )
    },
    variants: &[],
    variant: |_, m| m.clone(),
};
