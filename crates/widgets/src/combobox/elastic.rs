// Ported from the owner's design: overlays.css `.ur-o-field` and `.ur-o-surface` (see [`crate::text_field::elastic`]
// and [`crate::select::elastic`]). Written for Parallax: the existing [`ComboboxState`] filters and decides, the
// elastic field shows the text, and the list below it reshapes as rows leave and return.

//! The elastic combobox: the elastic field with a chevron, and under it the elastic list, whose rows shrink away as
//! the typed text filters them and slide up to close the gap.

use std::rc::Rc;

use gpui::AppContext as _;
use gpui::{
    App, Context, InteractiveElement as _, IntoElement, KeyDownEvent, ParentElement as _,
    RenderOnce, SharedString, Styled as _, WeakEntity, Window, deferred, div, px,
};

use super::ComboboxState;
use crate::ActiveTheme as _;
use crate::actions::{SelectDown, SelectUp};
use crate::adaptive::OverlayPresentation;
use crate::fluid::Width;
use crate::select::elastic::{
    ElasticSelectTokens, ListHost, ListIn, ListMetrics, ListModel, ListRoom, ListTarget, Row,
    SelectModel, Shown, list_canvas,
};
use crate::select::elastic_list::list_height;
use crate::select_list::{ListInput, ListOwner as _, SheetBody, SheetLook, Target};
use crate::slider::elastic::{Clock, Part, Timed};
use crate::text_field::elastic::{ElasticField, ElasticFieldState};
use crate::text_scale::AtTextScale as _;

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
    /// The window's room for the list, as last painted.
    room: ListRoom,
}

