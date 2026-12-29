//! One harness adapter for every picker (calendar, fields, date picker, time dial, colour picker): each is a
//! `parallax::widgets::pickers::Subject`, so one generic harness subject serves them all. A widget's file only says
//! its name, its scripts and how to build its model (see `calendar.rs`).

use parallax::gpui::{
    AnyElement, App, AppContext as _, Entity, IntoElement as _, Pixels, Point, Window,
};
use parallax::widgets::ActiveTheme as _;
use parallax::widgets::pickers::{Frame, Picker, PickerState, Subject as Pick};
use parallax::widgets::slider::elastic::{Clock, Part, Rule, Timed, elastic_font};

use crate::subject::{DynSubject, PartsHook, Path, Registered, Subject};

/// What a picker's file provides.
pub struct Spec<S: Pick> {
    /// The picker name and notes folder.
    pub name: &'static str,
    /// The element's width, logical px.
    pub width: f32,
    /// Scripted motions: (name, button).
    pub scripts: &'static [(&'static str, &'static str)],
    /// A fresh model at rest at time 0.
    pub fresh: fn() -> S,
    /// Name → inputs (seconds from start, input), and the model they start from.
    pub path: fn(&str) -> Path<S::Input>,
    /// The rules as derived from the metrics' base.
    pub derived: fn(&S::Metrics) -> (S::Metrics, S::Tuning),
    /// The graphs' (body, detail) part names.
    pub graphed: (&'static str, &'static str),
}

pub struct PickerSubject<S: Pick> {
    spec: Spec<S>,
    state: Entity<PickerState<S>>,
}

/// Builds the registered subject for `spec`.
pub fn boxed<S: Pick>(spec: Spec<S>, cx: &mut App) -> Box<dyn DynSubject> {
    let model = (spec.fresh)();
    let state = cx.new(|cx| PickerState::new(model, cx));
    Registered::boxed(PickerSubject { spec, state })
}

/// A pointer ramp at 120 Hz from `a` to `b` between `t0` and `t1`, as (time, (x, y)).
pub fn ramp(t0: f64, t1: f64, a: (f32, f32), b: (f32, f32)) -> Vec<(f64, (f32, f32))> {
    let steps = ((t1 - t0) * 120.).round().max(1.) as usize;
    (1..=steps)
        .map(|i| {
            let k = i as f32 / steps as f32;
            (
                t0 + (t1 - t0) * f64::from(k),
                (a.0 + (b.0 - a.0) * k, a.1 + (b.1 - a.1) * k),
            )
        })
        .collect()
}

impl<S: Pick> PickerSubject<S> {
    /// The spec's width is the design's, for a finger: narrower as the theme's targets are smaller.
    fn width(&self, cx: &App) -> f32 {
        let design = parallax::widgets::pickers::PickerTokens::default();
        let here = &cx.theme().parts.pickers;
        let k = here.calendar.metrics.base.target / design.calendar.metrics.base.target;
        (self.spec.width * k / 2.).round() * 2.
    }
}

impl<S: Pick> Subject for PickerSubject<S> {
    type Model = S;
    type Input = S::Input;

    fn name(&self) -> &'static str {
        self.spec.name
    }
    fn size(&self) -> (f32, f32) {
        let (m, _) = S::tokens(&parallax::widgets::pickers::PickerTokens::default());
        S::size(&m, self.spec.width)
    }
    fn scripts(&self) -> &'static [(&'static str, &'static str)] {
        self.spec.scripts
    }
    fn element(&self, hook: PartsHook, cx: &mut App) -> AnyElement {
        Picker::new(&self.state, self.width(cx))
            .label(self.spec.name)
            .on_parts(hook)
            .into_any_element()
    }
    fn live(&self, cx: &App) -> S {
        self.state.read(cx).model.clone()
    }
    fn set_live(&self, model: S, clock: Clock, cx: &mut App) {
        self.state.update(cx, |s, cx| {
            s.model = model;
            s.clock = clock;
            cx.notify();
        });
    }
    fn clock(&self, cx: &App) -> Clock {
        self.state.read(cx).clock
    }
    fn journal(&self, start: bool, cx: &mut App) -> Vec<Timed<S::Input>> {
        self.state
            .update(cx, |s, _| {
                std::mem::replace(&mut s.journal, start.then(Vec::new))
            })
            .unwrap_or_default()
    }
    fn time(m: &S) -> f64 {
        m.time()
    }
    fn set_time(m: &mut S, t: f64) {
        m.set_time(t);
    }
    fn advance_to(m: &mut S, t: f64) {
        m.advance_to(t);
    }
    fn apply(m: &mut S, timed: Timed<S::Input>) {
        m.apply(timed);
    }
    fn moving(m: &S) -> bool {
        m.moving()
    }
    fn applies(rule: &Rule, m: &S) -> bool {
        m.applies(rule)
    }
    fn released(m: S) -> S {
        m.released()
    }
    fn parts(&self, m: &S, origin: Point<Pixels>, window: &Window, cx: &App) -> Vec<Part> {
        let (metrics, _) = S::tokens(&cx.theme().parts.pickers);
        let font = elastic_font(window, cx);
        let measure = |t: &str, size: f32| super::text_width(window, &font, t, size);
        let frame = Frame {
            origin,
            width: self.width(cx),
            scale: window.scale_factor(),
            ring: false,
            measure: &measure,
        };
        m.draws(&metrics, &frame)
            .into_iter()
            .map(|d| d.part)
            .collect()
    }
    fn rules(&self, cx: &App) -> (Vec<Rule>, Vec<Rule>) {
        let (m, t) = S::tokens(&cx.theme().parts.pickers);
        let (dm, dt) = (self.spec.derived)(&m);
        (S::rules(&m, &t), S::rules(&dm, &dt))
    }
    fn script(&self, name: &str, _live: &S) -> (S, Path<S::Input>) {
        ((self.spec.fresh)(), (self.spec.path)(name))
    }
    fn value(&self, cx: &App) -> String {
        self.state.read(cx).model.value_text()
    }
    fn graphed(&self) -> (&'static str, &'static str) {
        self.spec.graphed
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
