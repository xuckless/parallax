//! The elastic select on the harness: the closed field that grows into its list.

use std::cell::Cell;

use parallax::gpui::{AnyElement, App, AppContext as _, Entity, IntoElement as _, Pixels, Point, Window};
use parallax::widgets::ActiveTheme as _;
use parallax::widgets::select::SelectState;
use parallax::widgets::select::elastic::{
    self as el, ElasticSelect, ElasticSelectState, ListIn, ListMetrics, ListTarget, ListTuning,
    SelectInput, SelectModel, Shown,
};
use parallax::widgets::select_list::SelectItem;
use parallax::widgets::slider::elastic::{Clock, Part, Rule, Timed, elastic_font};
use parallax::widgets::text_field::elastic::{FieldInput, FieldMetrics, FieldTarget, FieldTuning, Frame};

use crate::subject::{DynSubject, Path, PartsHook, Registered, Subject};

pub const FRUIT: [&str; 10] = [
    "Apple", "Apricot", "Banana", "Blueberry", "Cherry", "Cranberry", "Date", "Fig", "Grape", "Lemon",
];

pub struct SelectSubject {
    state: Entity<ElasticSelectState>,
    tuning: Cell<ListTuning>,
    error: Cell<bool>,
}

pub fn new(_window: &mut Window, cx: &mut App) -> Box<dyn DynSubject> {
    let select = cx.new(|cx| {
        SelectState::new(FRUIT.iter().map(|f| SelectItem::new(*f)).collect(), Some(2), cx)
    });
    let state = cx.new(|cx| ElasticSelectState::new(select, cx));
    Registered::boxed(SelectSubject {
        state,
        tuning: Cell::new(ListTuning::calm()),
        error: Cell::new(false),
    })
}

const LABEL: &str = "Fruit";

fn target(open: bool, active: Option<usize>, selected: Option<usize>) -> ListTarget {
    ListTarget {
        open,
        active,
        selected,
        shown: Shown::from_fn(FRUIT.len(), |_| true),
    }
}

/// Script name → (start list, start field, inputs). Add a row for another motion.
fn path(name: &str) -> (ListTarget, FieldTarget, Path<SelectInput>) {
    let field = |focused, filled| FieldTarget { focused, filled, ..Default::default() };
    let list = |t: ListTarget| SelectInput::List(ListIn::Show(t));
    let f = |t: FieldTarget| SelectInput::Field(FieldInput::Show(t));
    let closed = target(false, None, Some(2));
    match name {
        "open" => (closed, field(false, true), vec![(0.1, list(target(true, Some(2), Some(2)))), (0.1, f(field(true, true)))]),
        "close" => (target(true, Some(2), Some(2)), field(true, true), vec![(0.1, list(closed)), (0.1, f(field(true, true)))]),
        "choose" => (
            target(true, Some(2), Some(2)),
            field(true, true),
            vec![(0.1, list(target(true, Some(3), Some(2)))), (0.4, list(target(false, None, Some(3))))],
        ),
        "scroll" => (
            target(true, Some(2), Some(2)),
            field(true, true),
            vec![(0.1, list(target(true, Some(9), Some(2)))), (0.8, list(target(true, Some(0), Some(2))))],
        ),
        "interrupt" => (closed, field(false, true), vec![(0.1, list(target(true, Some(2), Some(2)))), (0.2, list(closed)), (0.3, list(target(true, Some(2), Some(2))))]),
        _ => (closed, field(false, true), Vec::new()),
    }
}

