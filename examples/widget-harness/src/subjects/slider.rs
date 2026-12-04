//! The elastic slider on the harness (passed by the owner, 2026-12-04).

use std::cell::{Cell, RefCell};
use std::collections::HashMap;

use parallax::gpui::{AnyElement, App, AppContext as _, Entity, IntoElement as _, Pixels, Point, Window};
use parallax::widgets::ActiveTheme as _;
use parallax::widgets::slider::elastic::{
    self as el, Clock, ElasticMetrics, ElasticModel, ElasticSlider, ElasticSliderState,
    ElasticTuning, Hold, Input, Part, Rule, Timed, elastic_font,
};

use crate::subject::{DynSubject, Path, PartsHook, Registered, Subject};

const WIDTH: f32 = 300.;

pub struct SliderSubject {
    state: Entity<ElasticSliderState>,
    tuning: Cell<ElasticTuning>,
    /// Text widths by (text, font size bits): a report over 10k quarter frames shapes a few hundred strings.
    widths: RefCell<HashMap<(String, u32), f32>>,
}

pub fn new(_window: &mut Window, cx: &mut App) -> Box<dyn DynSubject> {
    Registered::boxed(SliderSubject {
        state: cx.new(|cx| ElasticSliderState::new(64., cx)),
        tuning: Cell::new(ElasticTuning::calm()),
        widths: RefCell::default(),
    })
}

/// A scripted pointer path over a track `w` px long; ends rubber-banded past. Name → path and when it lets go; add a
/// row for another motion.
fn path(name: &str, w: f32) -> Path<Input> {
    // Moves at 120 Hz between waypoints (seconds, px), linear.
    let path = |points: &[(f64, f32)]| -> Path<Input> {
        let mut out = vec![(points[0].0, Input::Press(points[0].1))];
        for pair in points.windows(2) {
            let ((t0, x0), (t1, x1)) = (pair[0], pair[1]);
            let steps = ((t1 - t0) * 120.).round().max(1.) as usize;
            for i in 1..=steps {
                let k = i as f64 / steps as f64;
                out.push((t0 + (t1 - t0) * k, Input::Move(x0 + (x1 - x0) * k as f32)));
            }
        }
        out
    };
    let (mut inputs, release) = match name {
        "drag" => (path(&[(0.1, w * 0.4), (0.9, w * 0.7), (1.2, w * 0.7)]), 1.25),
        "fling" => (path(&[(0.1, w * 0.2), (0.2, w * 0.22), (0.3, w * 0.9)]), 0.3),
        "band" => (path(&[(0.1, w * 0.8), (0.5, w + 90.), (0.7, w + 90.)]), 0.75),
        "band-left" => (path(&[(0.1, w * 0.2), (0.5, -90.), (0.7, -90.)]), 0.75),
        _ => (Vec::new(), 0.),
    };
    inputs.push((release, Input::Release));
    inputs
}

