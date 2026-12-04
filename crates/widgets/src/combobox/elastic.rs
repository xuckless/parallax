// Ported from the owner's design: overlays.css `.ur-o-field` and `.ur-o-surface` (see [`crate::text_field::elastic`]
// and [`crate::select::elastic`]). Written for Parallax: the existing [`ComboboxState`] filters and decides, the
// elastic field shows the text, and the list below it reshapes as rows leave and return.

//! The elastic combobox: the elastic field with a chevron, and under it the elastic list, whose rows shrink away as
//! the typed text filters them and slide up to close the gap.

use std::rc::Rc;

use gpui::AppContext as _;
use gpui::{
    App, Context, InteractiveElement as _, IntoElement, KeyDownEvent, MouseButton, MouseDownEvent,
    MouseMoveEvent, ParentElement as _, Pixels, RenderOnce, ScrollDelta, ScrollWheelEvent,
    SharedString, Styled as _, Window, canvas, deferred, div, px,
};

use super::ComboboxState;
use crate::ActiveTheme as _;
use crate::select::elastic::{
    ElasticSelectTokens, ListFrame, ListIn, ListMetrics, ListModel, ListTarget, Row, Shown,
    SelectModel, paint_list, row_layout,
};
use crate::select_list::{ListInput, ListOwner as _, Target};
use crate::slider::elastic::{Clock, Part, Timed, elastic_font};
use crate::text_field::elastic::{
    ElasticField, ElasticFieldState, FieldInput, Paints, logical,
};

/// The combobox's key table: (open?, key) → input. Add a row to bind another key.
fn key_input(open: bool, key: &str) -> Option<ListInput> {
    use ListInput::{Cancel, Commit, Highlight, Open};
    match (open, key) {
        (false, "down") => Some(Open(Target::First)),
        (false, "up") => Some(Open(Target::Last)),
        (true, "down") => Some(Highlight(Target::Next)),
        (true, "up") => Some(Highlight(Target::Previous)),
        (true, "enter" | "tab") => Some(Commit),
        (true, "escape") => Some(Cancel),
        _ => None,
    }
}

/// The elastic combobox's state: the existing [`ComboboxState`], the elastic field around its text field and the
/// list's motion.
pub struct ElasticComboboxState {
    /// The behaviour (filter, choice, open table).
    pub combo: gpui::Entity<ComboboxState>,
    /// The field around the text field.
    pub field: gpui::Entity<ElasticFieldState>,
    /// The list's motion.
    pub list: ListModel,
    /// Where time comes from.
    pub clock: Clock,
    /// Every list input since recording began, when recording.
    pub journal: Option<Vec<Timed<ListIn>>>,
}

impl ElasticComboboxState {
    /// Over `combo`, on the live clock.
    pub fn new(combo: gpui::Entity<ComboboxState>, cx: &mut Context<Self>) -> Self {
        let clock = Clock::Live(web_time::Instant::now());
        let text_field = combo.read(cx).field.clone();
        let field = cx.new(|cx| ElasticFieldState::new(text_field, cx));
        let target = Self::target(combo.read(cx));
        Self {
            list: ListModel::new(ListMetrics::DESIGN, target, clock.now()),
            combo,
            field,
            clock,
            journal: None,
        }
    }

    /// What the behaviour says the list shows: every item, with the filter's matches shown.
    pub fn target(c: &ComboboxState) -> ListTarget {
        let shown_item = |row: Option<usize>| row.and_then(|r| c.shown.get(r).copied());
        ListTarget {
            open: c.is_open(),
            active: shown_item(c.active_index()),
            selected: c.selected,
            shown: Shown::from_fn(c.items.len(), |i| c.shown.contains(&i)),
        }
    }

    /// The rows.
    pub fn rows(c: &ComboboxState) -> Vec<Row> {
        c.items
            .iter()
            .map(|i| Row {
                label: i.label.clone(),
                disabled: i.disabled,
            })
            .collect()
    }