type Row = (&'static str, fn(&ListTuning) -> f32, fn(&mut ListTuning, f32), f32);
const ROWS: [Row; 3] = [
    ("open k", |t| t.open.0.0, |t, v| t.open.0.0 = v, 20.),
    ("row k", |t| t.row.0.0, |t, v| t.row.0.0 = v, 50.),
    ("row stagger", |t| t.delay, |t, v| t.delay = v, 0.02),
];

impl Subject for SelectSubject {
    type Model = SelectModel;
    type Input = SelectInput;

    fn name(&self) -> &'static str {
        "Select"
    }
    fn size(&self) -> (f32, f32) {
        (300., FieldMetrics::DESIGN.height)
    }
    fn scripts(&self) -> &'static [(&'static str, &'static str)] {
        &[
            ("open", "Open"),
            ("close", "Close"),
            ("choose", "Move, choose"),
            ("scroll", "Scroll to end"),
            ("interrupt", "Interrupted"),
        ]
    }
    fn element(&self, hook: PartsHook, _cx: &mut App) -> AnyElement {
        ElasticSelect::new(&self.state)
            .label(LABEL)
            .placeholder("Choose")
            .width(300.)
            .tuning(self.tuning.get())
            .on_parts(hook)
            .into_any_element()
    }
    fn live(&self, cx: &App) -> SelectModel {
        self.state.read(cx).model.clone()
    }
    fn set_live(&self, model: SelectModel, clock: Clock, cx: &mut App) {
        self.state.update(cx, |s, cx| {
            s.model = model;
            s.clock = clock;
            cx.notify();
        });
    }
    fn clock(&self, cx: &App) -> Clock {
        self.state.read(cx).clock
    }
    fn journal(&self, start: bool, cx: &mut App) -> Vec<Timed<SelectInput>> {
        self.state
            .update(cx, |s, _| std::mem::replace(&mut s.journal, start.then(Vec::new)))
            .unwrap_or_default()
    }
    fn time(m: &SelectModel) -> f64 {
        m.time()
    }
    fn set_time(m: &mut SelectModel, t: f64) {
        m.set_time(t);
    }
    fn advance_to(m: &mut SelectModel, t: f64) {
        m.advance_to(t);
    }
    fn apply(m: &mut SelectModel, timed: Timed<SelectInput>) {
        m.apply(timed);
    }
    fn moving(m: &SelectModel) -> bool {
        m.moving()
    }
    fn applies(rule: &Rule, m: &SelectModel) -> bool {
        m.applies(rule)
    }
    fn parts(&self, m: &SelectModel, origin: Point<Pixels>, window: &Window, cx: &App) -> Vec<Part> {
        let fm = cx.theme().parts.elastic_field.metrics;
        let font = elastic_font(window, cx);
        el::select_parts(
            m,
            &Frame {
                origin,
                width: 300.,
                scale: window.scale_factor(),
                config: el::SELECT_CONFIG,
                label: LABEL,
                label_width: super::text_width(window, &font, LABEL, fm.font),
                helper_width: 0.,
                metrics: fm,
            },
        )
    }
    fn rules(&self, cx: &App) -> (Vec<Rule>, Vec<Rule>) {
        let m = cx.theme().parts.elastic_select.metrics;
        let d = ListMetrics::derive(m.base);
        let ft = cx.theme().parts.elastic_field.tuning;
        let live = cx.theme().colors;
        let mut set = el::select_geometry(&m, &self.tuning.get(), &ft);
        set.extend(parallax::widgets::text_field::elastic::contrast_rows(&live, &m.field.base));
        set.extend(el::list_contrast_rows(&live, &m.field.base));
        let mut derived = el::select_geometry(&d, &ListTuning::derive(&d.base), &FieldTuning::derive(&d.field));
        derived.extend(parallax::widgets::text_field::elastic::contrast_rows(&live, &d.field.base));
        derived.extend(el::list_contrast_rows(&live, &d.field.base));
        (set, derived)
    }
    fn script(&self, name: &str, live: &SelectModel) -> (SelectModel, Path<SelectInput>) {
        let (list, field, path) = path(name);
        let mut model = SelectModel::new(field, list, 0.);
        // The theme's sizes, as the widget sets them when it renders: the parts are read before it does.
        model.list.metrics = live.list.metrics;
        (model, path)
    }
    fn value(&self, cx: &App) -> String {
        let s = self.state.read(cx).select.read(cx);
        s.selected_value().map(|v| v.to_string()).unwrap_or_default()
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
        self.state.update(cx, |s, _| s.model.list.tuning = t);
    }
    fn tuning_text(&self) -> String {
        format!("{:?}", self.tuning.get())
    }
    fn retune(&self, mut m: SelectModel) -> SelectModel {
        m.list.tuning = self.tuning.get();
        m
    }
    fn graphed(&self) -> (&'static str, &'static str) {
        ("panel", "highlight")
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
        &["Plain", "Error"]
    }
    fn set_variant(&self, i: usize, cx: &mut App) {
        self.error.set(i == 1);
        self.state.update(cx, |s, cx| s.set_error((i == 1).then(|| "Pick a fruit we have".into()), cx));
    }
    fn variant(&self) -> usize {
        usize::from(self.error.get())
    }
}