/// Tuning rows: name, read, write, step. Add a row to tune another number live.
type Row = (&'static str, fn(&ElasticTuning) -> f32, fn(&mut ElasticTuning, f32), f32);
const ROWS: [Row; 10] = [
    ("stretch max", |t| t.stretch_max, |t, v| t.stretch_max = v, 0.01),
    ("stretch speed", |t| t.stretch_speed, |t, v| t.stretch_speed = v, 100.),
    ("band px", |t| t.band, |t, v| t.band = v, 2.),
    ("settle k", |t| t.settle.0, |t, v| t.settle.0 = v, 20.),
    ("settle c", |t| t.settle.1, |t, v| t.settle.1 = v, 1.),
    ("stretch k", |t| t.stretch_spring.0, |t, v| t.stretch_spring.0 = v, 50.),
    ("stretch c", |t| t.stretch_spring.1, |t, v| t.stretch_spring.1 = v, 2.),
    ("release squash", |t| t.release_squash, |t, v| t.release_squash = v, 0.25),
    ("detail k", |t| t.detail.0, |t, v| t.detail.0 = v, 20.),
    ("detail lag px", |t| t.detail_lag, |t, v| t.detail_lag = v, 2.),
];

impl Subject for SliderSubject {
    type Model = ElasticModel;
    type Input = Input;

    fn name(&self) -> &'static str {
        "Slider"
    }
    fn size(&self) -> (f32, f32) {
        (WIDTH, ElasticMetrics::DESIGN.height())
    }
    fn scripts(&self) -> &'static [(&'static str, &'static str)] {
        &[("drag", "Drag"), ("fling", "Fling"), ("band", "Band →"), ("band-left", "← Band")]
    }
    fn element(&self, hook: PartsHook, _cx: &mut App) -> AnyElement {
        ElasticSlider::new(&self.state)
            .width(WIDTH)
            .tuning(self.tuning.get())
            .on_parts(hook)
            .into_any_element()
    }
    fn live(&self, cx: &App) -> ElasticModel {
        self.state.read(cx).model.clone()
    }
    fn set_live(&self, model: ElasticModel, clock: Clock, cx: &mut App) {
        self.state.update(cx, |s, cx| {
            s.model = model;
            s.clock = clock;
            cx.notify();
        });
    }
    fn clock(&self, cx: &App) -> Clock {
        self.state.read(cx).clock
    }
    fn journal(&self, start: bool, cx: &mut App) -> Vec<Timed<Input>> {
        self.state
            .update(cx, |s, _| std::mem::replace(&mut s.journal, start.then(Vec::new)))
            .unwrap_or_default()
    }
    fn time(m: &ElasticModel) -> f64 {
        m.time
    }
    fn set_time(m: &mut ElasticModel, t: f64) {
        m.time = t;
    }
    fn advance_to(m: &mut ElasticModel, t: f64) {
        m.advance_to(t);
    }
    fn apply(m: &mut ElasticModel, timed: Timed<Input>) {
        m.apply(timed);
    }
    fn moving(m: &ElasticModel) -> bool {
        m.moving()
    }
    fn applies(rule: &Rule, m: &ElasticModel) -> bool {
        el::applies(rule, m)
    }
    fn released(mut m: ElasticModel) -> ElasticModel {
        m.hold = Hold::Free {
            target: m.fraction(),
        };
        m
    }
    fn parts(&self, m: &ElasticModel, origin: Point<Pixels>, window: &Window, cx: &App) -> Vec<Part> {
        let value = self.state.read(cx).value_of(m).to_string();
        let font = elastic_font(window, cx);
        let measure = |t: &str, size: f32| {
            let key = (t.to_string(), size.to_bits());
            if let Some(w) = self.widths.borrow().get(&key) {
                return *w;
            }
            let w = super::text_width(window, &font, t, size);
            self.widths.borrow_mut().insert(key, w);
            w
        };
        el::elastic_parts(
            m,
            &el::Frame {
                origin,
                width: WIDTH,
                scale: window.scale_factor(),
                metrics: cx.theme().parts.elastic_slider.metrics,
                label: "Volume",
                value: &value,
                measure: &measure,
            },
        )
    }
    fn rules(&self, cx: &App) -> (Vec<Rule>, Vec<Rule>) {
        let m = cx.theme().parts.elastic_slider.metrics;
        let d = ElasticMetrics::derive(m.base);
        (
            el::geometry(&m, &self.tuning.get()),
            el::geometry(&d, &ElasticTuning::derive(&d)),
        )
    }
    fn script(&self, name: &str, live: &ElasticModel) -> (ElasticModel, Path<Input>) {
        let mut start = live.clone();
        start.hold = Hold::Free { target: 0.5 };
        start.x.x = 0.5 * start.width;
        start.x.v = 0.;
        start.bubble.x = start.x.x;
        start.time = 0.;
        (start, path(name, live.width))
    }
    fn value(&self, cx: &App) -> String {
        self.state.read(cx).value().to_string()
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
    fn retune(&self, mut m: ElasticModel) -> ElasticModel {
        m.tuning = self.tuning.get();
        m
    }
    fn graphed(&self) -> (&'static str, &'static str) {
        ("thumb", "bubble")
    }
}
