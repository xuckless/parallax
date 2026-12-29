// Ports from adobe/react-spectrum @ 0621b6d (Copyright 2020 Adobe. Apache-2.0, see third_party/react-aria/LICENSE):
// `packages/react-stately/src/utils/number.ts` (`snapValueToStep`), `packages/react-stately/src/numberfield/
// useNumberFieldState.ts` (`safeNextStep`: snap first, step only if the snap did not already move that way;
// `incrementToMax`, `decrementToMin`; `commit`: clamp and snap typed text, revert what does not parse),
// `packages/react-aria/src/numberfield/useNumberField.ts` (the spin button's role, values and actions on the focused
// entry), `packages/react-aria/src/spinbutton/useSpinButton.ts` (the keys: arrows step, Page Up/Down page, Home/End to the
// ends; the steppers out of the tab order, named "Increase"/"Decrease") and `NumberParser.isValidPartialNumber` (typed
// text is kept only while it can still become a number: a minus only when the range allows negatives, a point only
// with decimal digits). Behaviour from GTK's public `GtkSpinButton` documentation (read 2026-12-04, see
// third_party/libadwaita/PORTED.md): `wrap` goes around to the opposite limit when a limit is exceeded, `digits`
// decimal places, the page increment, the spin button role. GTK (LGPL): docs only.
//
// Dropped from React Aria: locales and `Intl.NumberFormat` (a plain decimal with `digits` places), percent and
// currency, the empty value (GTK always has one: empty text reverts), press-and-hold repeat (GTK's climb rate),
// wheel. Added: GTK's wrap, and G22's stepper token picking stacked arrows over − and +.

//! A spin button: a number typed or stepped with − and + (GtkSpinButton, AdwSpinRow). See
//! docs/widgets-spin-split.md.

use std::rc::Rc;

use gpui::{
    AccessibleAction, App, AppContext as _, Context, ElementId, Entity, EventEmitter,
    InteractiveElement as _, IntoElement, KeyBinding, KeyboardType, ParentElement as _, RenderOnce,
    Role, SharedString, StatefulInteractiveElement as _, StyleRefinement, Styled, Subscription,
    TextInputConfiguration, Window, div, prelude::FluentBuilder as _, px,
};

use parallax_icons::icon;

use crate::hit_reach::{hit_reach, reach};
use crate::{
    ActiveTheme as _, Button, ButtonPart, ButtonVariant, ControlSize, State, StyleSheet,
    StyledExt as _,
    actions::{SelectDown, SelectFirst, SelectLast, SelectPageDown, SelectPageUp, SelectUp},
    part_draw::STACKED_MARK,
    slider::snap_value_to_step,
    text_field::{Editing, TextField, TextFieldEvent},
};

/// A spin button's pieces, for [`SpinButton::part`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum SpinButtonPart {
    /// The row holding the entry and the steppers.
    Root,
    /// The text entry box.
    Entry,
    /// Each stepper's surface (forwarded to its `ButtonPart::Surface`).
    Stepper,
}

/// What a [`SpinButtonState`] tells its subscribers.
#[derive(Clone, Copy, Debug, PartialEq)]
#[non_exhaustive]
pub enum SpinButtonEvent {
    /// The user committed a new value (a step, a key, a screen reader action, or typed text on Enter or leaving).
    Change(f64),
}

/// A move a key, a stepper or a screen reader asks for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Spin {
    /// One step up or down (+1 or -1).
    Step(i8),
    /// One page up or down.
    Page(i8),
    /// To the minimum.
    Min,
    /// To the maximum.
    Max,
}

/// The key context the spin button's keys bind in.
const CONTEXT: &str = "SpinButton";

