//! The feedback widgets' one [`Subject`]: each widget gives a small [`Widget`] (its element, parts, rules and scripts)
//! and [`Gen`] does the rest, since every feedback model is a [`Motion`] in a [`Live`] state.

use std::cell::Cell;

use parallax::gpui::{AnyElement, App, AppContext as _, Entity, Pixels, Point, Window};
use parallax::widgets::feedback::{Live, Motion};
use parallax::widgets::slider::elastic::{Clock, Part, Rule, Timed};

use crate::subject::{DynSubject, PartsHook, Path, Registered, Subject};

/// One feedback widget on the harness. Add a file per widget that implements this and calls [`boxed`].
pub trait Widget: 'static {
    /// Its motion model.
    type M: Motion;
    /// Name in the picker.
    fn name(&self) -> &'static str;
    /// Its box on the stage, logical px.
    fn size(&self) -> (f32, f32);
    /// Scripted motions: (name, button).
    fn scripts(&self) -> &'static [(&'static str, &'static str)];
    /// A model at rest at time `t`.
    fn start(&self, t: f64) -> Self::M;
    /// The live element over `state`.
    fn element(&self, state: &Entity<Live<Self::M>>, hook: PartsHook, cx: &mut App) -> AnyElement;
    /// Drawn parts of `m` at `origin`.
    fn parts(&self, m: &Self::M, origin: Point<Pixels>, window: &Window, cx: &App) -> Vec<Part>;
    /// Geometry rows as set and as derived.
    fn rules(&self, cx: &App) -> (Vec<Rule>, Vec<Rule>);
    /// Whether a rule holds now.
    fn applies(rule: &Rule, m: &Self::M) -> bool;
    /// A script: its starting model (at rest) and inputs.
    fn script(&self, name: &str, live: &Self::M) -> (Self::M, Path<<Self::M as Motion>::Input>);
    /// Extra alignment checks on drawn parts.
    fn checks(&self, _parts: &[Part]) -> Vec<String> {
        Vec::new()
    }
    /// The live model let go (no pointer holds it).
    fn released(m: Self::M) -> Self::M {
        m
    }
    /// The value for notes.
    fn value(&self, _m: &Self::M) -> String {
        String::new()
    }
}

/// The subject over a [`Widget`].
pub struct Gen<W: Widget> {
    widget: W,
    state: Entity<Live<W::M>>,
    disabled: Cell<bool>,
}

/// Registers `widget`: the subject constructors call this.
pub fn boxed<W: Widget>(widget: W, cx: &mut App) -> Box<dyn DynSubject> {
    let state = cx.new(|_| Live::new(|t| widget.start(t)));
    Registered::boxed(Gen {
        widget,
        state,
        disabled: Cell::new(false),
    })
}

impl<W: Widget> Subject for Gen<W> {
    type Model = W::M;
    type Input = <W::M as Motion>::Input;

    fn name(&self) -> &'static str {
        self.widget.name()
    }
    fn size(&self) -> (f32, f32) {
        self.widget.size()
    }
    fn scripts(&self) -> &'static [(&'static str, &'static str)] {
        self.widget.scripts()
    }
    fn element(&self, hook: PartsHook, cx: &mut App) -> AnyElement {
        self.widget.element(&self.state, hook, cx)
    }
    fn live(&self, cx: &App) -> W::M {
        self.state.read(cx).model.clone()
    }
    fn set_live(&self, model: W::M, clock: Clock, cx: &mut App) {
        self.state.update(cx, |s, cx| {
            s.model = model;
            s.clock = clock;
            cx.notify();
        });
    }
    fn clock(&self, cx: &App) -> Clock {
        self.state.read(cx).clock
    }
    fn journal(&self, start: bool, cx: &mut App) -> Vec<Timed<Self::Input>> {
        self.state
            .update(cx, |s, _| {
                std::mem::replace(&mut s.journal, start.then(Vec::new))
            })
            .unwrap_or_default()
    }
    fn time(m: &W::M) -> f64 {
        m.time()
    }
    fn set_time(m: &mut W::M, t: f64) {
        m.set_time(t);
    }
    fn advance_to(m: &mut W::M, t: f64) {
        m.advance_to(t);
    }
    fn apply(m: &mut W::M, timed: Timed<Self::Input>) {
        m.apply(timed);
    }
    fn moving(m: &W::M) -> bool {
        m.moving()
    }
    fn applies(rule: &Rule, m: &W::M) -> bool {
        W::applies(rule, m)
    }
    fn released(m: W::M) -> W::M {
        W::released(m)
    }
    fn parts(&self, m: &W::M, origin: Point<Pixels>, window: &Window, cx: &App) -> Vec<Part> {
        self.widget.parts(m, origin, window, cx)
    }
    fn rules(&self, cx: &App) -> (Vec<Rule>, Vec<Rule>) {
        self.widget.rules(cx)
    }
    fn checks(&self, parts: &[Part]) -> Vec<String> {
        self.widget.checks(parts)
    }
    fn script(&self, name: &str, live: &W::M) -> (W::M, Path<Self::Input>) {
        self.widget.script(name, live)
    }
    fn value(&self, cx: &App) -> String {
        self.widget.value(&self.state.read(cx).model)
    }
    fn toggle_disabled(&self, cx: &mut App) {
        let off = !self.disabled.get();
        self.disabled.set(off);
        self.state.update(cx, |s, cx| {
            s.disabled = off;
            cx.notify();
        });
    }
    fn disabled(&self, _cx: &App) -> bool {
        self.disabled.get()
    }
}
