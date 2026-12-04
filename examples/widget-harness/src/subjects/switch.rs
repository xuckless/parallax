//! The elastic switch on the harness (passed by the owner, 2026-12-04).

use std::cell::Cell;

use parallax::gpui::{AnyElement, App, AppContext as _, Entity, IntoElement as _, Pixels, Point, Window};
use parallax::widgets::ActiveTheme as _;
use parallax::widgets::slider::elastic::{Clock, Part, Rule, Timed, elastic_font};
use parallax::widgets::switch::elastic::{
    self as sw, ElasticSwitch, ElasticSwitchState, SwitchInput, SwitchMetrics, SwitchModel,
    SwitchTuning,
};

use crate::subject::{DynSubject, Path, PartsHook, Registered, Subject};

/// The switch's label on the harness (the owner's aria-label).
const LABEL: &str = "Elastic mode";

pub struct SwitchSubject {
    state: Entity<ElasticSwitchState>,
    tuning: Cell<SwitchTuning>,
}

pub fn new(_window: &mut Window, cx: &mut App) -> Box<dyn DynSubject> {
    Registered::boxed(SwitchSubject {
        state: cx.new(|cx| ElasticSwitchState::new(true, cx)),
        tuning: Cell::new(SwitchTuning::calm()),
    })
}

/// A script: whether it starts on, and its pointer path, px along the row. The knob's travel is 18 px, so a drag of
/// 14 px crosses halfway and one of 6 px does not. Name → path; add a row for another motion.
fn path(name: &str) -> (bool, Path<SwitchInput>) {
    let tap = |t: f64| [(t, SwitchInput::Press(280.)), (t + 0.08, SwitchInput::Release)];
    // Moves at 120 Hz from `x0` to `x1` between t0 and t1, then lets go at t1.
    let drag = |t0: f64, t1: f64, x0: f32, x1: f32| {
        let steps = ((t1 - t0) * 120.).round().max(1.) as usize;
        let mut out = vec![(t0, SwitchInput::Press(x0))];
        for i in 1..=steps {
            let k = i as f64 / steps as f64;
            out.push((t0 + (t1 - t0) * k, SwitchInput::Move(x0 + (x1 - x0) * k as f32)));
        }
        out.push((t1, SwitchInput::Release));
        out
    };
    match name {
        "tap-on" => (false, tap(0.1).to_vec()),
        "tap-off" => (true, tap(0.1).to_vec()),
        "drag-on" => (false, drag(0.1, 0.25, 266., 280.)),
        "drag-off" => (true, drag(0.1, 0.25, 280., 266.)),
        "drag-back" => (false, drag(0.1, 0.3, 266., 272.)),
        "interrupt" => (false, [tap(0.1), tap(0.24)].concat()),
        _ => (false, Vec::new()),
    }
}