/// Binds useSpinButton's keys: arrows step, Page Up and Page Down page, Home and End go to the ends. Also bound at the
/// entry's depth (`SpinButton > TextField`), after the field's caret keys (`crate::init`), so these win there.
pub(crate) fn init(cx: &mut App) {
    for context in [CONTEXT, "SpinButton > TextField"] {
        cx.bind_keys([
            KeyBinding::new("up", SelectUp, Some(context)),
            KeyBinding::new("down", SelectDown, Some(context)),
            KeyBinding::new("pageup", SelectPageUp, Some(context)),
            KeyBinding::new("pagedown", SelectPageDown, Some(context)),
            KeyBinding::new("home", SelectFirst, Some(context)),
            KeyBinding::new("end", SelectLast, Some(context)),
        ]);
    }
}

/// `element` running `spin` on `state` when action `A` reaches it.
fn on_spin<A: gpui::Action>(
    element: gpui::Stateful<gpui::Div>,
    state: &Entity<SpinButtonState>,
    spin: Spin,
) -> gpui::Stateful<gpui::Div> {
    let state = state.clone();
    element.on_action(move |_: &A, window, cx| {
        state.update(cx, |state, cx| state.spin(spin, window, cx))
    })
}

/// The steppers as (direction, accessible name, icon in a row, icon stacked), in row order: − before +.
const STEPPERS: [(i8, &str, &str, &str); 2] = [
    (-1, "Decrease", "minus", "chevron-down"),
    (1, "Increase", "plus", "chevron-up"),
];

/// A spin button's range, steps and display: plain values the stepping rules read.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Range {
    pub(crate) min: f64,
    pub(crate) max: f64,
    pub(crate) step: f64,
    pub(crate) page: f64,
    pub(crate) wrap: bool,
}

impl Range {
    /// React Aria's `snapValueToStep` over this range.
    pub(crate) fn snap(&self, value: f64) -> f64 {
        snap_value_to_step(value, self.min, self.max, self.step)
    }

    /// Whether `value` sits on the limit a move by `by` heads for. The limits are the snapped ones: with an off-grid
    /// `max`, the last whole step under it is the top (React Aria: `value + step > max`).
    pub(crate) fn at_limit(&self, value: f64, by: f64) -> bool {
        match by > 0. {
            true => value >= self.snap(self.max),
            false => value <= self.snap(self.min),
        }
    }

    /// `safeNextStep` by `by` (a step or a page, signed): snap first; a snap that already moved that way is the
    /// move, else add `by` and snap. With `wrap`, a move past a limit the value sits on goes to the other limit. A
    /// zero step or page does not move.
    fn next(&self, value: f64, by: f64) -> f64 {
        if by == 0. {
            return value;
        }
        if self.wrap && self.at_limit(value, by) {
            return self.snap(if by > 0. { self.min } else { self.max });
        }
        let snapped = self.snap(value);
        if (by > 0. && snapped > value) || (by < 0. && snapped < value) {
            return snapped;
        }
        self.snap(value + by)
    }

    /// Where `spin` takes `value`.
    pub(crate) fn spin(&self, value: f64, spin: Spin) -> f64 {
        match spin {
            Spin::Step(dir) => self.next(value, self.step * f64::from(dir)),
            Spin::Page(dir) => self.next(value, self.page * f64::from(dir)),
            Spin::Min => self.snap(self.min),
            Spin::Max => self.snap(self.max),
        }
    }

    /// `commit`: typed `text` as a value clamped and snapped, or `None` when it does not parse (the text reverts).
    pub(crate) fn commit(&self, text: &str) -> Option<f64> {
        text.trim()
            .parse::<f64>()
            .ok()
            .filter(|v| v.is_finite())
            .map(|v| self.snap(v))
    }
}

/// `isValidPartialNumber`: whether typed `text` can still become a number (digits, a leading minus when `negative`,
/// one point when `decimal`).
pub(crate) fn partial_number(text: &str, negative: bool, decimal: bool) -> bool {
    let body = match (negative, text.strip_prefix('-')) {
        (true, Some(body)) => body,
        _ => text,
    };
    let mut points = 0;
    body.chars().all(|c| match c {
        '0'..='9' => true,
        '.' if decimal => {
            points += 1;
            points == 1
        }
        _ => false,
    })
}

/// `value` shown with `digits` decimal places.
pub(crate) fn format(value: f64, digits: usize) -> String {
    format!("{value:.digits$}")
}

