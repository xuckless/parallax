//! A widget on the harness: one [`Subject`] per widget, so recording, replay, the timeline, justify and the report
//! work the same for every one.
//!
//! To add a widget:
//! 1. Write `src/subjects/<widget>.rs` with a `pub fn new(window: &mut Window, cx: &mut App) -> Box<dyn DynSubject>`
//!    that returns `Registered::boxed(YourSubject { .. })`, where `YourSubject` implements [`Subject`] (copy
//!    `subjects/switch.rs`: the shortest full one).
//! 2. Add ONE line, `<widget>,`, to the `subjects!` table in `src/subjects/mod.rs`.
//!
//! The model is the widget's pure motion model (`advance_to(t)`, `apply(Timed<Input>)`); the parts are its drawn
//! rectangles in device px from its own parts function; the rules are its geometry table, as set and as derived.

use std::any::Any;
use std::rc::Rc;

use parallax::gpui::{AnyElement, App, Pixels, Point, Window};
use parallax::widgets::slider::elastic::{Clock, Part, Rule, Timed};

/// The parts hook a subject's element calls each paint with its drawn parts (device px).
pub type PartsHook = Box<dyn Fn(&[Part], &mut Window, &mut App)>;

/// A scripted pointer path: (seconds from start, input).
pub type Path<I> = Vec<(f64, I)>;

/// One widget on the harness. Implement it, then register the subject (module doc).
pub trait Subject: 'static {
    /// The widget's motion model.
    type Model: Clone + 'static;
    /// One input to the model.
    type Input: Copy + 'static;

    /// Its name in the picker; lower-cased, its notes folder.
    fn name(&self) -> &'static str;
    /// The widget's box on the stage, logical px (width, height).
    fn size(&self) -> (f32, f32);
    /// Its scripted motions: (name, button label).
    fn scripts(&self) -> &'static [(&'static str, &'static str)];
    /// The live element, reporting its parts through `hook`.
    fn element(&self, hook: PartsHook, cx: &mut App) -> AnyElement;

    /// The live model.
    fn live(&self, cx: &App) -> Self::Model;
    /// Puts `model` on the live widget, on `clock`.
    fn set_live(&self, model: Self::Model, clock: Clock, cx: &mut App);
    /// The live widget's clock.
    fn clock(&self, cx: &App) -> Clock;
    /// Starts recording inputs (`start`) or stops; returns what was recorded.
    fn journal(&self, start: bool, cx: &mut App) -> Vec<Timed<Self::Input>>;

    /// The model's clock time.
    fn time(m: &Self::Model) -> f64;
    /// Sets it (going live again).
    fn set_time(m: &mut Self::Model, t: f64);
    /// Steps it to `t`.
    fn advance_to(m: &mut Self::Model, t: f64);
    /// Applies one input.
    fn apply(m: &mut Self::Model, timed: Timed<Self::Input>);
    /// Whether anything still moves.
    fn moving(m: &Self::Model) -> bool;
    /// Whether a geometry row holds now.
    fn applies(rule: &Rule, m: &Self::Model) -> bool;
    /// The live model let go (no pointer holds it), kept while a recording replays.
    fn released(m: Self::Model) -> Self::Model {
        m
    }

    /// The parts of `m` drawn at `origin` (logical px), device px.
    fn parts(&self, m: &Self::Model, origin: Point<Pixels>, window: &Window, cx: &App)
    -> Vec<Part>;
    /// The geometry rows as set, and as derived from their base (same order).
    fn rules(&self, cx: &App) -> (Vec<Rule>, Vec<Rule>);
    /// Report rules on drawn parts beyond the shared ones (timeline::check). Each string is one problem.
    fn checks(&self, _parts: &[Part]) -> Vec<String> {
        Vec::new()
    }
    /// The model a script starts from (at rest, from the live one) and its path.
    fn script(&self, name: &str, live: &Self::Model) -> (Self::Model, Path<Self::Input>);

    /// The value, for notes (e.g. "64" or "on").
    fn value(&self, _cx: &App) -> String {
        String::new()
    }
    /// The feel's live rows: (name, value, step).
    fn tuning(&self) -> Vec<(&'static str, f32, f32)> {
        Vec::new()
    }
    /// Sets tuning row `row` to `value`, on the live widget too.
    fn tune(&self, _row: usize, _value: f32, _cx: &mut App) {}
    /// The feel, for notes.
    fn tuning_text(&self) -> String {
        String::new()
    }
    /// `m` with the subject's current tuning (replays use it).
    fn retune(&self, m: Self::Model) -> Self::Model {
        m
    }
    /// The graphs' parts: (body, detail). The body is graphed by x, width, height and velocity; the detail by x.
    fn graphed(&self) -> (&'static str, &'static str) {
        ("", "")
    }
    /// The detail's x for a model, device px, when it is not a part (e.g. where a colour is). None: the part's.
    fn detail_x(&self, _m: &Self::Model, _parts: &[Part]) -> Option<f32> {
        None
    }
    /// The page just came on screen: a widget that shows itself by moving (a popover opening) plays that again.
    fn shown(&self, _cx: &mut App) {}
    /// Toggles the disabled state (X), if the widget has one.
    fn toggle_disabled(&self, _cx: &mut App) {}
    /// Whether it is disabled.
    fn disabled(&self, _cx: &App) -> bool {
        false
    }
    /// Named variants the owner can switch between (side panel), e.g. a button's looks.
    fn variants(&self) -> &'static [&'static str] {
        &[]
    }
    /// Shows variant `i`.
    fn set_variant(&self, _i: usize, _cx: &mut App) {}
    /// The variant shown.
    fn variant(&self) -> usize {
        0
    }
}

