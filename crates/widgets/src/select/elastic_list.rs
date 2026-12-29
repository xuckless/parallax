// Ported from the owner's design: overlays.css `.ur-o-surface` menu items and overlays.tsx `Cards` (see
// [`super::elastic`]). Written for Parallax on the elastic list model; the keys and the transition table are the
// existing select list's ([`crate::select_list::transition`]).

//! The elastic select list: an always-open listbox of rows with one highlight and one check that travel between rows.

use gpui::{
    App, Context, EventEmitter, FocusHandle, InteractiveElement as _, IntoElement, KeyDownEvent,
    MouseButton, MouseDownEvent, MouseMoveEvent, ParentElement as _, Pixels, RenderOnce,
    ScrollEvent, SharedString, StatefulInteractiveElement as _, Styled as _, Window, canvas, div,
    px,
};

use super::elastic::{
    ListFrame, ListIn, ListMetrics, ListModel, ListTarget, ListTuning, Row, Shown, key_input,
    list_paints, list_parts, paint_list, row_layout,
};
use super::{SelectEvent, SelectItem};
use crate::ActiveTheme as _;
use crate::select_list::{
    ListInput, ListPopup, Target, TypeAhead, resolve, transition, type_ahead, typed_text,
};
use crate::slider::elastic::{Clock, Part, Timed, elastic_font};
use crate::text_field::elastic::logical;
use crate::text_scale::AtTextScale as _;
use crate::type_ahead::LISTBOX_TIMEOUT;

/// The select list's state: items, the chosen item, the highlighted one, the motion model and its clock.
pub struct ElasticListState {
    /// The options.
    pub items: Vec<SelectItem>,
    /// The chosen option.
    pub selected: Option<usize>,
    /// The highlighted option.
    pub active: Option<usize>,
    /// The motion.
    pub model: ListModel,
    /// Where time comes from.
    pub clock: Clock,
    /// Every input since recording began, when recording.
    pub journal: Option<Vec<Timed<ListIn>>>,
    /// Disabled: no input, muted colours.
    pub disabled: bool,
    focus: FocusHandle,
    type_ahead: TypeAhead,
}

impl EventEmitter<SelectEvent> for ElasticListState {}

impl ElasticListState {
    /// A list of `items` with `selected` chosen, on the live clock.
    pub fn new(items: Vec<SelectItem>, selected: Option<usize>, cx: &mut Context<Self>) -> Self {
        let clock = Clock::live(cx);
        let target = ListTarget {
            open: true,
            active: selected,
            selected,
            shown: Shown::from_fn(items.len(), |_| true),
        };
        Self {
            model: ListModel::new(ListMetrics::DESIGN, target, clock.now(cx)),
            items,
            selected,
            active: selected,
            clock,
            journal: None,
            disabled: false,
            focus: cx.focus_handle(),
            type_ahead: TypeAhead::Idle,
        }
    }

    fn target(&self) -> ListTarget {
        ListTarget {
            open: true,
            active: self.active,
            selected: self.selected,
            shown: Shown::from_fn(self.items.len(), |_| true),
        }
    }

    /// Sends the model's input now, recording it.
    pub fn show(&mut self, input: ListIn, cx: &App) {
        let timed = Timed {
            t: self.clock.now(cx),
            input,
        };
        if let Some(journal) = &mut self.journal {
            journal.push(timed);
        }
        self.model.apply(timed);
    }

    /// Runs `input` through the select list's transition table (an always-open list keeps its popup open).
    pub(crate) fn input(&mut self, input: ListInput, cx: &mut Context<Self>) {
        if self.disabled {
            return;
        }
        let enabled: Vec<bool> = self.items.iter().map(|i| !i.disabled).collect();
        let (popup, commit) = transition(
            ListPopup::Open {
                active: self.active,
            },
            input,
            self.selected,
            &enabled,
            false,
        );
        // A pick closes a popup, naming no active row: the picked one is it.
        self.active = popup.active().or(commit).or(self.active);
        if let Some(ix) = commit.filter(|ix| self.selected != Some(*ix)) {
            self.selected = Some(ix);
            cx.emit(SelectEvent::Change(Some(ix)));
        }
        let target = self.target();
        self.show(ListIn::Show(target), cx);
        cx.notify();
    }

