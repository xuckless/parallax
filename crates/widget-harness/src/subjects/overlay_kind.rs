//! The nine overlay widgets on the harness: one [`Subject`] over [`OverlayKind`], so every widget's page, scripts and
//! report come from one table. Each widget's own file (`popover.rs`, `menu.rs`, ...) is one line that picks its kind.

use std::cell::RefCell;

use parallax::gpui::{
    AnyElement, App, AppContext as _, Entity, IntoElement as _, Pixels, Point, Window,
};
use parallax::widgets::ActiveTheme as _;
use parallax::widgets::overlays::{
    ElasticOverlay, Frame, Input, Key, OverlayKind, OverlayModel, OverlayState,
};
use parallax::widgets::slider::elastic::{Clock, Part, Rule, Timed, elastic_font};

use crate::subject::{DynSubject, PartsHook, Path, Registered, Subject};

/// One overlay widget on the harness.
pub struct OverlaySubject {
    kind: OverlayKind,
    state: Entity<OverlayState>,
    /// The feel the harness is tuning: its model's numbers are the live rows (the element gets them as an override).
    feel: RefCell<OverlayModel>,
}

/// The subject of `kind`.
pub fn boxed(kind: OverlayKind, cx: &mut App) -> Box<dyn DynSubject> {
    let state = cx.new(|cx| OverlayState::new(kind, cx));
    // Popover and menu open once on arrival, so the widget is plainly there (owner: no proper visible widget).
    if matches!(kind, OverlayKind::Popover | OverlayKind::Menu) {
        state.update(cx, |s, cx| s.input(Input::Open(true), cx));
    }
    Registered::boxed(OverlaySubject {
        kind,
        state,
        feel: RefCell::new(OverlayModel::new(kind, false, 0.)),
    })
}

/// A 120 Hz ramp of `make(value)` from `from` to `to` between `t0` and `t1`.
fn ramp(t0: f64, t1: f64, from: f32, to: f32, make: fn(f32) -> Input) -> Path<Input> {
    let steps = ((t1 - t0) * 120.).round().max(1.) as usize;
    (1..=steps)
        .map(|i| {
            let k = i as f64 / steps as f64;
            (t0 + (t1 - t0) * k, make(from + (to - from) * k as f32))
        })
        .collect()
}

/// (name, button) per kind. Add a row here and in [`path`] for another motion.
fn scripts_of(kind: OverlayKind) -> &'static [(&'static str, &'static str)] {
    match kind {
        OverlayKind::Popover => &[
            ("open", "Open"),
            ("close", "Close"),
            ("interrupt", "Interrupted"),
            ("keys", "Keys"),
        ],
        OverlayKind::Menu => &[
            ("open", "Open"),
            ("close", "Close"),
            ("hover", "Hover travel"),
            ("pick", "Pick"),
            ("interrupt", "Interrupted"),
        ],
        OverlayKind::Dialog => &[
            ("open", "Open"),
            ("close", "Close"),
            ("interrupt", "Interrupted"),
            ("trap", "Focus trap"),
        ],
        OverlayKind::Tabs | OverlayKind::TabBar => &[
            ("right", "Next"),
            ("far-right", "Two over"),
            ("left", "Back"),
            ("interrupt", "Interrupted"),
        ],
        OverlayKind::AppBar => &[
            ("collapse", "Collapse"),
            ("expand", "Expand"),
            ("back", "Menu ↔ back"),
        ],
        OverlayKind::BottomAppBar => &[("hide", "Hide"), ("show", "Show"), ("fab", "Action morph")],
        OverlayKind::Drawer => &[
            ("open", "Open"),
            ("close", "Close"),
            ("drag-open", "Drag open"),
            ("fling", "Fling"),
            ("drag-back", "Drag, snap back"),
            ("band", "Band"),
            ("interrupt", "Interrupted"),
        ],
        OverlayKind::FloatingToolbar => &[
            ("show", "Show"),
            ("hide", "Hide"),
            ("pick", "Pick"),
            ("interrupt", "Interrupted"),
        ],
    }
}