    /// The model the harness sees: the field's and the list's.
    pub fn model(&self, cx: &App) -> SelectModel {
        SelectModel {
            field: self.field.read(cx).model.clone(),
            list: self.list.clone(),
        }
    }
}

/// The parts hook: called each paint with the drawn parts (debug harnesses).
type PartsHook = Rc<dyn Fn(&[Part], &mut Window, &mut App)>;

/// The elastic combobox element.
#[derive(IntoElement)]
pub struct ElasticCombobox {
    state: gpui::Entity<ElasticComboboxState>,
    label: SharedString,
    width: f32,
    on_parts: Option<PartsHook>,
}

impl ElasticCombobox {
    /// A combobox over `state`, 300 px wide.
    pub fn new(state: &gpui::Entity<ElasticComboboxState>) -> Self {
        Self {
            state: state.clone(),
            label: SharedString::default(),
            width: 300.,
            on_parts: None,
        }
    }

    /// The floating label.
    pub fn label(mut self, label: impl Into<SharedString>) -> Self {
        self.label = label.into();
        self
    }

    /// The width, logical px.
    pub fn width(mut self, width: f32) -> Self {
        self.width = width;
        self
    }

    /// Debug hook: `hook` gets the field's parts and the list's, each paint, in device px.
    pub fn on_parts(mut self, hook: impl Fn(&[Part], &mut Window, &mut App) + 'static) -> Self {
        self.on_parts = Some(Rc::new(hook));
        self
    }
}

fn act(state: &gpui::Entity<ElasticComboboxState>, input: ListInput, window: &mut Window, cx: &mut App) {
    let combo = state.read(cx).combo.clone();
    combo.update(cx, |c, cx| c.apply(input, window, cx));
}

