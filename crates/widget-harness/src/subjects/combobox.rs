//! The elastic combobox on the harness: the field with a typed filter and the list that reshapes as rows leave.

use std::cell::Cell;

use parallax::gpui::{AnyElement, App, AppContext as _, Entity, IntoElement as _, Pixels, Point, Window, point, px};
use parallax::widgets::ActiveTheme as _;
use parallax::widgets::combobox::ComboboxState;
use parallax::widgets::combobox::elastic::{ElasticCombobox, ElasticComboboxState};
use parallax::widgets::select::elastic::{
    self as el, ListFrame, ListIn, ListMetrics, ListTarget, ListTuning, SelectInput, SelectModel, Shown,
};
use parallax::widgets::select_list::SelectItem;
use parallax::widgets::slider::elastic::{Clock, Part, Rule, Timed, elastic_font};
use parallax::widgets::text_field::TextField;
use parallax::widgets::text_field::elastic::{
    self as ef, Config, FieldInput, FieldMetrics, FieldTarget, FieldTuning, Frame, Lead, Trail,
};

use super::select::FRUIT;
use crate::subject::{DynSubject, Path, PartsHook, Registered, Subject};

const LABEL: &str = "Fruit";
const CONFIG: Config = Config { lead: Lead::None, trail: Trail::Chevron, labelled: true, helper: true };

pub struct ComboSubject {
    state: Entity<ElasticComboboxState>,
    tuning: Cell<ListTuning>,
}

pub fn new(window: &mut Window, cx: &mut App) -> Box<dyn DynSubject> {
    parallax::widgets::text_field::bind_keys(cx);
    let combo = cx.new(|cx| {
        ComboboxState::new(
            FRUIT.iter().map(|f| SelectItem::new(*f)).collect(),
            None,
            |cx| TextField::new("combobox", cx).placeholder("Type to filter").label(LABEL),
            window,
            cx,
        )
    });
    let state = cx.new(|cx| ElasticComboboxState::new(combo, cx));
    Registered::boxed(ComboSubject {
        state,
        tuning: Cell::new(ListTuning::calm()),
    })
}

/// The rows whose label contains `q` (the combobox's default filter), as a shown mask.
fn matching(q: &str) -> Shown {
    Shown::from_fn(FRUIT.len(), |i| FRUIT[i].to_lowercase().contains(q))
}

fn list(open: bool, q: &str, active: Option<usize>) -> ListTarget {
    ListTarget { open, active, selected: None, shown: matching(q) }
}

/// Script name → (start list, start field, inputs). Add a row for another motion.
fn path(name: &str) -> (ListTarget, FieldTarget, Path<SelectInput>) {
    let field = |focused, filled| FieldTarget { focused, filled, ..Default::default() };
    let l = |t: ListTarget| SelectInput::List(ListIn::Show(t));
    let f = |t: FieldTarget| SelectInput::Field(FieldInput::Show(t));
    let first = |q: &str| matching(q).flags().position(|s| s);
    match name {
        "open" => (list(false, "", None), field(true, false), vec![(0.1, l(list(true, "", Some(0))))]),
        "filter" => (
            list(true, "", Some(0)),
            field(true, false),
            vec![
                (0.1, f(field(true, true))),
                (0.1, l(list(true, "a", first("a")))),
                (0.5, l(list(true, "ap", first("ap")))),
                (0.9, l(list(true, "b", first("b")))),
            ],
        ),
        "widen" => (list(true, "b", first("b")), field(true, true), vec![(0.1, l(list(true, "", Some(0))))]),
        "none" => (list(true, "b", first("b")), field(true, true), vec![(0.1, l(list(false, "bz", None)))]),
        "close" => (list(true, "", Some(0)), field(true, false), vec![(0.1, l(list(false, "", None)))]),
        _ => (list(false, "", None), field(false, false), Vec::new()),
    }
}