/// A script: the flag its model starts with (open; a tab bar's last tab; a bottom bar shown) and its inputs.
fn path(kind: OverlayKind, name: &str) -> (bool, Path<Input>) {
    let at = |t: f64, i: Input| vec![(t, i)];
    let seq = |v: &[(f64, Input)]| v.to_vec();
    let last = if kind == OverlayKind::TabBar { 3 } else { 2 };
    match (kind, name) {
        (
            OverlayKind::Popover
            | OverlayKind::Menu
            | OverlayKind::Dialog
            | OverlayKind::FloatingToolbar
            | OverlayKind::Drawer,
            "open" | "show",
        ) => (false, at(0.1, Input::Open(true))),
        (
            OverlayKind::Popover
            | OverlayKind::Menu
            | OverlayKind::Dialog
            | OverlayKind::FloatingToolbar
            | OverlayKind::Drawer,
            "close" | "hide",
        ) => (true, at(0.1, Input::Open(false))),
        (_, "interrupt") if matches!(kind, OverlayKind::Tabs | OverlayKind::TabBar) => (
            false,
            seq(&[
                (0.1, Input::Pick(last)),
                (0.2, Input::Pick(1)),
                (0.3, Input::Pick(0)),
            ]),
        ),
        (_, "interrupt") => (
            false,
            seq(&[
                (0.1, Input::Open(true)),
                (0.22, Input::Open(false)),
                (0.3, Input::Open(true)),
            ]),
        ),
        (OverlayKind::Popover, "keys") => (
            false,
            seq(&[
                (0.1, Input::Key(Key::Activate)),
                (0.6, Input::Key(Key::TabNext)),
                (0.9, Input::Key(Key::Escape)),
            ]),
        ),
        (OverlayKind::Menu, "hover") => (
            true,
            seq(&[
                (0.1, Input::Hover(Some(0))),
                (0.4, Input::Hover(Some(2))),
                (0.7, Input::Hover(Some(3))),
                (0.9, Input::Hover(Some(1))),
                (1.2, Input::Hover(None)),
            ]),
        ),
        (OverlayKind::Menu, "pick") => (true, at(0.1, Input::Pick(2))),
        (OverlayKind::Dialog, "trap") => (
            true,
            seq(&[
                (0.1, Input::Key(Key::TabNext)),
                (0.3, Input::Key(Key::TabNext)),
                (0.5, Input::Key(Key::TabPrev)),
            ]),
        ),
        (OverlayKind::Tabs | OverlayKind::TabBar, "right") => (false, at(0.1, Input::Pick(1))),
        (OverlayKind::Tabs | OverlayKind::TabBar, "far-right") => {
            (false, at(0.1, Input::Pick(last)))
        }
        (OverlayKind::Tabs | OverlayKind::TabBar, "left") => (true, at(0.1, Input::Pick(0))),
        (OverlayKind::AppBar, "collapse") => (false, ramp(0.1, 0.8, 0., 90., Input::Scroll)),
        (OverlayKind::AppBar, "expand") => (
            (false),
            [
                vec![(0., Input::Scroll(90.))],
                ramp(1., 1.7, 90., 0., Input::Scroll),
            ]
            .concat(),
        ),
        (OverlayKind::AppBar, "back") => (
            false,
            seq(&[(0.1, Input::Open(true)), (0.8, Input::Open(false))]),
        ),
        (OverlayKind::BottomAppBar, "hide") => (true, at(0.1, Input::Scroll(40.))),
        (OverlayKind::BottomAppBar, "show") => (
            true,
            seq(&[(0.1, Input::Scroll(40.)), (0.8, Input::Scroll(0.))]),
        ),
        (OverlayKind::BottomAppBar, "fab") => {
            (true, seq(&[(0.1, Input::Pick(4)), (0.8, Input::Pick(4))]))
        }
        (OverlayKind::Drawer, "drag-open") => (
            false,
            [
                at(0.1, Input::Press(2.)),
                ramp(0.12, 0.45, 2., 200., Input::Move),
                at(0.5, Input::Release),
            ]
            .concat(),
        ),
        (OverlayKind::Drawer, "fling") => (
            false,
            [
                at(0.1, Input::Press(2.)),
                ramp(0.12, 0.22, 2., 70., Input::Move),
                at(0.22, Input::Release),
            ]
            .concat(),
        ),
        (OverlayKind::Drawer, "drag-back") => (
            false,
            [
                at(0.1, Input::Press(2.)),
                ramp(0.12, 0.7, 2., 60., Input::Move),
                at(0.75, Input::Release),
            ]
            .concat(),
        ),
        (OverlayKind::Drawer, "band") => (
            true,
            [
                at(0.1, Input::Press(200.)),
                ramp(0.12, 0.45, 200., 300., Input::Move),
                at(0.6, Input::Release),
            ]
            .concat(),
        ),
        (OverlayKind::FloatingToolbar, "pick") => {
            (true, seq(&[(0.1, Input::Pick(2)), (0.7, Input::Pick(0))]))
        }
        _ => (false, Vec::new()),
    }
}

impl Subject for OverlaySubject {
    type Model = OverlayModel;
    type Input = Input;