/// A spin button's value, range and entry, held in an `Entity` the app keeps (as a slider's state).
pub struct SpinButtonState {
    value: f64,
    range: Range,
    digits: usize,
    field: Entity<TextField>,
    /// The last text the entry showed that could still become a number: invalid typing reverts to it.
    accepted: String,
    /// The text `show` last wrote: render shows the value again when its text differs, and leaving the entry with
    /// this text commits nothing (a value finer than `digits` keeps its precision).
    shown: String,
    _subscription: Subscription,
}

impl EventEmitter<SpinButtonEvent> for SpinButtonState {}

impl SpinButtonState {
    /// `value` in the range 0 to 100, step 1, page 10, no decimals, no wrap; change them with the builders
    /// (`cx.new(|cx| SpinButtonState::new(4., "Copies", window, cx).range(1., 99.))`). `label` names the entry for
    /// screen readers.
    pub fn new(
        value: f64,
        label: impl Into<SharedString>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let id = SharedString::from(format!("spin-button-{}", cx.entity_id()));
        let label = label.into();
        let field = cx.new(|cx| {
            let configuration = TextInputConfiguration {
                keyboard_type: KeyboardType::Decimal,
                ..Default::default()
            };
            TextField::new(id, cx)
                .label(label)
                .configuration(configuration)
        });
        let events = cx.subscribe_in(&field, window, |this, _, event, window, cx| match event {
            TextFieldEvent::Change => this.typed(window, cx),
            TextFieldEvent::Submit | TextFieldEvent::Blur => this.commit_text(window, cx),
            TextFieldEvent::Select(_) | TextFieldEvent::Focus => {}
        });
        Self {
            value,
            range: Range {
                min: 0.,
                max: 100.,
                step: 1.,
                page: 10.,
                wrap: false,
            },
            digits: 0,
            field,
            accepted: String::new(),
            shown: String::new(),
            _subscription: events,
        }
    }

    /// The range; [`value`](Self::value) is snapped into it.
    pub fn range(mut self, min: f64, max: f64) -> Self {
        self.range.min = min;
        self.range.max = max;
        self
    }

    /// The step (arrows, steppers) and page (Page Up, Page Down) sizes; [`value`](Self::value) is snapped to the step.
    pub fn steps(mut self, step: f64, page: f64) -> Self {
        self.range.step = step;
        self.range.page = page;
        self
    }

    /// How many decimal places the entry shows (GTK's `digits`).
    pub fn digits(mut self, digits: usize) -> Self {
        self.digits = digits;
        self
    }

    /// Whether stepping past a limit goes around to the other (GTK's `wrap`).
    pub fn wrap(mut self, wrap: bool) -> Self {
        self.range.wrap = wrap;
        self
    }

    /// The value, inside the range and on its step. Snapped on read, so the builders work in any order.
    pub fn value(&self) -> f64 {
        self.range.snap(self.value)
    }

    /// Sets the value from code, snapped into the range: no [`SpinButtonEvent`].
    pub fn set_value(&mut self, value: f64, window: &mut Window, cx: &mut Context<Self>) {
        self.value = self.range.snap(value);
        self.show(window, cx);
        cx.notify();
    }

    /// Moves by `spin` and tells subscribers when the value changed. The move starts from the entry's text when it
    /// parses, committed or not (React Aria's `increment`: type 7, press Up, get 8).
    pub(crate) fn spin(&mut self, spin: Spin, window: &mut Window, cx: &mut Context<Self>) {
        let typed = self.field.read(cx).text().trim().parse::<f64>().ok();
        let from = typed.filter(|v| v.is_finite()).unwrap_or(self.value());
        let next = self.range.spin(from, spin);
        self.settle(next, window, cx);
    }

    fn settle(&mut self, next: f64, window: &mut Window, cx: &mut Context<Self>) {
        let changed = next != self.value();
        self.value = next;
        self.show(window, cx);
        if changed {
            cx.emit(SpinButtonEvent::Change(next));
        }
        cx.notify();
    }