    /// A typed letter: highlights the next option starting with what was typed.
    fn type_letter(&mut self, text: &str, cx: &mut Context<Self>) {
        let labels: Vec<(&str, bool)> = self
            .items
            .iter()
            .map(|item| (item.label.as_ref(), !item.disabled))
            .collect();
        let now = cx.background_executor().now();
        let query = self.type_ahead.push(text, now, LISTBOX_TIMEOUT);
        if let Some(ix) = type_ahead(&labels, query, self.active) {
            self.input(ListInput::Highlight(Target::Index(ix)), cx);
        }
    }
}

/// The parts hook: called each paint with the drawn parts (debug harnesses).
type PartsHook = Box<dyn Fn(&[Part], &mut Window, &mut App)>;

/// The elastic select list element: rows in one rounded panel.
#[derive(IntoElement)]
pub struct ElasticSelectList {
    state: gpui::Entity<ElasticListState>,
    width: f32,
    label: SharedString,
    metrics: Option<ListMetrics>,
    tuning: Option<ListTuning>,
    on_parts: Option<PartsHook>,
}

impl ElasticSelectList {
    /// A list over `state`, 300 px wide.
    pub fn new(state: &gpui::Entity<ElasticListState>) -> Self {
        Self {
            state: state.clone(),
            width: 300.,
            label: SharedString::default(),
            metrics: None,
            tuning: None,
            on_parts: None,
        }
    }

    /// The listbox's accessible name.
    pub fn label(mut self, label: impl Into<SharedString>) -> Self {
        self.label = label.into();
        self
    }

    /// The width, logical px.
    pub fn width(mut self, width: f32) -> Self {
        self.width = width;
        self
    }

    /// Sizes for this instance, over the theme's.
    pub fn metrics(mut self, metrics: ListMetrics) -> Self {
        self.metrics = Some(metrics);
        self
    }

    /// The feel for this instance, over the theme's.
    pub fn tuning(mut self, tuning: ListTuning) -> Self {
        self.tuning = Some(tuning);
        self
    }

    /// Debug hook: `hook` gets every drawn part each paint, in device px.
    pub fn on_parts(mut self, hook: impl Fn(&[Part], &mut Window, &mut App) + 'static) -> Self {
        self.on_parts = Some(Box::new(hook));
        self
    }
}

/// The height of a list of `rows` rows, logical px: the rows (at most the metrics' maximum) and the inset at both ends.
pub fn list_height(m: &ListMetrics, rows: usize) -> f32 {
    2. * m.inset + (rows as f32).min(m.max_rows) * m.row_h
}