impl ElasticComboboxState {
    /// Over `combo`, on the live clock.
    pub fn new(combo: gpui::Entity<ComboboxState>, cx: &mut Context<Self>) -> Self {
        let clock = Clock::live(cx);
        let text_field = combo.read(cx).field.clone();
        let field = cx.new(|cx| ElasticFieldState::new(text_field, cx));
        let target = Self::target(combo.read(cx));
        Self {
            list: ListModel::new(ListMetrics::DESIGN, target, clock.now(cx)),
            combo,
            field,
            clock,
            journal: None,
            room: ListRoom::default(),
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
    width: Width,
    max_w: Option<f32>,
    presentation: OverlayPresentation,
    on_parts: Option<PartsHook>,
}

impl ElasticCombobox {
    /// A combobox over `state`, 300 px wide.
    pub fn new(state: &gpui::Entity<ElasticComboboxState>) -> Self {
        Self {
            state: state.clone(),
            label: SharedString::default(),
            width: Width::Fixed(300.),
            max_w: None,
            presentation: OverlayPresentation::Auto,
            on_parts: None,
        }
    }

    /// The floating label.
    pub fn label(mut self, label: impl Into<SharedString>) -> Self {
        self.label = label.into();
        self
    }

    /// The width, logical px: fixed, over the 300 px default.
    pub fn width(mut self, width: f32) -> Self {
        self.width = Width::Fixed(width);
        self
    }

    /// How it takes its width, over the fixed 300 px default: [`Width::Fill`] fills the column (docs/widgets-fluid.md).
    pub fn sizing(mut self, width: Width) -> Self {
        self.width = width;
        self
    }

    /// The most it grows to while filling, logical px.
    pub fn max_w(mut self, max: f32) -> Self {
        self.max_w = Some(max);
        self
    }

    /// Where the open list shows: by the size class and the opening device ([`OverlayPresentation::Auto`], the
    /// default: under the field for a precise pointer or a wide window, a sheet holding the field and its list for
    /// touch on a compact one), or the one the app forces. A combobox has no native form: `Native` is a sheet.
    pub fn presentation(mut self, presentation: OverlayPresentation) -> Self {
        self.presentation = presentation;
        self
    }

    /// Debug hook: `hook` gets the field's parts and the list's, each paint, in device px.
    pub fn on_parts(mut self, hook: impl Fn(&[Part], &mut Window, &mut App) + 'static) -> Self {
        self.on_parts = Some(Rc::new(hook));
        self
    }
}

fn act(
    state: &gpui::Entity<ElasticComboboxState>,
    input: ListInput,
    window: &mut Window,
    cx: &mut App,
) {
    let combo = state.read(cx).combo.clone();
    combo.update(cx, |c, cx| c.apply(input, window, cx));
}

/// The combobox's keys, caught before the field's caret keys take Up, Down and Enter while the list is the target:
/// whether the key was its.
fn key(
    state: &gpui::Entity<ElasticComboboxState>,
    event: &KeyDownEvent,
    window: &mut Window,
    cx: &mut App,
) -> bool {
    let open = state.read(cx).combo.read(cx).is_open();
    if let Some(input) = key_input(open, &event.keystroke.key) {
        act(state, input, window, cx);
        true
    } else if !open && event.keystroke.key == "escape" {
        let combo = state.read(cx).combo.clone();
        combo.update(cx, |c, cx| c.clear(window, cx));
        true
    } else {
        false
    }
}

/// The list's host for [`list_canvas`]: the state's own list model, in place or in a sheet.
fn host(state: &gpui::Entity<ElasticComboboxState>, parts: Option<PartsHook>) -> ListHost {
    let (read, wheel, acts) = (state.clone(), state.clone(), state.clone());
    ListHost {
        read: Rc::new(move |cx| {
            let s = read.read(cx);
            (s.list.clone(), matches!(s.clock, Clock::Live(_)))
        }),
        wheel: Rc::new(move |dy, cx| {
            wheel.update(cx, |s, cx| {
                let t = s.clock.now(cx);
                s.list.apply(Timed {
                    t,
                    input: ListIn::Wheel(dy),
                });
                cx.notify();
            })
        }),
        act: Rc::new(move |input, window, cx| act(&acts, input, window, cx)),
        parts,
    }
}

/// The field with its chevron, which opens and closes the list; it fills the box the combobox sized.
fn field(
    state: &gpui::Entity<ElasticComboboxState>,
    label: SharedString,
    cx: &App,
) -> ElasticField {
    let s = state.read(cx);
    let toggle_state = state.clone();
    ElasticField::new(&s.field)
        .label(label)
        .sizing(Width::Fill)
        .trail(s.list.opened(), move |window, cx| {
            let open = toggle_state.read(cx).combo.read(cx).is_open();
            let input = match open {
                true => ListInput::Cancel,
                false => ListInput::Open(Target::First),
            };
            act(&toggle_state, input, window, cx);
        })
}

/// What a combobox's sheet holds (a [`SheetLook::Generic`] body): its field, moved in, over its list, in a column
/// sized as the combobox (`width`, `max_w`), with the combobox's keys. Weak, as the combobox keeps it.
fn sheet(
    state: WeakEntity<ElasticComboboxState>,
    label: SharedString,
    width: Width,
    max_w: Option<f32>,
) -> impl Fn(&mut Window, &mut App) -> SheetBody {
    move |_, _| {
        let (state, label) = (state.clone(), label.clone());
        Box::new(move |_, cx| {
            let Some(state) = state.upgrade() else {
                return Vec::new();
            };
            let ElasticSelectTokens { metrics, .. } = cx.theme().parts.elastic_select;
            let metrics = metrics.at_text_scale(cx);
            let (rows, shown) = {
                let combo = state.read(cx).combo.read(cx);
                (ElasticComboboxState::rows(combo), combo.shown.len())
            };
            let keys = state.clone();
            let min = cx
                .theme()
                .parts
                .elastic_field
                .metrics
                .at_text_scale(cx)
                .min_width();
            vec![
                width
                    .apply(div(), min, min, max_w)
                    .flex()
                    .flex_col()
                    .gap(px(metrics.gap))
                    .capture_key_down(move |event: &KeyDownEvent, window, cx| {
                        if key(&keys, event, window, cx) {
                            cx.stop_propagation();
                        }
                    })
                    .child(field(&state, label.clone(), cx))
                    .child(
                        div()
                            .w_full()
                            .h(px(list_height(&metrics, shown.max(1))))
                            .child(list_canvas(host(&state, None), rows, 0., None)),
                    )
                    .into_any_element(),
            ]
        })
    }
}

impl RenderOnce for ElasticCombobox {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let ElasticSelectTokens { metrics, tuning } = cx.theme().parts.elastic_select;
        let metrics = metrics.at_text_scale(cx);
        let metrics = self.state.read(cx).room.fit(metrics);
        let state = self.state.clone();
        let combo = state.read(cx).combo.clone();
        let (width, max_w) = (self.width, self.max_w);
        let label = self.label.clone();
        combo.update(cx, |c, _| {
            c.surface_mut().set_generic(
                self.presentation,
                SheetLook::Generic {
                    label: (!label.is_empty()).then(|| label.clone()),
                    body: Rc::new(sheet(state.downgrade(), label.clone(), width, max_w)),
                },
            )
        });
        let in_sheet = combo.read(cx).surface().in_sheet();
        let target = ElasticComboboxState::target(combo.read(cx));
        let rows = ElasticComboboxState::rows(combo.read(cx));
        state.update(cx, |s, cx| {
            crate::slider::elastic::advance(
                &mut s.clock,
                &mut s.list,
                cx,
                |m, t| m.advance_to(t),
                |m| m.moving(),
            );
            let now = s.clock.now(cx);
            s.list.fit(metrics);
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
        let fm = cx
            .theme()
            .parts
            .elastic_field
            .metrics
            .at_text_scale(cx)
            .for_label(!label.is_empty());
        let total = fm.height + fm.helper_room(fm.reserve_helper, 0.);
        let full = total + metrics.gap + 2. * metrics.inset + metrics.max_rows * metrics.row_h;
        let key_state = state.clone();
        // The field's own keys take the arrows before any key listener hears them (docs/widgets-select.md): in a
        // combobox they are these actions.
        let arrow = |key: &'static str| {
            let state = state.clone();
            move |window: &mut Window, cx: &mut App| {
                let open = state.read(cx).combo.read(cx).is_open();
                if let Some(input) = key_input(open, key) {
                    act(&state, input, window, cx);
                }
            }
        };
        let (up, down) = (arrow("up"), arrow("down"));
        // Hugging (by choice): the field's least width; the field has no content width of its own.
        let min = fm.min_width();
        let base = width
            .apply(div(), min, min, max_w)
            .id(("elastic-combobox", state.entity_id()))
            .relative()
            .h(px(total))
            .key_context(crate::combobox_root::CONTEXT)
            .on_action(move |_: &SelectUp, window, cx| up(window, cx))
            .on_action(move |_: &SelectDown, window, cx| down(window, cx))
            // Capture, so the field's caret keys do not take Up, Down and Enter while the list is the target.
            .capture_key_down(move |event: &KeyDownEvent, window, cx| {
                if key(&key_state, event, window, cx) {
                    cx.stop_propagation();
                }
            });
        let (room, under) = (state.read(cx).room.clone(), px(fm.height + metrics.gap));
        // While the list is in a sheet the field is there (one entity draws in one place): its place stays empty.
        match in_sheet {
            true => base,
            false => base.child(field(&state, label, cx)).child(
                deferred(
                    div()
                        .absolute()
                        .top(px(0.))
                        .left(px(0.))
                        .w_full()
                        .h(px(full))
                        .child(
                            gpui::canvas(
                                |_, _, _| {},
                                move |bounds, _, window, cx| {
                                    room.note(bounds.origin.y + under, window, cx)
                                },
                            )
                            .absolute()
                            .size_full(),
                        )
                        .child(list_canvas(
                            host(&state, self.on_parts),
                            rows,
                            fm.height + metrics.gap,
                            Some(fm.height),
                        )),
                )
                // A popup's priority: over a sheet or dialog that holds it (the default would paint under them). Closed,
                // the list draws nothing.
                .with_priority(crate::popup::POPUP_PRIORITY),
            ),
        }
    }
}