    /// Puts the value's text in the entry.
    fn show(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let text = format(self.value(), self.digits);
        self.shown = text.clone();
        self.accepted = text.clone();
        self.field
            .update(cx, |field, cx| field.set_text(&text, window, cx));
    }

    /// Keeps typed text that can still become a number; reverts the rest.
    fn typed(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let text = self.field.read(cx).text().to_owned();
        match partial_number(&text, self.range.min < 0., self.digits > 0) {
            true => self.accepted = text,
            false => {
                let accepted = self.accepted.clone();
                self.field
                    .update(cx, |field, cx| field.set_text(&accepted, window, cx));
            }
        }
    }

    fn commit_text(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let text = self.field.read(cx).text().to_owned();
        if text == self.shown {
            return;
        }
        match self.range.commit(&text) {
            Some(next) => self.settle(next, window, cx),
            None => self.show(window, cx),
        }
    }

    /// Before a render: the entry shows the value (after a builder changed it), takes edits unless `disabled`, and
    /// carries the spin button's semantics. The entry holds focus, so it is the spin button (React Aria's
    /// `useNumberField`, the APG spinbutton pattern): role, value, range, the shown text as `aria-valuetext`, and
    /// Increment and Decrement live on its node.
    fn prepare(
        &mut self,
        disabled: bool,
        label: Option<SharedString>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.shown != format(self.value(), self.digits) {
            self.show(window, cx);
        }
        let editing = match disabled {
            true => Editing::Disabled,
            false => Editing::Editable,
        };
        if self.field.read(cx).editing_mode() != editing {
            self.field
                .update(cx, |field, cx| field.set_editing(editing, window, cx));
        }
        let (value, range, text) = (self.value(), self.range, self.shown.clone());
        let state = cx.weak_entity();
        self.field.update(cx, |field, _| {
            field.set_a11y_override(Some(Rc::new(move |node| {
                let node = node
                    .role(Role::SpinButton)
                    .when_some(label.clone(), |node, label| node.aria_label(label))
                    .aria_numeric_value(value)
                    .aria_min_numeric_value(range.min)
                    .aria_max_numeric_value(range.max)
                    .aria_numeric_value_step(range.step)
                    .aria_value(text.clone());
                let actions = [
                    (AccessibleAction::Increment, Spin::Step(1)),
                    (AccessibleAction::Decrement, Spin::Step(-1)),
                ];
                actions
                    .into_iter()
                    .filter(|_| !disabled)
                    .fold(node, |node, (action, spin)| {
                        let state = state.clone();
                        node.on_a11y_action(action, move |_, window, cx| {
                            // The state outlives its rendered field; a dropped state has nothing to move.
                            state
                                .update(cx, |state, cx| state.spin(spin, window, cx))
                                .ok();
                        })
                    })
            })))
        });
    }
}

/// A spin button over a [`SpinButtonState`]: the entry, then − and + (or, with the theme's `parts.stepper`, stacked
/// up and down arrows). Screen readers hear a spin button with the value, minimum and maximum, which takes Increment
/// and Decrement; the entry inside it; and the two steppers, out of the tab order.
#[derive(IntoElement)]
pub struct SpinButton {
    id: ElementId,
    state: Entity<SpinButtonState>,
    style: StyleRefinement,
    parts: StyleSheet<SpinButtonPart>,
    disabled: bool,
    label: Option<SharedString>,
}

impl SpinButton {
    /// A spin button showing `state`.
    pub fn new(id: impl Into<ElementId>, state: &Entity<SpinButtonState>) -> Self {
        Self {
            id: id.into(),
            state: state.clone(),
            style: StyleRefinement::default(),
            parts: StyleSheet::default(),
            disabled: false,
            label: None,
        }
    }

    /// Ignores input and greys out.
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    /// What screen readers call the spin button.
    pub fn accessibility_label(mut self, label: impl Into<SharedString>) -> Self {
        self.label = Some(label.into());
        self
    }
}

