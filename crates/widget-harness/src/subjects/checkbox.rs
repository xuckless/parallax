//! The elastic checkbox on the harness.

use parallax::gpui::{App, IntoElement as _, Pixels, Point, Window};
use parallax::widgets::ActiveTheme as _;
use parallax::widgets::checkbox::elastic::{
    self as cb, Check, CheckInput, CheckModel, CheckboxMetrics, CheckboxTuning, ElasticCheckbox,
};
use parallax::widgets::slider::elastic::{Part, elastic_font};

use crate::choice_subject::{ChoiceSubject, Row, Spec, centred, state, tap};
use crate::subject::{DynSubject, Registered};

const LABEL: &str = "Remember me";

pub fn new(_window: &mut Window, cx: &mut App) -> Box<dyn DynSubject> {
    let tuning = CheckboxTuning::calm();
    Registered::boxed(ChoiceSubject::new(
        SPEC,
        state(cx, |t| CheckModel::new(Check::Off, t)),
        tuning,
    ))
}

/// Script name → start value and path. Add a row for another motion.
fn script(name: &str, _live: &CheckModel) -> (CheckModel, Vec<(f64, CheckInput)>) {
    let toggle = |t| tap(t, CheckInput::Press, CheckInput::Release);
    let (start, path) = match name {
        "tap-on" => (Check::Off, toggle(0.1).to_vec()),
        "tap-off" => (Check::On, toggle(0.1).to_vec()),
        "mixed-to-on" => (Check::Mixed, toggle(0.1).to_vec()),
        "to-mixed" => (Check::On, vec![(0.1, CheckInput::Set(Check::Mixed))]),
        "from-mixed-off" => (Check::Mixed, vec![(0.1, CheckInput::Set(Check::Off))]),
        "press-cancel" => (
            Check::Off,
            tap(0.1, CheckInput::Press, CheckInput::Cancel).to_vec(),
        ),
        "interrupt" => (Check::Off, [toggle(0.1), toggle(0.24)].concat()),
        _ => (Check::Off, Vec::new()),
    };
    (CheckModel::new(start, 0.), path)
}

const ROWS: [Row<CheckboxTuning>; 5] = [
    ("settle k", |t| t.settle.0, |t, v| t.settle.0 = v, 20.),
    ("settle c", |t| t.settle.1, |t, v| t.settle.1 = v, 1.),
    (
        "exit k",
        |t| t.settle_exit.0,
        |t, v| t.settle_exit.0 = v,
        20.,
    ),
    ("mark k", |t| t.detail.0, |t, v| t.detail.0 = v, 20.),
    (
        "press scale",
        |t| t.press_scale,
        |t, v| t.press_scale = v,
        0.01,
    ),
];

const SPEC: Spec<CheckModel> = Spec {
    name: "Checkbox",
    size: (300., CheckboxMetrics::DESIGN.height),
    scripts: &[
        ("tap-on", "Tap on"),
        ("tap-off", "Tap off"),
        ("mixed-to-on", "Mixed, tap"),
        ("to-mixed", "On to mixed"),
        ("from-mixed-off", "Mixed to off"),
        ("press-cancel", "Press, cancel"),
        ("interrupt", "Interrupted"),
    ],
    element: |state, tuning, hook| {
        ElasticCheckbox::new(state)
            .label(LABEL)
            .width(300.)
            .tuning(tuning)
            .on_parts(hook)
            .into_any_element()
    },
    parts: |m: &CheckModel, origin: Point<Pixels>, window: &Window, cx: &App| {
        let metrics = cx.theme().parts.elastic_checkbox.metrics;
        let font = elastic_font(window, cx);
        cb::checkbox_parts(
            m,
            &cb::Frame {
                origin,
                width: 300.,
                scale: window.scale_factor(),
                label: LABEL,
                label_width: super::text_width(window, &font, LABEL, metrics.font),
                ring: false,
                metrics,
            },
        )
    },
    rules: |cx, tuning| {
        let m = cx.theme().parts.elastic_checkbox.metrics;
        let d = CheckboxMetrics::derive(m.base);
        (
            cb::geometry(&m, &tuning),
            cb::geometry(&d, &CheckboxTuning::derive(&d)),
        )
    },
    script,
    rows: &ROWS,
    graphed: ("box", "mark"),
    value: |m| format!("{:?}", m.value).to_lowercase(),
    checks: |parts: &[Part]| {
        let mut out = centred(parts, &[("mark", "box"), ("label", "box")]);
        // The label stands beside the box: only its height is the box's.
        out.retain(|t| !(t.starts_with("label") && t.ends_with("(x)")));
        out
    },
    variants: &[],
    variant: |_, m| m.clone(),
};
