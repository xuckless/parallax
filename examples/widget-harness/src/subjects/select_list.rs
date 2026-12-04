//! The elastic select list on the harness: an always-open listbox with one travelling highlight and check.

use std::cell::Cell;

use parallax::gpui::{AnyElement, App, AppContext as _, Entity, IntoElement as _, Pixels, Point, Window};
use parallax::widgets::ActiveTheme as _;
use parallax::widgets::select::elastic::{
    self as el, ListFrame, ListIn, ListMetrics, ListModel, ListTarget, ListTuning, Shown,
};
use parallax::widgets::select::elastic_list::{ElasticListState, ElasticSelectList, list_height};
use parallax::widgets::select_list::SelectItem;
use parallax::widgets::slider::elastic::{Clock, Part, Rule, Timed};

use super::select::FRUIT;
use crate::subject::{DynSubject, Path, PartsHook, Registered, Subject};

pub struct ListSubject {
    state: Entity<ElasticListState>,
    tuning: Cell<ListTuning>,
}

pub fn new(_window: &mut Window, cx: &mut App) -> Box<dyn DynSubject> {
    let state = cx.new(|cx| {
        ElasticListState::new(FRUIT.iter().map(|f| SelectItem::new(*f)).collect(), Some(2), cx)
    });
    Registered::boxed(ListSubject {
        state,
        tuning: Cell::new(ListTuning::calm()),
    })
}

fn target(active: Option<usize>, selected: Option<usize>) -> ListTarget {
    ListTarget {
        open: true,
        active,
        selected,
        shown: Shown::from_fn(FRUIT.len(), |_| true),
    }
}

/// Script name → (start target, inputs). Add a row for another motion.
fn path(name: &str) -> (ListTarget, Path<ListIn>) {
    let show = |a, s| ListIn::Show(target(a, s));
    match name {
        "move" => (target(Some(2), Some(2)), vec![(0.1, show(Some(3), Some(2))), (0.4, show(Some(4), Some(2)))]),
        "pick" => (target(Some(2), Some(2)), vec![(0.1, show(Some(5), Some(2))), (0.3, show(Some(5), Some(5)))]),
        "scroll" => (target(Some(0), Some(0)), vec![(0.1, show(Some(9), Some(0))), (0.9, show(Some(0), Some(0)))]),
        "appear" => (
            ListTarget { active: None, selected: None, ..target(None, None) },
            vec![(0.1, show(Some(1), None))],
        ),
        "interrupt" => (target(Some(2), Some(2)), vec![(0.1, show(Some(6), Some(2))), (0.18, show(Some(1), Some(2)))]),
        _ => (target(Some(2), Some(2)), Vec::new()),
    }
}

type Row = (&'static str, fn(&ListTuning) -> f32, fn(&mut ListTuning, f32), f32);
const ROWS: [Row; 2] = [
    ("row k", |t| t.row.0.0, |t, v| t.row.0.0 = v, 50.),
    ("row c", |t| t.row.0.1, |t, v| t.row.0.1 = v, 2.),
];

impl Subject for ListSubject {
    type Model = ListModel;
    type Input = ListIn;

    fn name(&self) -> &'static str {
        "Select list"
    }
    fn size(&self) -> (f32, f32) {
        (300., list_height(&ListMetrics::DESIGN, 6))
    }
    fn scripts(&self) -> &'static [(&'static str, &'static str)] {
        &[
            ("move", "Move highlight"),
            ("pick", "Pick"),
            ("scroll", "Scroll to end"),
            ("appear", "Highlight appears"),
            ("interrupt", "Interrupted"),
        ]
    }
    fn element(&self, hook: PartsHook, _cx: &mut App) -> AnyElement {
        ElasticSelectList::new(&self.state)
            .label("Fruit")
            .width(300.)
            .tuning(self.tuning.get())
            .on_parts(hook)
            .into_any_element()
    }
    fn live(&self, cx: &App) -> ListModel {
        self.state.read(cx).model.clone()
    }
    fn set_live(&self, model: ListModel, clock: Clock, cx: &mut App) {
        self.state.update(cx, |s, cx| {
            s.model = model;
            s.clock = clock;
            cx.notify();
        });
    }
    fn clock(&self, cx: &App) -> Clock {
        self.state.read(cx).clock
    }
    fn journal(&self, start: bool, cx: &mut App) -> Vec<Timed<ListIn>> {
        self.state
            .update(cx, |s, _| std::mem::replace(&mut s.journal, start.then(Vec::new)))
            .unwrap_or_default()
    }
    fn time(m: &ListModel) -> f64 {
        m.time
    }
    fn set_time(m: &mut ListModel, t: f64) {
        m.time = t;
    }
    fn advance_to(m: &mut ListModel, t: f64) {
        m.advance_to(t);
    }
    fn apply(m: &mut ListModel, timed: Timed<ListIn>) {
        m.apply(timed);
    }
    fn moving(m: &ListModel) -> bool {
        m.moving()
    }
    fn applies(rule: &Rule, m: &ListModel) -> bool {
        // List rows hold whenever the list is open and its parts are drawn.
        !matches!(rule.when, parallax::widgets::slider::elastic::When::Spec) && m.opened() >= 1.
    }
    fn parts(&self, m: &ListModel, origin: Point<Pixels>, window: &Window, _cx: &App) -> Vec<Part> {
        el::list_parts(
            m,
            &ListFrame {
                origin,
                width: 300.,
                scale: window.scale_factor(),
                head: 0.,
            },
        )
    }
    fn rules(&self, cx: &App) -> (Vec<Rule>, Vec<Rule>) {
        let m = cx.theme().parts.elastic_select.metrics;
        let d = ListMetrics::derive(m.base);
        let live = cx.theme().colors;
        let (mut set, mut derived) = (el::list_geometry(&m, &self.tuning.get()), el::list_geometry(&d, &ListTuning::derive(&d.base)));
        set.extend(el::list_contrast_rows(&live, &m.field.base));
        derived.extend(el::list_contrast_rows(&live, &d.field.base));
        (set, derived)
    }
    fn script(&self, name: &str, _live: &ListModel) -> (ListModel, Path<ListIn>) {
        let (start, path) = path(name);
        (ListModel::new(ListMetrics::DESIGN, start, 0.), path)
    }
    fn value(&self, cx: &App) -> String {
        let s = self.state.read(cx);
        s.selected.and_then(|i| FRUIT.get(i)).map(|f| f.to_string()).unwrap_or_default()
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
    fn retune(&self, mut m: ListModel) -> ListModel {
        m.tuning = self.tuning.get();
        m
    }
    fn graphed(&self) -> (&'static str, &'static str) {
        ("highlight", "check")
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