crate::state_style::stylable!(
    SpinButton,
    SpinButtonPart,
    parts,
    "Refines `part` while the spin button is `Disabled`; the steppers add their buttons' pointer states.",
);

impl Styled for SpinButton {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}

impl RenderOnce for SpinButton {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let parts = cx.theme().styles.spin_button.then(&self.parts);
        let theme = cx.theme();
        let stacked = theme.parts.stepper.enabled;
        let metrics = theme.size.control(ControlSize::Medium);
        let disabled = self.disabled;
        let state = self.state.clone();
        state.update(cx, |state, cx| {
            state.prepare(disabled, self.label, window, cx)
        });
        let s = state.read(cx);
        let (value, range, field) = (s.value(), s.range, s.field.clone());
        let states: Vec<State> = disabled.then_some(State::Disabled).into_iter().collect();
        let resolve = |part| parts.resolve(part, &states);
        let stepper_parts = parts.forward(SpinButtonPart::Stepper, ButtonPart::Surface);
        let at_limit = |dir: i8| !range.wrap && range.at_limit(value, f64::from(dir));
        // − before + in a row; the up arrow over the down one when stacked.
        let mut steppers = STEPPERS;
        if stacked {
            steppers.reverse();
        }
        let buttons = steppers.map(|(dir, name, in_row, in_stack)| {
            let state = state.clone();
            Button::new((self.id.clone(), name))
                .debug_selector(move || format!("spin-button-{name}"))
                .variant(ButtonVariant::Ghost)
                .accessibility_label(name)
                .tab_stop(false)
                .disabled(disabled || at_limit(dir))
                .when(stacked, |b| {
                    b.min_h(px(0.))
                        .parts(StyleSheet::default().part(ButtonPart::Surface, |s| {
                            s.min_h(px(0.)).h(metrics.height / 2.).px(metrics.gap / 2.)
                        }))
                        .child(icon(in_stack).size(metrics.icon_size * STACKED_MARK))
                })
                .when(!stacked, |b| b.icon(icon(in_row).size(metrics.icon_size)))
                .parts(stepper_parts.clone())
                .on_click(move |_, window, cx| {
                    state.update(cx, |state, cx| state.spin(Spin::Step(dir), window, cx))
                })
        });
        let [first, second] = buttons;
        let size = cx.theme().size;
        let reach = reach(
            size.min_touch_target,
            metrics.height,
            px(0.),
            &stepper_parts.resolve(ButtonPart::Surface, &[]),
            window,
        );
        div()
            .id(self.id.clone())
            .debug_selector(|| "spin-button".into())
            .key_context(CONTEXT)
            .flex()
            .items_center()
            .gap(metrics.gap / 2.)
            .refine_style(&resolve(SpinButtonPart::Root))
            .when(!disabled, |this| {
                // One row per bound action (`init`).
                let this = on_spin::<SelectUp>(this, &state, Spin::Step(1));
                let this = on_spin::<SelectDown>(this, &state, Spin::Step(-1));
                let this = on_spin::<SelectPageUp>(this, &state, Spin::Page(1));
                let this = on_spin::<SelectPageDown>(this, &state, Spin::Page(-1));
                let this = on_spin::<SelectFirst>(this, &state, Spin::Min);
                on_spin::<SelectLast>(this, &state, Spin::Max)
            })
            .child(
                div()
                    .debug_selector(|| "spin-button-entry".into())
                    .flex_1()
                    .min_w(px(48.))
                    .child(field)
                    .refine_style(&resolve(SpinButtonPart::Entry)),
            )
            .map(|this| match stacked {
                true => this.child(div().flex().flex_col().child(first).child(second)),
                false => this.child(hit_reach(
                    "steppers",
                    reach,
                    div()
                        .flex()
                        .items_center()
                        .gap(metrics.gap / 2.)
                        .child(first)
                        .child(second),
                )),
            })
            .refine_style(&self.style)
    }
}

pub mod elastic; // the generic one: the owner's baseline, every number a derived field

#[cfg(test)]
mod tests;