/// Tuning rows: name, read, write, step. Add a row to tune another number live.
type Row = (&'static str, fn(&SwitchTuning) -> f32, fn(&mut SwitchTuning, f32), f32);
const ROWS: [Row; 9] = [
    ("stretch max", |t| t.stretch_max, |t, v| t.stretch_max = v, 0.01),
    ("stretch speed", |t| t.stretch_speed, |t, v| t.stretch_speed = v, 50.),
    ("press", |t| t.press, |t, v| t.press = v, 0.01),
    ("settle k", |t| t.settle.0, |t, v| t.settle.0 = v, 20.),
    ("settle c", |t| t.settle.1, |t, v| t.settle.1 = v, 1.),
    ("stretch k", |t| t.stretch_spring.0, |t, v| t.stretch_spring.0 = v, 50.),
    ("stretch c", |t| t.stretch_spring.1, |t, v| t.stretch_spring.1 = v, 2.),
    ("release squash", |t| t.release_squash, |t, v| t.release_squash = v, 0.1),
    ("colour k", |t| t.detail.0, |t, v| t.detail.0 = v, 20.),
];

impl Subject for SwitchSubject {
    type Model = SwitchModel;
    type Input = SwitchInput;

    fn name(&self) -> &'static str {
        "Switch"
    }
    fn size(&self) -> (f32, f32) {
        (300., SwitchMetrics::DESIGN.height)
    }
    fn scripts(&self) -> &'static [(&'static str, &'static str)] {
        &[
            ("tap-on", "Tap on"),
            ("tap-off", "Tap off"),
            ("drag-on", "Drag on"),
            ("drag-off", "Drag off"),
            ("drag-back", "Drag, snap back"),
            ("interrupt", "Interrupted"),
        ]
    }
    fn element(&self, hook: PartsHook, _cx: &mut App) -> AnyElement {
        ElasticSwitch::new(&self.state)
            .label(LABEL)
            .width(300.)
            .tuning(self.tuning.get())
            .on_parts(hook)
            .into_any_element()
    }
    fn live(&self, cx: &App) -> SwitchModel {
        self.state.read(cx).model.clone()
    }
    fn set_live(&self, model: SwitchModel, clock: Clock, cx: &mut App) {
        self.state.update(cx, |s, cx| {
            s.model = model;
            s.clock = clock;
            cx.notify();
        });
    }
    fn clock(&self, cx: &App) -> Clock {
        self.state.read(cx).clock
    }
    fn journal(&self, start: bool, cx: &mut App) -> Vec<Timed<SwitchInput>> {
        self.state
            .update(cx, |s, _| std::mem::replace(&mut s.journal, start.then(Vec::new)))
            .unwrap_or_default()
    }
    fn time(m: &SwitchModel) -> f64 {
        m.time
    }
    fn set_time(m: &mut SwitchModel, t: f64) {
        m.time = t;
    }
    fn advance_to(m: &mut SwitchModel, t: f64) {
        m.advance_to(t);
    }
    fn apply(m: &mut SwitchModel, timed: Timed<SwitchInput>) {
        m.apply(timed);
    }
    fn moving(m: &SwitchModel) -> bool {
        m.moving()
    }
    fn applies(rule: &Rule, m: &SwitchModel) -> bool {
        sw::applies(rule, m)
    }
    fn released(mut m: SwitchModel) -> SwitchModel {
        m.hold = sw::Hold::Free { on: m.on() };
        m
    }
    fn parts(&self, m: &SwitchModel, origin: Point<Pixels>, window: &Window, cx: &App) -> Vec<Part> {
        let metrics = cx.theme().parts.elastic_switch.metrics;
        let font = elastic_font(window, cx);
        sw::switch_parts(
            m,
            &sw::Frame {
                origin,
                width: 300.,
                scale: window.scale_factor(),
                label: LABEL,
                label_width: super::text_width(window, &font, LABEL, metrics.font),
                ring: false,
                metrics,
            },
        )
    }
    fn rules(&self, cx: &App) -> (Vec<Rule>, Vec<Rule>) {
        let m = cx.theme().parts.elastic_switch.metrics;
        let d = SwitchMetrics::derive(m.base);
        (
            sw::geometry(&m, &self.tuning.get()),
            sw::geometry(&d, &SwitchTuning::derive(&d)),
        )
    }
    fn script(&self, name: &str, live: &SwitchModel) -> (SwitchModel, Path<SwitchInput>) {
        // At rest on the script's side, at the live travel.
        let (on, path) = path(name);
        let mut start = SwitchModel::new(on, 0.);
        start.apply(Timed {
            t: 0.,
            input: SwitchInput::Width(live.width),
        });
        (start, path)
    }
    fn value(&self, cx: &App) -> String {
        if self.state.read(cx).on() { "on" } else { "off" }.into()
    }
    fn tuning(&self) -> Vec<(&'static str, f32, f32)> {
        let t = self.tuning.get();
        ROWS.iter().map(|(name, get, _, step)| (*name, get(&t), *step)).collect()
    }
    fn tune(&self, row: usize, value: f32, cx: &mut App) {
        let mut t = self.tuning.get();
        if let Some((_, _, set, _)) = ROWS.get(row) {
            set(&mut t, value);
        }
        self.tuning.set(t);
        self.state.update(cx, |s, _| s.model.tuning = t);
    }
    fn tuning_text(&self) -> String {
        format!("{:?}", self.tuning.get())
    }
    fn retune(&self, mut m: SwitchModel) -> SwitchModel {
        m.tuning = self.tuning.get();
        m
    }
    fn graphed(&self) -> (&'static str, &'static str) {
        ("knob", "colour")
    }
    fn detail_x(&self, m: &SwitchModel, parts: &[Part]) -> Option<f32> {
        // Where the colour is along the track.
        let track = parts.iter().find(|p| p.name == "track")?.bounds;
        Some(track.origin.x + track.size.width * m.tint())
    }
    fn toggle_disabled(&self, cx: &mut App) {
        self.state.update(cx, |s, cx| {
            s.disabled = !s.disabled;
            cx.notify();
        });
    }
    fn disabled(&self, cx: &App) -> bool {
        self.state.read(cx).disabled
    }
}
