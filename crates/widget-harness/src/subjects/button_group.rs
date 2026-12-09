//! The elastic button group on the harness: three buttons, in three modes (the variants).

use parallax::gpui::{App, IntoElement as _, Pixels, Point, SharedString, Window};
use parallax::widgets::ActiveTheme as _;
use parallax::widgets::button_group::elastic::{
    self as bg, ElasticButtonGroup, GroupInput, GroupMetrics, GroupModel, GroupTuning, Mode,
};
use parallax::widgets::slider::elastic::{Part, elastic_font};

use crate::choice_subject::{ChoiceSubject, Row, Spec, centred, state, tap};
use crate::subject::{DynSubject, Registered};

const LABELS: [&str; 3] = ["Cut", "Copy", "Paste"];
/// Variant → (mode, buttons on at the start).
const MODES: [(Mode, u8); 3] = [
    (Mode::Action, 0),
    (Mode::Single, 0b001),
    (Mode::Multiple, 0b010),
];

pub fn new(_window: &mut Window, cx: &mut App) -> Box<dyn DynSubject> {
    Registered::boxed(ChoiceSubject::new(
        SPEC,
        state(cx, |t| GroupModel::new(3, Mode::Action, 0, t)),
        GroupTuning::calm(),
    ))
}

/// Script name → path, from the live mode. Add a row for another motion.
fn script(name: &str, live: &GroupModel) -> (GroupModel, Vec<(f64, GroupInput)>) {
    let pick = |t, i| tap(t, GroupInput::Press(i), GroupInput::Release(i));
    let path = match name {
        "tap-first" => pick(0.1, 0).to_vec(),
        "tap-last" => pick(0.1, 2).to_vec(),
        "two" => [pick(0.1, 2), pick(0.4, 1)].concat(),
        "keys" => vec![
            (0.1, GroupInput::Focus(1)),
            (0.3, GroupInput::Focus(2)),
            (0.5, GroupInput::Activate(2)),
        ],
        "press-cancel" => tap(0.1, GroupInput::Press(1), GroupInput::Cancel).to_vec(),
        "interrupt" => [pick(0.1, 1), pick(0.2, 2)].concat(),
        _ => Vec::new(),
    };
    let mask = MODES
        .iter()
        .find(|(mode, _)| *mode == live.mode)
        .map_or(0, |(_, mask)| *mask);
    (GroupModel::new(3, live.mode, mask, 0.), path)
}

const ROWS: [Row<GroupTuning>; 5] = [
    ("settle k", |t| t.settle.0, |t, v| t.settle.0 = v, 20.),
    ("settle c", |t| t.settle.1, |t, v| t.settle.1 = v, 1.),
    (
        "exit k",
        |t| t.settle_exit.0,
        |t, v| t.settle_exit.0 = v,
        20.,
    ),
    ("preview", |t| t.preview, |t, v| t.preview = v, 0.02),
    ("pulse kick", |t| t.pulse_kick, |t, v| t.pulse_kick = v, 0.5),
];

const SPEC: Spec<GroupModel> = Spec {
    name: "ButtonGroup",
    size: (300., GroupMetrics::DESIGN.height + 2. * (2. * 2. + 2.)),
    scripts: &[
        ("tap-first", "Tap first"),
        ("tap-last", "Tap last"),
        ("two", "Tap two"),
        ("keys", "Keys"),
        ("press-cancel", "Press, cancel"),
        ("interrupt", "Interrupted"),
    ],
    element: |state, tuning, hook| {
        let labels: Vec<SharedString> = LABELS.iter().map(|l| (*l).into()).collect();
        ElasticButtonGroup::new(state, labels)
            .width(300.)
            .tuning(tuning)
            .on_parts(hook)
            .into_any_element()
    },
    parts: |m: &GroupModel, origin: Point<Pixels>, window: &Window, cx: &App| {
        let metrics = cx.theme().parts.elastic_button_group.metrics;
        let font = elastic_font(window, cx);
        let widths: Vec<f32> = LABELS
            .iter()
            .map(|l| super::text_width(window, &font, l, metrics.font))
            .collect();
        bg::group_parts(
            m,
            &bg::Frame {
                origin,
                width: 300.,
                scale: window.scale_factor(),
                label_widths: &widths,
                ring: false,
                metrics,
            },
        )
    },
    rules: |cx, tuning| {
        let m = cx.theme().parts.elastic_button_group.metrics;
        let d = GroupMetrics::derive(m.base);
        (
            bg::geometry(&m, &tuning),
            bg::geometry(&d, &GroupTuning::derive(&d)),
        )
    },
    script,
    rows: &ROWS,
    graphed: ("button-1", "label-1"),
    value: |m| format!("{:?} {:03b}", m.mode, m.chosen.mask),
    checks: |parts: &[Part]| {
        centred(
            parts,
            &[
                ("label-0", "button-0"),
                ("label-1", "button-1"),
                ("label-2", "button-2"),
            ],
        )
    },
    variants: &["Actions", "Choose one", "Toggles"],
    variant: |i, m| {
        let (mode, mask) = MODES[i.min(2)];
        GroupModel::new(3, mode, mask, m.time)
    },
};
