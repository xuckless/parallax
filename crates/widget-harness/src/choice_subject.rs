//! One generic [`Subject`] over every choice widget's [`Motion`] model (checkbox, radio, segmented control, button
//! group, split button, spin button): each subject file is only a [`Spec`] of its own tables (name, scripts, element,
//! parts, rules, feel rows). The state, clock, journal and disabled flag are [`ChoiceState`]'s.

use std::cell::Cell;

use parallax::gpui::{AnyElement, App, AppContext as _, Entity, Pixels, Point, Window};
use parallax::widgets::choice_kit::{ChoiceState, Motion};
use parallax::widgets::slider::elastic::{Clock, Part, Rule, Timed};

use crate::subject::{PartsHook, Path, Subject};

/// A tuning row: name, read, write, step. Add a row to tune another number live.
pub type Row<T> = (&'static str, fn(&T) -> f32, fn(&mut T, f32), f32);

/// What a widget gives the harness. Plain data and functions: no state.
pub struct Spec<M: Motion> {
    /// Its name in the picker.
    pub name: &'static str,
    /// The widget's box on the stage, logical px.
    pub size: (f32, f32),
    /// Scripted motions: (name, button label).
    pub scripts: &'static [(&'static str, &'static str)],
    /// The live element over `state`, with the tuning and the parts hook.
    pub element: fn(&Entity<ChoiceState<M>>, M::Tuning, PartsHook) -> AnyElement,
    /// Its parts drawn at `origin`.
    pub parts: fn(&M, Point<Pixels>, &Window, &App) -> Vec<Part>,
    /// Its geometry rows as set (given the live tuning), and as derived.
    pub rules: fn(&App, M::Tuning) -> (Vec<Rule>, Vec<Rule>),
    /// A script's start model (at rest, from the live one) and path.
    pub script: fn(&str, &M) -> (M, Path<M::Input>),
    /// The tuning rows.
    pub rows: &'static [Row<M::Tuning>],
    /// The graphs' (body, detail) part names.
    pub graphed: (&'static str, &'static str),
    /// The value for notes.
    pub value: fn(&M) -> String,
    /// Report rules beyond the shared ones (each string is one problem).
    pub checks: fn(&[Part]) -> Vec<String>,
    /// Named variants (a button group's modes): (names, model for variant `i` at time 0).
    pub variants: &'static [&'static str],
    /// The model of variant `i`, from the live one.
    pub variant: fn(usize, &M) -> M,
}

/// A choice widget on the harness.
pub struct ChoiceSubject<M: Motion> {
    /// The live state.
    pub state: Entity<ChoiceState<M>>,
    tuning: Cell<M::Tuning>,
    shown: Cell<usize>,
    spec: Spec<M>,
}

impl<M: Motion> ChoiceSubject<M> {
    /// A subject over `state`, with the feel `tuning`.
    pub fn new(spec: Spec<M>, state: Entity<ChoiceState<M>>, tuning: M::Tuning) -> Self {
        Self {
            state,
            tuning: Cell::new(tuning),
            shown: Cell::new(0),
            spec,
        }
    }
}

impl<M: Motion> Subject for ChoiceSubject<M> {
    type Model = M;
    type Input = M::Input;