impl RenderOnce for ElasticSelectList {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let tokens = cx.theme().parts.elastic_select;
        let metrics = self.metrics.unwrap_or(tokens.metrics).at_text_scale(cx);
        let tuning = self.tuning.unwrap_or(tokens.tuning);
        let state = self.state.clone();
        let (disabled, focus, rows, count) = {
            let s = state.read(cx);
            (
                s.disabled,
                s.focus.clone(),
                s.items
                    .iter()
                    .map(|i| Row {
                        label: i.label.clone(),
                        disabled: i.disabled,
                    })
                    .collect::<Vec<_>>(),
                s.items.len(),
            )
        };
        state.update(cx, |s, cx| {
            crate::slider::elastic::advance(
                &mut s.clock,
                &mut s.model,
                cx,
                |m, t| m.advance_to(t),
                |m| m.moving(),
            );
            s.model.fit(metrics);
            s.model.tuning = tuning;
        });
        let fm = cx.theme().parts.elastic_field.metrics.at_text_scale(cx);
        let paints = list_paints(cx, disabled, &fm.base);
        let font = elastic_font(window, cx);
        let width = self.width;
        let height = list_height(&metrics, count);
        let on_parts = self.on_parts;
        let paint_state = state.clone();
        let key_state = state.clone();
        let label = self.label.clone();
        div()
            .id(("elastic-select-list", state.entity_id()))
            .track_focus(&focus)
            .role(gpui::Role::ListBox)
            .aria_label(label)
            .aria_disabled(disabled)
            .w(px(width))
            .h(px(height))
            .on_key_down(move |event: &KeyDownEvent, _, cx| {
                // The list stays open: its Escape and Tab are the page's.
                let key = event.keystroke.key.as_str();
                if matches!(key, "escape" | "tab") {
                    return;
                }
                if let Some(input) = key_input(true, key) {
                    key_state.update(cx, |s, cx| s.input(input, cx));
                    cx.stop_propagation();
                } else if let Some(text) = typed_text(&event.keystroke) {
                    key_state.update(cx, |s, cx| s.type_letter(text, cx));
                    cx.stop_propagation();
                }
            })
            .child(
                canvas(
                    |_, _, _| {},
                    move |bounds, _, window, cx| {
                        let s = window.scale_factor();
                        let model = paint_state.read(cx).model.clone();
                        let frame = ListFrame {
                            origin: bounds.origin,
                            width,
                            scale: s,
                            head: 0.,
                        };
                        let parts = list_parts(&model, &frame);
                        if let Some(p) = parts.iter().find(|p| p.name == "panel") {
                            window.paint_quad(
                                cx.theme().radius.shaped(
                                    gpui::fill(logical(&p.bounds, s), paints.fill)
                                        .corner_radii(gpui::Corners::all(px(fm.radius))),
                                ),
                            );
                        }
                        paint_list(window, cx, &model, &frame, &rows, &paints, &font);
                        if let Some(hook) = &on_parts {
                            hook(&parts, window, cx);
                        }
                        if model.moving() && matches!(paint_state.read(cx).clock, Clock::Live(_)) {
                            window.request_animation_frame();
                        }
                        let tracks = row_layout(&model, &frame);
                        let row_h = metrics.row_h * s;
                        let row_at = move |y: Pixels| {
                            let y = f32::from(y) * s;
                            tracks
                                .iter()
                                .position(|(top, _)| y >= *top && y < top + row_h)
                        };
                        let press = (paint_state.clone(), focus.clone(), row_at.clone());
                        window.on_mouse_event(
                            move |event: &MouseDownEvent,
                                  phase: gpui::DispatchPhase,
                                  window,
                                  cx| {
                                if phase.bubble()
                                    && event.button == MouseButton::Left
                                    && bounds.contains(&event.position)
                                {
                                    let (state, focus, row_at) = &press;
                                    window.focus(focus, cx);
                                    if let Some(i) = row_at(event.position.y) {
                                        state.update(cx, |s, cx| s.input(ListInput::Pick(i), cx));
                                    }
                                }
                            },
                        );
                        let state = paint_state.clone();
                        window.on_mouse_event(
                            move |event: &MouseMoveEvent, phase: gpui::DispatchPhase, _, cx| {
                                if phase.bubble()
                                    && bounds.contains(&event.position)
                                    && let Some(i) = row_at(event.position.y)
                                {
                                    state.update(cx, |s, cx| {
                                        if s.active != Some(i) {
                                            s.input(ListInput::Hover(i), cx)
                                        }
                                    });
                                }
                            },
                        );
                        let state = paint_state.clone();
                        window.on_mouse_event(
                            move |event: &ScrollEvent, phase: gpui::DispatchPhase, _, cx| {
                                if phase.bubble() && bounds.contains(&event.position) {
                                    let dy =
                                        -f32::from(event.delta.pixel_delta(px(20.), bounds.size).y);
                                    state.update(cx, |s, cx| {
                                        s.show(ListIn::Wheel(dy), cx);
                                        cx.notify();
                                    });
                                }
                            },
                        );
                    },
                )
                .size_full(),
            )
    }
}

#[allow(unused_imports)]
use resolve as _;