    fn name(&self) -> &'static str {
        self.kind.name()
    }
    fn size(&self) -> (f32, f32) {
        self.kind.frame()
    }
    fn scripts(&self) -> &'static [(&'static str, &'static str)] {
        scripts_of(self.kind)
    }
    fn element(&self, hook: PartsHook, _cx: &mut App) -> AnyElement {
        ElasticOverlay::new(&self.state)
            .demo_page()
            .on_parts(hook)
            .into_any_element()
    }
    fn live(&self, cx: &App) -> OverlayModel {
        self.state.read(cx).model.clone()
    }
    fn set_live(&self, model: OverlayModel, clock: Clock, cx: &mut App) {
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
            .update(cx, |s, _| {
                std::mem::replace(&mut s.journal, start.then(Vec::new))
            })
            .unwrap_or_default()
    }
    fn shown(&self, cx: &mut App) {
        // Popover and menu open on arrival, so each visit plays the entrance again (not once at harness start).
        let kind = self.kind;
        if matches!(kind, OverlayKind::Popover | OverlayKind::Menu) {
            self.state.update(cx, |s, cx| {
                let now = s.clock.now(cx);
                let mut model = OverlayModel::new(kind, false, now);
                model.apply(Timed {
                    t: now,
                    input: Input::Open(true),
                });
                s.model = model;
                cx.notify();
            });
        }
    }
    fn time(m: &OverlayModel) -> f64 {
        m.time
    }
    fn set_time(m: &mut OverlayModel, t: f64) {
        m.time = t;
    }
    fn advance_to(m: &mut OverlayModel, t: f64) {
        m.advance_to(t);
    }
    fn apply(m: &mut OverlayModel, timed: Timed<Input>) {
        m.apply(timed);
    }
    fn moving(m: &OverlayModel) -> bool {
        m.moving()
    }
    fn applies(rule: &Rule, m: &OverlayModel) -> bool {
        m.applies(rule)
    }
    fn released(m: OverlayModel) -> OverlayModel {
        m.released()
    }
    fn parts(
        &self,
        m: &OverlayModel,
        origin: Point<Pixels>,
        window: &Window,
        cx: &App,
    ) -> Vec<Part> {
        let font = elastic_font(window, cx);
        let measure = |text: &str, size: f32| super::text_width(window, &font, text, size);
        let content = self.state.read(cx).content.clone();
        m.parts(&Frame {
            origin,
            scale: window.scale_factor(),
            content: &content,
            ring: false,
            measure: &measure,
        })
        .into_iter()
        .map(|p| p.part)
        .collect()
    }
    fn rules(&self, cx: &App) -> (Vec<Rule>, Vec<Rule>) {
        let mut m = OverlayModel::new(self.kind, false, 0.);
        m.adopt(&cx.theme().parts);
        (m.rules(), m.derived().rules())
    }
    fn script(&self, name: &str, live: &OverlayModel) -> (OverlayModel, Path<Input>) {
        let (flag, path) = path(self.kind, name);
        (live.fresh(flag, 0.), path)
    }
    fn value(&self, cx: &App) -> String {
        let m = &self.state.read(cx).model;
        format!("open {} chosen {}", m.open(), m.chosen())
    }
    fn tuning(&self) -> Vec<(&'static str, f32, f32)> {
        let mut feel = self.feel.borrow().clone();
        // Seconds step by 10 ms; spring constants and speeds by larger steps.
        feel.feel()
            .into_iter()
            .map(|(name, v)| {
                let step = if name.ends_with(" s") {
                    0.01
                } else if name.ends_with(" k") {
                    20.
                } else {
                    1.
                };
                (name, *v, step)
            })
            .collect()
    }
    fn tune(&self, row: usize, value: f32, cx: &mut App) {
        if let Some((_, v)) = self.feel.borrow_mut().feel().into_iter().nth(row) {
            *v = value;
        }
        self.state.update(cx, |_, cx| cx.notify());
    }
    fn tuning_text(&self) -> String {
        format!("{:?}", self.feel.borrow().tuning_of())
    }
    fn retune(&self, mut m: OverlayModel) -> OverlayModel {
        m.set_tuning(self.feel.borrow().tuning_of());
        m
    }
    fn graphed(&self) -> (&'static str, &'static str) {
        match self.kind {
            OverlayKind::Popover => ("panel", "action"),
            OverlayKind::Menu => ("hover", "panel"),
            OverlayKind::Dialog => ("panel", "scrim"),
            OverlayKind::Tabs => ("indicator", "tab"),
            OverlayKind::TabBar => ("indicator", "bar"),
            OverlayKind::AppBar => ("bar", "title"),
            OverlayKind::BottomAppBar => ("bar", "fab"),
            OverlayKind::Drawer => ("panel", "indicator"),
            OverlayKind::FloatingToolbar => ("indicator", "bar"),
        }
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