    fn name(&self) -> &'static str {
        self.spec.name
    }
    fn size(&self) -> (f32, f32) {
        self.spec.size
    }
    fn scripts(&self) -> &'static [(&'static str, &'static str)] {
        self.spec.scripts
    }
    fn element(&self, hook: PartsHook, _cx: &mut App) -> AnyElement {
        (self.spec.element)(&self.state, self.tuning.get(), hook)
    }
    fn live(&self, cx: &App) -> M {
        self.state.read(cx).model.clone()
    }
    fn set_live(&self, model: M, clock: Clock, cx: &mut App) {
        self.state.update(cx, |s, cx| {
            s.model = model;
            s.clock = clock;
            cx.notify();
        });
    }
    fn clock(&self, cx: &App) -> Clock {
        self.state.read(cx).clock
    }
    fn journal(&self, start: bool, cx: &mut App) -> Vec<Timed<M::Input>> {
        self.state
            .update(cx, |s, _| {
                std::mem::replace(&mut s.journal, start.then(Vec::new))
            })
            .unwrap_or_default()
    }
    fn time(m: &M) -> f64 {
        m.time()
    }
    fn set_time(m: &mut M, t: f64) {
        m.set_time(t);
    }
    fn advance_to(m: &mut M, t: f64) {
        m.advance_to(t);
    }
    fn apply(m: &mut M, timed: Timed<M::Input>) {
        m.apply(timed);
    }
    fn moving(m: &M) -> bool {
        m.moving()
    }
    fn applies(rule: &Rule, m: &M) -> bool {
        m.applies(rule)
    }
    fn released(m: M) -> M {
        m.released()
    }
    fn parts(&self, m: &M, origin: Point<Pixels>, window: &Window, cx: &App) -> Vec<Part> {
        (self.spec.parts)(m, origin, window, cx)
    }
    fn rules(&self, cx: &App) -> (Vec<Rule>, Vec<Rule>) {
        (self.spec.rules)(cx, self.tuning.get())
    }
    fn checks(&self, parts: &[Part]) -> Vec<String> {
        (self.spec.checks)(parts)
    }
    fn script(&self, name: &str, live: &M) -> (M, Path<M::Input>) {
        (self.spec.script)(name, live)
    }
    fn value(&self, cx: &App) -> String {
        (self.spec.value)(&self.state.read(cx).model)
    }
    fn tuning(&self) -> Vec<(&'static str, f32, f32)> {
        let t = self.tuning.get();
        self.spec
            .rows
            .iter()
            .map(|(name, get, _, step)| (*name, get(&t), *step))
            .collect()
    }
    fn tune(&self, row: usize, value: f32, cx: &mut App) {
        let mut t = self.tuning.get();
        if let Some((_, _, set, _)) = self.spec.rows.get(row) {
            set(&mut t, value);
        }
        self.tuning.set(t);
        self.state.update(cx, |s, _| s.model.set_tuning(t));
    }
    fn tuning_text(&self) -> String {
        format!("{:?}", self.tuning.get())
    }
    fn retune(&self, mut m: M) -> M {
        m.set_tuning(self.tuning.get());
        m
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
    fn variants(&self) -> &'static [&'static str] {
        self.spec.variants
    }
    fn set_variant(&self, i: usize, cx: &mut App) {
        self.shown.set(i);
        self.state.update(cx, |s, cx| {
            s.model = (self.spec.variant)(i, &s.model);
            cx.notify();
        });
    }
    fn variant(&self) -> usize {
        self.shown.get()
    }
}

/// Builds a state entity: `make` builds the model at the clock's time.
pub fn state<M: Motion>(
    cx: &mut App,
    make: impl FnOnce(f64) -> M + 'static,
) -> Entity<ChoiceState<M>> {
    cx.new(|cx| ChoiceState::new(make, cx))
}

/// A pointer tap: down at `t`, up 80 ms later.
pub fn tap<I: Copy>(t: f64, down: I, up: I) -> [(f64, I); 2] {
    [(t, down), (t + 0.08, up)]
}

/// A problem string for each of `pairs` (inner, outer) drawn whose centres differ by more than half a pixel, on
/// either axis: the shared "centred in" check of the choice widgets.
pub fn centred(parts: &[Part], pairs: &[(&str, &str)]) -> Vec<String> {
    let find = |name: &str| parts.iter().find(|p| p.name == name && p.opacity > 0.);
    let mid = |p: &Part| {
        (
            p.bounds.origin.x + p.bounds.size.width / 2.,
            p.bounds.origin.y + p.bounds.size.height / 2.,
        )
    };
    let mut out = Vec::new();
    for (inner, outer) in pairs {
        if let (Some(a), Some(b)) = (find(inner), find(outer)) {
            let (a, b) = (mid(a), mid(b));
            for (axis, d) in [("x", a.0 - b.0), ("y", a.1 - b.1)] {
                if d.abs() > 0.5 {
                    out.push(format!(
                        "{inner} off-centre in {outer} by {d:+.2} px ({axis})"
                    ));
                }
            }
        }
    }
    out
}