type Row = (&'static str, fn(&ListTuning) -> f32, fn(&mut ListTuning, f32), f32);
const ROWS: [Row; 2] = [
    ("row k", |t| t.row.0.0, |t, v| t.row.0.0 = v, 50.),
    ("open k", |t| t.open.0.0, |t, v| t.open.0.0 = v, 20.),
];

impl Subject for ComboSubject {
    type Model = SelectModel;
    type Input = SelectInput;

    fn name(&self) -> &'static str {
        "Combobox"
    }
    fn size(&self) -> (f32, f32) {
        (300., FieldMetrics::DESIGN.height)
    }
    fn scripts(&self) -> &'static [(&'static str, &'static str)] {
        &[
            ("open", "Open"),
            ("filter", "Type: a, ap, b"),
            ("widen", "Clear filter"),
            ("none", "No match"),
            ("close", "Close"),
        ]
    }
    fn element(&self, hook: PartsHook, _cx: &mut App) -> AnyElement {
        ElasticCombobox::new(&self.state)
            .label(LABEL)
            .width(300.)
            .on_parts(hook)
            .into_any_element()
    }
    fn live(&self, cx: &App) -> SelectModel {
        self.state.read(cx).model(cx)
    }
    fn set_live(&self, model: SelectModel, clock: Clock, cx: &mut App) {
        let field = self.state.read(cx).field.clone();
        field.update(cx, |f, cx| {
            f.model = model.field.clone();
            f.clock = clock;
            cx.notify();
        });
        self.state.update(cx, |s, cx| {
            s.list = model.list;
            s.clock = clock;
            cx.notify();
        });
    }
    fn clock(&self, cx: &App) -> Clock {
        self.state.read(cx).clock
    }
    fn journal(&self, start: bool, cx: &mut App) -> Vec<Timed<SelectInput>> {
        let field = self.state.read(cx).field.clone();
        let f = field.update(cx, |s, _| std::mem::replace(&mut s.journal, start.then(Vec::new)));
        let l = self.state.update(cx, |s, _| std::mem::replace(&mut s.journal, start.then(Vec::new)));
        let mut all: Vec<Timed<SelectInput>> = f
            .unwrap_or_default()
            .into_iter()
            .map(|t| Timed { t: t.t, input: SelectInput::Field(t.input) })
            .chain(l.unwrap_or_default().into_iter().map(|t| Timed { t: t.t, input: SelectInput::List(t.input) }))
            .collect();
        all.sort_by(|a, b| a.t.total_cmp(&b.t));
        all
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
        let lm = cx.theme().parts.elastic_select.metrics;
        let font = elastic_font(window, cx);
        let s = window.scale_factor();
        let mut parts = ef::field_parts(
            &m.field,
            &Frame {
                origin,
                width: 300.,
                scale: s,
                config: CONFIG,
                label: LABEL,
                label_width: super::text_width(window, &font, LABEL, fm.font),
                helper_width: 0.,
                metrics: fm,
            },
        );
        parts.extend(el::list_parts(
            &m.list,
            &ListFrame {
                origin: point(origin.x, origin.y + px(fm.height + lm.gap)),
                width: 300.,
                scale: s,
                head: 0.,
            },
        ));
        parts
    }
    fn rules(&self, cx: &App) -> (Vec<Rule>, Vec<Rule>) {
        let m = cx.theme().parts.elastic_select.metrics;
        let d = ListMetrics::derive(m.base);
        let mut set = ef::geometry(&m.field, &FieldTuning::derive(&m.field), CONFIG);
        set.extend(el::list_geometry(&m, &self.tuning.get()));
        let mut derived = ef::geometry(&d.field, &FieldTuning::derive(&d.field), CONFIG);
        derived.extend(el::list_geometry(&d, &ListTuning::derive(&d.base)));
        let live = cx.theme().colors;
        set.extend(ef::contrast_rows(&live, &m.field.base));
        set.extend(el::list_contrast_rows(&live, &m.field.base));
        derived.extend(ef::contrast_rows(&live, &d.field.base));
        derived.extend(el::list_contrast_rows(&live, &d.field.base));
        (set, derived)
    }
    fn script(&self, name: &str, live: &SelectModel) -> (SelectModel, Path<SelectInput>) {
        let (list, field, path) = path(name);
        let mut model = SelectModel::new(field, list, 0.);
        // As in the select's.
        model.list.metrics = live.list.metrics;
        (model, path)
    }
    fn value(&self, cx: &App) -> String {
        let s = self.state.read(cx);
        s.combo.read(cx).text(cx).to_owned()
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
        self.state.update(cx, |s, _| s.list.tuning = t);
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
        let field = self.state.read(cx).field.clone();
        field.update(cx, |s, cx| {
            s.disabled = !s.disabled;
            cx.notify();
        });
    }
    fn disabled(&self, cx: &App) -> bool {
        self.state.read(cx).field.read(cx).disabled
    }
}