impl RenderOnce for ElasticCombobox {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let ElasticSelectTokens { metrics, tuning } = cx.theme().parts.elastic_select;
        let state = self.state.clone();
        let (combo, field_state) = {
            let s = state.read(cx);
            (s.combo.clone(), s.field.clone())
        };
        let target = ElasticComboboxState::target(combo.read(cx));
        let rows = ElasticComboboxState::rows(combo.read(cx));
        state.update(cx, |s, _| {
            let now = s.clock.now();
            s.list.advance_to(now);
            s.list.metrics = metrics;
            s.list.tuning = tuning;
            if s.list.target != target {
                let timed = Timed {
                    t: now,
                    input: ListIn::Show(target),
                };
                if let Some(journal) = &mut s.journal {
                    journal.push(timed);
                }
                s.list.apply(timed);
            }
        });
        let fm = cx.theme().parts.elastic_field.metrics;
        let disabled = field_state.read(cx).disabled;
        let paints = Paints::of(cx, disabled, &fm.base);
        let font = elastic_font(window, cx);
        let width = self.width;
        let open_p = state.read(cx).list.opened();
        let toggle_state = state.clone();
        let field = ElasticField::new(&field_state)
            .label(self.label.clone())
            .width(width)
            .trail(open_p, move |window, cx| {
                let open = toggle_state.read(cx).combo.read(cx).is_open();
                let input = match open {
                    true => ListInput::Cancel,
                    false => ListInput::Open(Target::First),
                };
                act(&toggle_state, input, window, cx);
            });
        let total = fm.height
            + match fm.reserve_helper {
                true => fm.helper_gap + fm.helper_row,
                false => 0.,
            };
        let full = total + metrics.gap + 2. * metrics.inset + metrics.max_rows * metrics.row_h;
        let on_parts = self.on_parts;
        let paint_state = state.clone();
        let key_state = state.clone();
        let panel = canvas(
            |_, _, _| {},
            move |bounds, _, window, cx| {
                let s = window.scale_factor();
                let model = paint_state.read(cx).list.clone();
                let origin = gpui::point(bounds.origin.x, bounds.origin.y + px(fm.height + metrics.gap));
                let lf = ListFrame {
                    origin,
                    width,
                    scale: s,
                    head: 0.,
                };
                let parts = crate::select::elastic::list_parts(&model, &lf);
                let panel = parts.iter().find(|p| p.name == "panel" && p.opacity > 0.);
                if let Some(p) = panel {
                    window.paint_quad(
                        gpui::fill(logical(&p.bounds, s), paints.fill)
                            .corner_radii(gpui::Corners::all(px(fm.radius))),
                    );
                }
                paint_list(window, cx, &model, &lf, &rows, &paints, &font);
                if let Some(hook) = &on_parts {
                    hook(&parts, window, cx);
                }
                if model.moving() && matches!(paint_state.read(cx).clock, Clock::Live(_)) {
                    window.request_animation_frame();
                }
                // A press outside the field and the list closes it; focus stays in (returns to) the field.
                let field_rect = gpui::Bounds::new(bounds.origin, gpui::size(px(width), px(fm.height)));
                let panel_rect = panel.map(|p| logical(&p.bounds, s));
                let open = model.target.open;
                let state = paint_state.clone();
                window.on_mouse_event(move |event: &MouseDownEvent, phase: gpui::DispatchPhase, window, cx| {
                    let inside = field_rect.contains(&event.position)
                        || panel_rect.is_some_and(|p| p.contains(&event.position));
                    if phase.bubble() && open && !inside {
                        act(&state, ListInput::Cancel, window, cx);
                    }
                });
                let Some(panel) = panel_rect else {
                    return;
                };
                let tracks = row_layout(&model, &lf);
                let row_h = metrics.row_h * s;
                // Item index under the pointer, and the shown row it is (the table's index).
                let shown = model.target.shown;
                let row_at = move |y: Pixels| {
                    let y = f32::from(y) * s;
                    let item = tracks.iter().position(|(top, _)| y >= *top && y < top + row_h)?;
                    shown.row_of(item)
                };
                let state = paint_state.clone();
                let at = row_at.clone();
                window.on_mouse_event(move |event: &MouseDownEvent, phase: gpui::DispatchPhase, window, cx| {
                    if phase.bubble() && event.button == MouseButton::Left && panel.contains(&event.position) {
                        if let Some(row) = at(event.position.y) {
                            act(&state, ListInput::Pick(row), window, cx);
                        }
                    }
                });
                let state = paint_state.clone();
                window.on_mouse_event(move |event: &MouseMoveEvent, phase: gpui::DispatchPhase, window, cx| {
                    if phase.bubble() && panel.contains(&event.position) {
                        if let Some(row) = row_at(event.position.y) {
                            act(&state, ListInput::Hover(row), window, cx);
                        }
                    }
                });
                let state = paint_state.clone();
                window.on_mouse_event(move |event: &ScrollWheelEvent, phase: gpui::DispatchPhase, _, cx| {
                    if phase.bubble() && panel.contains(&event.position) {
                        let dy = match event.delta {
                            ScrollDelta::Pixels(d) => -f32::from(d.y),
                            ScrollDelta::Lines(d) => -d.y * 20.,
                        };
                        state.update(cx, |s, cx| {
                            let t = s.clock.now();
                            s.list.apply(Timed { t, input: ListIn::Wheel(dy) });
                            cx.notify();
                        });
                    }
                });
            },
        )
        .size_full()
        .absolute();
        div()
            .id(("elastic-combobox", state.entity_id()))
            .relative()
            .w(px(width))
            .h(px(total))
            // Capture, so the field's caret keys do not take Up, Down and Enter while the list is the target.
            .capture_key_down(move |event: &KeyDownEvent, window, cx| {
                let open = key_state.read(cx).combo.read(cx).is_open();
                if let Some(input) = key_input(open, &event.keystroke.key) {
                    act(&key_state, input, window, cx);
                    cx.stop_propagation();
                } else if !open && event.keystroke.key == "escape" {
                    let combo = key_state.read(cx).combo.clone();
                    combo.update(cx, |c, cx| c.clear(window, cx));
                    cx.stop_propagation();
                }
            })
            .child(field)
            .child(deferred(
                div().absolute().top(px(0.)).left(px(0.)).w(px(width)).h(px(full)).child(panel),
            ))
    }
}

#[allow(unused_imports)]
use FieldInput as _;
