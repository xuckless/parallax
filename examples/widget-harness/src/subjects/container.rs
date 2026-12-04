//! One adapter for every container widget: a [`Spec`] says what is particular to a widget (its element, parts,
//! rules and scripts); everything else (the clock, journal, replay, released) is the same for all of them because
//! they share one state type, `ContainerState<M>`.

use std::cell::RefCell;
use std::marker::PhantomData;

use parallax::widgets::containers::kit::Row;

use parallax::gpui::{AnyElement, App, AppContext as _, Entity, Pixels, Point, Window};
use parallax::widgets::containers::kit::{
    Act, Clock, ContainerState, Motion, Part, Rule, Timed, applies,
};

use crate::subject::{DynSubject, PartsHook, Path, Registered, Subject};

/// A container widget on the harness.
pub trait Spec: 'static {
    /// Its motion model.
    type M: Motion + std::fmt::Debug;
    /// Picker name (notes folder: lower-cased).
    const NAME: &'static str;
    /// The widget's box, logical px.
    const SIZE: (f32, f32);
    /// Scripted motions: (name, button).
    const SCRIPTS: &'static [(&'static str, &'static str)];
    /// The first live model.
    fn model(cx: &App) -> Self::M;
    /// The live element.
    /// `tuned` is the harness's live tuning (the instance override).
    fn element(
        state: &Entity<ContainerState<Self::M>>,
        hook: PartsHook,
        tuned: &Self::M,
        cx: &mut App,
    ) -> AnyElement;
    /// The parts of `m` at `origin`, device px.
    fn parts(m: &Self::M, origin: Point<Pixels>, window: &Window, cx: &App) -> Vec<Part>;
    /// The geometry rows as set and as derived.
    fn rules(cx: &App) -> (Vec<Rule>, Vec<Rule>);
    /// A script's start model (at rest) and path.
    fn script(name: &str, live: &Self::M) -> (Self::M, Path<Act<<Self::M as Motion>::Own>>);
    /// Whether `rule` holds now (default: rows for rest hold when nothing moves).
    fn applies(rule: &Rule, m: &Self::M) -> bool {
        applies(rule, !m.moving())
    }
    /// The first graphed part names (body, detail).
    const GRAPHED: (&'static str, &'static str) = ("", "");
    /// The feel's live rows. Add a row to tune another number.
    const ROWS: &'static [Row<Self::M>];
    /// Copies `from`'s tuning onto `to`.
    fn copy_tuning(from: &Self::M, to: &mut Self::M);
}

/// The adapter.
pub struct Adapter<W: Spec> {
    state: Entity<ContainerState<W::M>>,
    tuned: RefCell<W::M>,
    _w: PhantomData<W>,
}

/// The registry constructor body for `W`.
pub fn boxed<W: Spec>(cx: &mut App) -> Box<dyn DynSubject> {
    let model = W::model(cx);
    Registered::boxed(Adapter::<W> {
        tuned: RefCell::new(model.clone()),
        state: cx.new(|cx| ContainerState::new(model, cx)),
        _w: PhantomData,
    })
}

/// Pointer path helpers: `Act` values at times, in the widget's local px.
pub mod path {
    use parallax::widgets::containers::kit::{Act, Ptr};

    /// Down at `from`, moves at 120 Hz to `to` by `t1`, up at `t1 + hold`.
    pub fn drag<I>(
        t0: f64,
        t1: f64,
        from: (f32, f32),
        to: (f32, f32),
        hold: f64,
    ) -> Vec<(f64, Act<I>)> {
        let steps = ((t1 - t0) * 120.).round().max(1.) as usize;
        let mut out = vec![(t0, Act::Ptr(Ptr::Down(from.0, from.1)))];
        for i in 1..=steps {
            let k = i as f32 / steps as f32;
            let at = t0 + (t1 - t0) * f64::from(k);
            out.push((
                at,
                Act::Ptr(Ptr::Move(
                    from.0 + (to.0 - from.0) * k,
                    from.1 + (to.1 - from.1) * k,
                )),
            ));
        }
        out.push((t1 + hold, Act::Ptr(Ptr::Up)));
        out
    }

    /// A press and release at `at`.
    pub fn tap<I>(t0: f64, t1: f64, at: (f32, f32)) -> Vec<(f64, Act<I>)> {
        vec![
            (t0, Act::Ptr(Ptr::Down(at.0, at.1))),
            (t1, Act::Ptr(Ptr::Up)),
        ]
    }
}

impl<W: Spec> Subject for Adapter<W> {
    type Model = W::M;
    type Input = Act<<W::M as Motion>::Own>;

    fn name(&self) -> &'static str {
        W::NAME
    }
    fn size(&self) -> (f32, f32) {
        W::SIZE
    }
    fn scripts(&self) -> &'static [(&'static str, &'static str)] {
        W::SCRIPTS
    }
    fn element(&self, hook: PartsHook, cx: &mut App) -> AnyElement {
        W::element(&self.state, hook, &self.tuned.borrow(), cx)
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
    fn released(mut m: W::M) -> W::M {
        m.released();
        m
    }
    fn parts(&self, m: &W::M, origin: Point<Pixels>, window: &Window, cx: &App) -> Vec<Part> {
        W::parts(m, origin, window, cx)
    }
    fn rules(&self, cx: &App) -> (Vec<Rule>, Vec<Rule>) {
        W::rules(cx)
    }
    fn script(&self, name: &str, live: &W::M) -> (W::M, Path<Self::Input>) {
        W::script(name, live)
    }
    fn graphed(&self) -> (&'static str, &'static str) {
        W::GRAPHED
    }
    fn tuning(&self) -> Vec<(&'static str, f32, f32)> {
        let t = self.tuned.borrow();
        W::ROWS
            .iter()
            .map(|(name, get, _, step)| (*name, get(&t), *step))
            .collect()
    }
    fn tune(&self, row: usize, value: f32, cx: &mut App) {
        if let Some((_, _, set, _)) = W::ROWS.get(row) {
            set(&mut self.tuned.borrow_mut(), value);
        }
        let tuned = self.tuned.borrow();
        self.state
            .update(cx, |s, _| W::copy_tuning(&tuned, &mut s.model));
    }
    fn tuning_text(&self) -> String {
        W::ROWS
            .iter()
            .map(|(name, get, _, _)| format!("{name} {:.3}", get(&self.tuned.borrow())))
            .collect::<Vec<_>>()
            .join(", ")
    }
    fn retune(&self, mut m: W::M) -> W::M {
        W::copy_tuning(&self.tuned.borrow(), &mut m);
        m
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
