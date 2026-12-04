//! The elastic text field (and, through [`FieldSubject::with`], the search bar) on the harness.

use std::cell::Cell;

use parallax::gpui::{AnyElement, App, AppContext as _, Entity, IntoElement as _, Pixels, Point, Window};
use parallax::widgets::ActiveTheme as _;
use parallax::widgets::slider::elastic::{Clock, Part, Rule, Timed, elastic_font};
use parallax::widgets::text_field::TextField;
use parallax::widgets::text_field::elastic::{
    self as ef, Config, ElasticField, ElasticFieldState, FieldInput, FieldMetrics, FieldModel,
    FieldTarget, FieldTuning, Lead, Trail,
};

use crate::subject::{DynSubject, Path, PartsHook, Registered, Subject};

const HELPER: &str = "Use the name on your card";
const ERROR: &str = "That name is not on the card";

pub struct FieldSubject {
    name: &'static str,
    label: &'static str,
    config: Config,
    state: Entity<ElasticFieldState>,
    tuning: Cell<FieldTuning>,
    error: Cell<bool>,
}

impl FieldSubject {
    /// A subject for the field composed as `config`.
    pub fn with(
        name: &'static str,
        label: &'static str,
        placeholder: &'static str,
        config: Config,
        cx: &mut App,
    ) -> Box<dyn DynSubject> {
        parallax::widgets::text_field::bind_keys(cx);
        let field = cx.new(|cx| {
            let mut f = TextField::new(name, cx).placeholder(placeholder);
            if !label.is_empty() {
                f = f.label(label);
            }
            f
        });
        let state = cx.new(|cx| {
            let mut s = ElasticFieldState::new(field, cx);
            if config.helper {
                s.helper = Some(HELPER.into());
            }
            s
        });
        Registered::boxed(FieldSubject {
            name,
            label,
            config,
            state,
            tuning: Cell::new(FieldTuning::calm()),
            error: Cell::new(false),
        })
    }
}

pub fn new(_window: &mut Window, cx: &mut App) -> Box<dyn DynSubject> {
    let config = Config {
        lead: Lead::None,
        trail: Trail::None,
        labelled: true,
        helper: true,
    };
    FieldSubject::with("Text field", "Name on card", "Ada Lovelace", config, cx)
}

/// Script name → (start, path). Targets are focused, filled, error. Add a row for another motion.
fn path(name: &str) -> (FieldTarget, Path<FieldInput>) {
    let t = |focused, filled, error| FieldInput::Show(FieldTarget { focused, filled, error, value_id: 0 });
    let none = t(false, false, false);
    match name {
        "focus" => (FieldTarget::default(), vec![(0.1, t(true, false, false))]),
        "blur" => (FieldTarget { focused: true, ..Default::default() }, vec![(0.1, none)]),
        "type" => (FieldTarget { focused: true, ..Default::default() }, vec![(0.1, t(true, true, false))]),
        "clear" => (FieldTarget { focused: true, filled: true, ..Default::default() }, vec![(0.1, t(true, false, false))]),
        "error" => (
            FieldTarget { focused: true, filled: true, ..Default::default() },
            vec![(0.1, t(true, true, true)), (0.9, t(true, true, false))],
        ),
        "interrupt" => (FieldTarget::default(), vec![(0.1, t(true, false, false)), (0.18, none), (0.26, t(true, false, false))]),
        _ => (FieldTarget::default(), Vec::new()),
    }
}