/// A model of any subject.
pub struct Model(Box<dyn AnyModel>);

impl Clone for Model {
    fn clone(&self) -> Self {
        Model(self.0.clone_box())
    }
}

impl std::fmt::Debug for Model {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "Model(t = {})", self.time())
    }
}

impl Model {
    pub fn time(&self) -> f64 {
        self.0.time()
    }
    pub fn set_time(&mut self, t: f64) {
        self.0.set_time(t)
    }
    pub fn advance_to(&mut self, t: f64) {
        self.0.advance_to(t)
    }
    pub fn apply(&mut self, timed: Timed<Act>) {
        self.0.apply(timed)
    }
    pub fn moving(&self) -> bool {
        self.0.moving()
    }
    pub fn applies(&self, rule: &Rule) -> bool {
        self.0.applies(rule)
    }
}

/// An input of any subject.
#[derive(Clone)]
pub struct Act(Rc<dyn Any>);

impl std::fmt::Debug for Act {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "Act")
    }
}

trait AnyModel {
    fn clone_box(&self) -> Box<dyn AnyModel>;
    fn time(&self) -> f64;
    fn set_time(&mut self, t: f64);
    fn advance_to(&mut self, t: f64);
    fn apply(&mut self, timed: Timed<Act>);
    fn moving(&self) -> bool;
    fn applies(&self, rule: &Rule) -> bool;
    fn as_any(&self) -> &dyn Any;
}

struct Typed<S: Subject>(S::Model);

impl<S: Subject> AnyModel for Typed<S> {
    fn clone_box(&self) -> Box<dyn AnyModel> {
        Box::new(Typed::<S>(self.0.clone()))
    }
    fn time(&self) -> f64 {
        S::time(&self.0)
    }
    fn set_time(&mut self, t: f64) {
        S::set_time(&mut self.0, t)
    }
    fn advance_to(&mut self, t: f64) {
        S::advance_to(&mut self.0, t)
    }
    fn apply(&mut self, timed: Timed<Act>) {
        // Another subject's input is ignored.
        if let Some(input) = timed.input.0.downcast_ref::<S::Input>() {
            S::apply(
                &mut self.0,
                Timed {
                    t: timed.t,
                    input: *input,
                },
            );
        }
    }
    fn moving(&self) -> bool {
        S::moving(&self.0)
    }
    fn applies(&self, rule: &Rule) -> bool {
        S::applies(rule, &self.0)
    }
    fn as_any(&self) -> &dyn Any {
        &self.0
    }
}

/// A subject behind one type the harness holds (see [`Registered`]).
pub trait DynSubject {
    fn name(&self) -> &'static str;
    fn size(&self) -> (f32, f32);
    fn scripts(&self) -> &'static [(&'static str, &'static str)];
    fn element(&self, hook: PartsHook, cx: &mut App) -> AnyElement;
    fn live(&self, cx: &App) -> Model;
    fn set_live(&self, model: Model, clock: Clock, cx: &mut App);
    fn clock(&self, cx: &App) -> Clock;
    fn journal(&self, start: bool, cx: &mut App) -> Vec<Timed<Act>>;
    fn released(&self, m: Model) -> Model;
    fn parts(&self, m: &Model, origin: Point<Pixels>, window: &Window, cx: &App) -> Vec<Part>;
    fn rules(&self, cx: &App) -> (Vec<Rule>, Vec<Rule>);
    fn checks(&self, parts: &[Part]) -> Vec<String>;
    fn script(&self, name: &str, live: &Model) -> Option<(Model, Path<Act>)>;
    fn value(&self, cx: &App) -> String;
    fn tuning(&self) -> Vec<(&'static str, f32, f32)>;
    fn tune(&self, row: usize, value: f32, cx: &mut App);
    fn tuning_text(&self) -> String;
    fn retune(&self, m: Model) -> Model;
    fn graphed(&self) -> (&'static str, &'static str);
    fn detail_x(&self, m: &Model, parts: &[Part]) -> Option<f32>;
    fn shown(&self, cx: &mut App);
    fn toggle_disabled(&self, cx: &mut App);
    fn disabled(&self, cx: &App) -> bool;
    fn variants(&self) -> &'static [&'static str];
    fn set_variant(&self, i: usize, cx: &mut App);
    fn variant(&self) -> usize;
}

