//! The elastic split button on the harness.

use parallax::gpui::{App, IntoElement as _, Pixels, Point, Window};
use parallax::widgets::ActiveTheme as _;
use parallax::widgets::slider::elastic::{Part, elastic_font};
use parallax::widgets::split_button::elastic::{
    self as sp, ElasticSplitButton, MAIN, MENU, SplitInput, SplitMetrics, SplitModel, SplitTuning,
};

use crate::choice_subject::{ChoiceSubject, Row, Spec, centred, state, tap};
use crate::subject::{DynSubject, Registered};

const LABEL: &str = "Save";

pub fn new(_window: &mut Window, cx: &mut App) -> Box<dyn DynSubject> {
    Registered::boxed(ChoiceSubject::new(
        SPEC,
        state(cx, |t| SplitModel::new(false, t)),
        SplitTuning::calm(),
    ))
}

/// Script name → start state and path. Add a row for another motion.
fn script(name: &str, _live: &SplitModel) -> (SplitModel, Vec<(f64, SplitInput)>) {
    let on = |t, i| tap(t, SplitInput::Press(i), SplitInput::Release(i));
    let (open, path) = match name {
        "tap-main" => (false, on(0.1, MAIN).to_vec()),
        "open" => (false, on(0.1, MENU).to_vec()),
        "close" => (true, on(0.1, MENU).to_vec()),
        "open-close" => (false, [on(0.1, MENU), on(0.5, MENU)].concat()),
        "key-open" => (
            false,
            vec![
                (0.1, SplitInput::Open(true)),
                (0.6, SplitInput::Open(false)),
            ],
        ),
        "press-cancel" => (
            false,
            tap(0.1, SplitInput::Press(MENU), SplitInput::Cancel).to_vec(),
        ),
        "interrupt" => (false, [on(0.1, MENU), on(0.2, MENU)].concat()),
        _ => (false, Vec::new()),
    };
    (SplitModel::new(open, 0.), path)
}

const ROWS: [Row<SplitTuning>; 5] = [
    (
        "settle k",
        |t| t.group.settle.0,
        |t, v| t.group.settle.0 = v,
        20.,
    ),
    (
        "settle c",
        |t| t.group.settle.1,
        |t, v| t.group.settle.1 = v,
        1.,
    ),
    ("turn k", |t| t.turn.0, |t, v| t.turn.0 = v, 20.),
    (
        "preview",
        |t| t.group.preview,
        |t, v| t.group.preview = v,
        0.02,
    ),
    (
        "pulse kick",
        |t| t.group.pulse_kick,
        |t, v| t.group.pulse_kick = v,
        0.5,
    ),
];

const SPEC: Spec<SplitModel> = Spec {
    name: "SplitButton",
    size: (
        300.,
        SplitMetrics::DESIGN.group.height + 2. * (2. * 2. + 2.),
    ),
    scripts: &[
        ("tap-main", "Tap main"),
        ("open", "Open menu"),
        ("close", "Close menu"),
        ("open-close", "Open, close"),
        ("key-open", "Key open, close"),
        ("press-cancel", "Press, cancel"),
        ("interrupt", "Interrupted"),
    ],
    element: |state, tuning, hook| {
        ElasticSplitButton::new(state, LABEL)
            .tuning(tuning)
            .on_parts(hook)
            .into_any_element()
    },
    parts: |m: &SplitModel, origin: Point<Pixels>, window: &Window, cx: &App| {
        let metrics = cx.theme().parts.elastic_split_button.metrics;
        let font = elastic_font(window, cx);
        let frame = |width: f32| sp::Frame {
            origin,
            width,
            scale: window.scale_factor(),
            label_width: super::text_width(window, &font, LABEL, metrics.group.font),
            ring: false,
            metrics,
        };
        // The element hugs its two buttons: from the main one's left edge to the menu one's right.
        let edge = |parts: &[Part], name: &str| {
            (parts.iter().find(|p| p.name == name))
                .map_or((0., 0.), |p| (p.bounds.left(), p.bounds.right()))
        };
        let loose = sp::split_parts(m, &frame(0.));
        let hug = edge(&loose, "menu").1 - edge(&loose, "main").0;
        sp::split_parts(m, &frame(hug / window.scale_factor()))
    },
    rules: |cx, tuning| {
        let m = cx.theme().parts.elastic_split_button.metrics;
        let d = SplitMetrics::derive(m.group.base);
        (
            sp::geometry(&m, &tuning),
            sp::geometry(&d, &SplitTuning::derive(&d)),
        )
    },
    script,
    rows: &ROWS,
    graphed: ("menu", "chevron"),
    value: |m| if m.value.open { "open" } else { "closed" }.into(),
    checks: |parts: &[Part]| centred(parts, &[("chevron", "menu"), ("main-label", "main")]),
    variants: &[],
    variant: |_, m| m.clone(),
};