type Row = (&'static str, fn(&FieldTuning) -> f32, fn(&mut FieldTuning, f32), f32);
const ROWS: [Row; 4] = [
    ("float k", |t| t.float.0.0, |t, v| t.float.0.0 = v, 50.),
    ("indicator k", |t| t.bar.0.0, |t, v| t.bar.0.0 = v, 20.),
    ("error k", |t| t.error.0.0, |t, v| t.error.0.0 = v, 50.),
    ("icon k", |t| t.icon.0.0, |t, v| t.icon.0.0 = v, 50.),
];

impl Subject for FieldSubject {
    type Model = FieldModel;
    type Input = FieldInput;

    fn name(&self) -> &'static str {
        self.name
    }
    fn size(&self) -> (f32, f32) {
        let m = FieldMetrics::DESIGN;
        (300., m.height + if self.config.helper { m.helper_gap + m.helper_row } else { 0. })
    }
    fn scripts(&self) -> &'static [(&'static str, &'static str)] {
        &[
            ("focus", "Focus"),
            ("type", "Type"),
            ("clear", "Clear"),
            ("blur", "Blur"),
            ("error", "Error in, out"),
            ("interrupt", "Interrupted"),
        ]
    }
    fn element(&self, hook: PartsHook, _cx: &mut App) -> AnyElement {
        let mut el = ElasticField::new(&self.state)
            .label(self.label)
            .lead(self.config.lead)
            .helper_slot(self.config.helper)
            .width(300.)
            .tuning(self.tuning.get())
            .on_parts(hook);
        if self.config.trail == Trail::Chevron {
            el = el.trail(0., |_, _| {});
        }
        el.into_any_element()
    }
    fn live(&self, cx: &App) -> FieldModel {
        self.state.read(cx).model.clone()
    }
    fn set_live(&self, model: FieldModel, clock: Clock, cx: &mut App) {
        self.state.update(cx, |s, cx| {
            s.model = model;
            s.clock = clock;
            cx.notify();
        });
    }
    fn clock(&self, cx: &App) -> Clock {
        self.state.read(cx).clock
    }
    fn journal(&self, start: bool, cx: &mut App) -> Vec<Timed<FieldInput>> {
        self.state
            .update(cx, |s, _| std::mem::replace(&mut s.journal, start.then(Vec::new)))
            .unwrap_or_default()
    }
    fn time(m: &FieldModel) -> f64 {
        m.time
    }
    fn set_time(m: &mut FieldModel, t: f64) {
        m.time = t;
    }
    fn advance_to(m: &mut FieldModel, t: f64) {
        m.advance_to(t);
    }
    fn apply(m: &mut FieldModel, timed: Timed<FieldInput>) {
        m.apply(timed);
    }
    fn moving(m: &FieldModel) -> bool {
        m.moving()
    }
    fn applies(rule: &Rule, m: &FieldModel) -> bool {
        ef::applies(rule, m)
    }
    fn parts(&self, m: &FieldModel, origin: Point<Pixels>, window: &Window, cx: &App) -> Vec<Part> {
        let metrics = cx.theme().parts.elastic_field.metrics;
        let font = elastic_font(window, cx);
        let w = |text: &str, size| super::text_width(window, &font, text, size);
        ef::field_parts(
            m,
            &ef::Frame {
                origin,
                width: 300.,
                scale: window.scale_factor(),
                config: self.config,
                label: self.label,
                label_width: w(self.label, metrics.font),
                helper_width: w(HELPER, metrics.small).max(w(ERROR, metrics.small)),
                metrics,
            },
        )
    }
    fn rules(&self, cx: &App) -> (Vec<Rule>, Vec<Rule>) {
        let m = cx.theme().parts.elastic_field.metrics;
        let d = FieldMetrics::derive(m.base);
        let live = cx.theme().colors;
        let mut set = ef::geometry(&m, &self.tuning.get(), self.config);
        set.extend(ef::contrast_rows(&live, &m.base));
        let mut derived = ef::geometry(&d, &FieldTuning::derive(&d), self.config);
        derived.extend(ef::contrast_rows(&live, &d.base));
        (set, derived)
    }
    fn script(&self, name: &str, _live: &FieldModel) -> (FieldModel, Path<FieldInput>) {
        let (start, path) = path(name);
        (FieldModel::new(start, 0.), path)
    }
    fn value(&self, cx: &App) -> String {
        self.state.read(cx).field.read(cx).text().to_owned()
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
    fn retune(&self, mut m: FieldModel) -> FieldModel {
        m.tuning = self.tuning.get();
        m
    }
    fn graphed(&self) -> (&'static str, &'static str) {
        ("label", "indicator")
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
        &["Helper", "Error"]
    }
    fn set_variant(&self, i: usize, cx: &mut App) {
        self.error.set(i == 1);
        self.state.update(cx, |s, cx| {
            s.set_error((i == 1).then(|| ERROR.into()), cx)
        });
    }
    fn variant(&self) -> usize {
        usize::from(self.error.get())
    }
}