/// Wraps a [`Subject`] as a [`DynSubject`].
pub struct Registered<S: Subject>(pub S);

impl<S: Subject> Registered<S> {
    pub fn boxed(subject: S) -> Box<dyn DynSubject> {
        Box::new(Registered(subject))
    }

    fn typed(m: &Model) -> Option<&S::Model> {
        m.0.as_any().downcast_ref::<S::Model>()
    }

    fn wrap(m: S::Model) -> Model {
        Model(Box::new(Typed::<S>(m)))
    }
}

impl<S: Subject> DynSubject for Registered<S> {
    fn name(&self) -> &'static str {
        self.0.name()
    }
    fn size(&self) -> (f32, f32) {
        self.0.size()
    }
    fn scripts(&self) -> &'static [(&'static str, &'static str)] {
        self.0.scripts()
    }
    fn element(&self, hook: PartsHook, cx: &mut App) -> AnyElement {
        self.0.element(hook, cx)
    }
    fn live(&self, cx: &App) -> Model {
        Self::wrap(self.0.live(cx))
    }
    fn set_live(&self, model: Model, clock: Clock, cx: &mut App) {
        if let Some(m) = Self::typed(&model) {
            self.0.set_live(m.clone(), clock, cx);
        }
    }
    fn clock(&self, cx: &App) -> Clock {
        self.0.clock(cx)
    }
    fn journal(&self, start: bool, cx: &mut App) -> Vec<Timed<Act>> {
        self.0
            .journal(start, cx)
            .into_iter()
            .map(|i| Timed {
                t: i.t,
                input: Act(Rc::new(i.input)),
            })
            .collect()
    }
    fn released(&self, m: Model) -> Model {
        match Self::typed(&m) {
            Some(typed) => Self::wrap(S::released(typed.clone())),
            None => m,
        }
    }
    fn parts(&self, m: &Model, origin: Point<Pixels>, window: &Window, cx: &App) -> Vec<Part> {
        Self::typed(m).map_or_else(Vec::new, |m| self.0.parts(m, origin, window, cx))
    }
    fn rules(&self, cx: &App) -> (Vec<Rule>, Vec<Rule>) {
        self.0.rules(cx)
    }
    fn checks(&self, parts: &[Part]) -> Vec<String> {
        self.0.checks(parts)
    }
    fn script(&self, name: &str, live: &Model) -> Option<(Model, Path<Act>)> {
        let live = Self::typed(live)?;
        let (start, path) = self.0.script(name, live);
        let path = path
            .into_iter()
            .map(|(t, i)| (t, Act(Rc::new(i))))
            .collect();
        Some((Self::wrap(self.0.retune(start)), path))
    }
    fn value(&self, cx: &App) -> String {
        self.0.value(cx)
    }
    fn tuning(&self) -> Vec<(&'static str, f32, f32)> {
        self.0.tuning()
    }
    fn tune(&self, row: usize, value: f32, cx: &mut App) {
        self.0.tune(row, value, cx)
    }
    fn tuning_text(&self) -> String {
        self.0.tuning_text()
    }
    fn retune(&self, m: Model) -> Model {
        match Self::typed(&m) {
            Some(typed) => Self::wrap(self.0.retune(typed.clone())),
            None => m,
        }
    }
    fn graphed(&self) -> (&'static str, &'static str) {
        self.0.graphed()
    }
    fn detail_x(&self, m: &Model, parts: &[Part]) -> Option<f32> {
        Self::typed(m).and_then(|m| self.0.detail_x(m, parts))
    }
    fn shown(&self, cx: &mut App) {
        self.0.shown(cx)
    }
    fn toggle_disabled(&self, cx: &mut App) {
        self.0.toggle_disabled(cx)
    }
    fn disabled(&self, cx: &App) -> bool {
        self.0.disabled(cx)
    }
    fn variants(&self) -> &'static [&'static str] {
        self.0.variants()
    }
    fn set_variant(&self, i: usize, cx: &mut App) {
        self.0.set_variant(i, cx)
    }
    fn variant(&self) -> usize {
        self.0.variant()
    }
}
