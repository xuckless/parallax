//! Value in, closure out: the generic (elastic) widgets as controlled builders. The app passes its value each render
//! and gets the user's change in a closure; the widget keeps its spring model itself, keyed by the id, with
//! `window.use_keyed_state`. The pattern is Flutter's controlled widgets (`Switch` / `Slider` `value` + `onChanged`,
//! flutter/flutter packages/flutter/lib/src/material/switch.dart, slider.dart; BSD-3-Clause): the widget shows the
//! app's value, so a change the app ignores springs back.
//!
//! ```ignore
//! Switch::new("big", self.big).label("Big").on_change(cx.listener(|this, on: &bool, _, cx| {
//!     this.big = *on;
//!     cx.notify();
//! }))
//! ```
//!
//! Each builder renders exactly its `Elastic*` widget (they stay for programmatic control and harness recording,
//! over an explicit `Entity<*State>`). Names match the OS-look widgets at the crate root (`Switch`, `Button`, …) on
//! purpose, so they live in this module: `use parallax::widgets::generic::{Button, Slider, Switch};` (an explicit
//! `use` wins over the prelude's glob). See docs/widgets-generic.md.

use std::rc::Rc;

use gpui::{
    App, AppContext as _, Context, ElementId, Entity, EventEmitter, IntoElement, RenderOnce,
    SharedString, Subscription, Window,
};

use crate::button::elastic::{
    ButtonClicked, ButtonMetrics, ButtonTuning, ElasticButton, ElasticButtonState, Icon, Phase,
    Variant,
};
use crate::checkbox::elastic::{Check, CheckInput, CheckboxMetrics, CheckboxState, CheckboxTuning};
use crate::choice_kit::{Changed, ChoiceState, Motion};
use crate::radio::elastic::{RadioInput, RadioMetrics, RadioState, RadioTuning};
use crate::segmented::elastic::{
    SegmentedInput, SegmentedMetrics, SegmentedState, SegmentedTuning,
};
use crate::slider::elastic::{
    ElasticMetrics, ElasticSliderState, ElasticTuning, Hold, Input, Timed,
};
use crate::slider::{SliderEvent, SliderValue};
use crate::spin_button::elastic::{SpinInput, SpinMetrics, SpinState, SpinTuning};
use crate::switch::elastic::{
    ElasticSwitchState, SwitchChanged, SwitchInput, SwitchMetrics, SwitchTuning,
};
use crate::{
    ElasticCheckbox, ElasticRadioGroup, ElasticSegmented, ElasticSlider, ElasticSpinButton,
    ElasticSwitch,
};

/// The app's change handler (`cx.listener(…)` fits).
type OnChange<V> = Rc<dyn Fn(&V, &mut Window, &mut App)>;

/// One builder setting, applied to the elastic element once the state exists (at render).
type Edit<E> = Box<dyn FnOnce(E) -> E>;

/// An elastic state a builder can drive from the app's value. One impl per widget: the data the [`bind`] engine
/// reads.
trait Controlled: EventEmitter<Self::Event> + Sized + 'static {
    /// What the app passes in and gets back.
    type Value: Clone + PartialEq + 'static;
    /// What the state emits.
    type Event: 'static;
    /// What `event` reports to the app, given the value it passed last; None for nothing (another event, or the
    /// app's own value coming back).
    fn report(event: &Self::Event, passed: &Self::Value) -> Option<Self::Value>;
    /// The value the widget shows.
    fn shown(&self) -> Self::Value;
    /// Whether a pointer holds it: the user's value wins until the release.
    fn held(&self) -> bool;
    /// Moves to `value` with the widget's own motion; reports nothing.
    fn show(&mut self, value: Self::Value, cx: &mut Context<Self>);
}

/// A builder's memory between frames, kept by `window.use_keyed_state`: the elastic state, the value the app passed
/// last and its handler (both replaced each render, so the handler always sees the app's latest closure).
struct Binding<S: Controlled> {
    state: Entity<S>,
    passed: S::Value,
    on_change: Option<OnChange<S::Value>>,
    _changes: Subscription,
}

/// The engine: finds or makes the state under `id`, reports the user's changes to `on_change`, and moves the
/// widget to `value` when it differs and no pointer holds it.
fn bind<S: Controlled>(
    id: ElementId,
    value: S::Value,
    on_change: Option<OnChange<S::Value>>,
    make: impl FnOnce(&S::Value, &mut Context<S>) -> S,
    window: &mut Window,
    cx: &mut App,
) -> Entity<S> {
    let first = value.clone();
    let binding = window.use_keyed_state(id, cx, move |window, cx| {
        let state = cx.new(|cx| make(&first, cx));
        let this = cx.entity().downgrade();
        let changes = window.subscribe(&state, cx, move |_, event: &S::Event, window, cx| {
            let Some(binding) = this.upgrade() else {
                return;
            };
            let binding: &Binding<S> = binding.read(cx);
            let report = S::report(event, &binding.passed);
            if let (Some(value), Some(on_change)) = (report, binding.on_change.clone()) {
                on_change(&value, window, cx);
            }
        });
        Binding {
            state,
            passed: first,
            on_change: None,
            _changes: changes,
        }
    });
    let state = binding.update(cx, |b, _| {
        b.passed = value.clone();
        b.on_change = on_change;
        b.state.clone()
    });
    state.update(cx, |s, cx| {
        if !s.held() && s.shown() != value {
            s.show(value, cx);
        }
    });
    state
}

/// A choice widget's change: the new value, unless it is the app's own.
fn changed<V: PartialEq + Copy>(event: &Changed<V>, passed: &V) -> Option<V> {
    (event.0 != *passed).then_some(event.0)
}

/// Applies `input` to a choice model now, without the user-input path (no event, no journal, even when disabled):
/// the app's value is not the user's.
fn show_choice<M: Motion>(
    s: &mut ChoiceState<M>,
    input: M::Input,
    cx: &mut Context<ChoiceState<M>>,
) {
    let t = s.clock.now();
    s.model.apply(Timed { t, input });
    cx.notify();
}

impl Controlled for ElasticSwitchState {
    type Value = bool;
    type Event = SwitchChanged;
    fn report(event: &SwitchChanged, passed: &bool) -> Option<bool> {
        (event.0 != *passed).then_some(event.0)
    }
    fn shown(&self) -> bool {
        self.on()
    }
    fn held(&self) -> bool {
        matches!(self.model.hold, crate::switch::elastic::Hold::Held { .. })
    }
    fn show(&mut self, on: bool, cx: &mut Context<Self>) {
        let t = self.clock.now();
        self.model.apply(Timed {
            t,
            input: SwitchInput::Set(on),
        });
        cx.notify();
    }
}

impl Controlled for ElasticSliderState {
    type Value = f32;
    type Event = SliderEvent;
    fn report(event: &SliderEvent, passed: &f32) -> Option<f32> {
        match event {
            SliderEvent::Change(SliderValue::Single(value)) => (value != passed).then_some(*value),
            SliderEvent::Change(SliderValue::Range(..))
            | SliderEvent::Start(_)
            | SliderEvent::Release(_) => None,
        }
    }
    fn shown(&self) -> f32 {
        self.value()
    }
    fn held(&self) -> bool {
        matches!(self.model.hold, Hold::Held { .. })
    }
    fn show(&mut self, value: f32, cx: &mut Context<Self>) {
        // Through the input path, so the slider's last-emitted value moves too; its change event is the app's own
        // value and `report` drops it.
        let fraction = (value - self.min) / (self.max - self.min);
        self.input(Input::Jump(fraction.clamp(0., 1.)), cx);
    }
}

impl Controlled for ElasticButtonState {
    type Value = Phase;
    type Event = ButtonClicked;
    fn report(_: &ButtonClicked, passed: &Phase) -> Option<Phase> {
        Some(*passed)
    }
    fn shown(&self) -> Phase {
        self.phase()
    }
    fn held(&self) -> bool {
        false
    }
    fn show(&mut self, phase: Phase, cx: &mut Context<Self>) {
        self.set_phase(phase, cx);
    }
}

// The choice widgets: value type and the input that sets it. A new choice widget adds an impl like these.
impl Controlled for CheckboxState {
    type Value = Check;
    type Event = Changed<Check>;
    fn report(event: &Changed<Check>, passed: &Check) -> Option<Check> {
        changed(event, passed)
    }
    fn shown(&self) -> Check {
        self.value()
    }
    fn held(&self) -> bool {
        self.model.held()
    }
    fn show(&mut self, value: Check, cx: &mut Context<Self>) {
        show_choice(self, CheckInput::Set(value), cx);
    }
}

impl Controlled for RadioState {
    type Value = Option<usize>;
    type Event = Changed<Option<usize>>;
    fn report(event: &Changed<Option<usize>>, passed: &Option<usize>) -> Option<Option<usize>> {
        changed(event, passed)
    }
    fn shown(&self) -> Option<usize> {
        self.value()
    }
    fn held(&self) -> bool {
        self.model.held()
    }
    fn show(&mut self, value: Option<usize>, cx: &mut Context<Self>) {
        // A radio group has no input that clears it (nor has the user): `None` after a choice keeps the choice.
        if let Some(i) = value {
            show_choice(self, RadioInput::Set(i), cx);
        }
    }
}

impl Controlled for SegmentedState {
    type Value = usize;
    type Event = Changed<usize>;
    fn report(event: &Changed<usize>, passed: &usize) -> Option<usize> {
        changed(event, passed)
    }
    fn shown(&self) -> usize {
        self.value()
    }
    fn held(&self) -> bool {
        self.model.held()
    }
    fn show(&mut self, value: usize, cx: &mut Context<Self>) {
        show_choice(self, SegmentedInput::Set(value), cx);
    }
}

impl Controlled for SpinState {
    type Value = i32;
    type Event = Changed<i32>;
    fn report(event: &Changed<i32>, passed: &i32) -> Option<i32> {
        changed(event, passed)
    }
    fn shown(&self) -> i32 {
        self.value()
    }
    fn held(&self) -> bool {
        self.model.held()
    }
    fn show(&mut self, value: i32, cx: &mut Context<Self>) {
        show_choice(self, SpinInput::Set(value), cx);
    }
}

/// Wraps the app's closure as the engine's handler.
fn handler<V: 'static>(f: impl Fn(&V, &mut Window, &mut App) + 'static) -> Option<OnChange<V>> {
    Some(Rc::new(f))
}

/// Applies the builder's settings in order.
fn edited<E>(element: E, edits: Vec<Edit<E>>) -> E {
    edits.into_iter().fold(element, |e, edit| edit(e))
}

/// The generic switch, controlled: shows `on`, reports the user's toggle. Renders [`ElasticSwitch`].
#[derive(IntoElement)]
pub struct Switch {
    id: ElementId,
    on: bool,
    disabled: bool,
    on_change: Option<OnChange<bool>>,
    edits: Vec<Edit<ElasticSwitch>>,
}

impl Switch {
    /// A switch keyed `id` (unique among its siblings), showing `on`, 300 px wide, no label.
    pub fn new(id: impl Into<ElementId>, on: bool) -> Self {
        Self {
            id: id.into(),
            on,
            disabled: false,
            on_change: None,
            edits: vec![Box::new(|e| e.label(""))],
        }
    }

    /// Called with the new value when the user toggles it. Without it, a toggle springs back.
    pub fn on_change(mut self, f: impl Fn(&bool, &mut Window, &mut App) + 'static) -> Self {
        self.on_change = handler(f);
        self
    }

    /// The label at the start of the row; empty for none.
    pub fn label(mut self, label: impl Into<SharedString>) -> Self {
        let label = label.into();
        self.edits.push(Box::new(move |e| e.label(label)));
        self
    }

    /// The row's width, logical px.
    pub fn width(mut self, width: f32) -> Self {
        self.edits.push(Box::new(move |e| e.width(width)));
        self
    }

    /// Sizes for this instance, over the theme's.
    pub fn metrics(mut self, metrics: SwitchMetrics) -> Self {
        self.edits.push(Box::new(move |e| e.metrics(metrics)));
        self
    }

    /// The feel for this instance, over the theme's.
    pub fn tuning(mut self, tuning: SwitchTuning) -> Self {
        self.edits.push(Box::new(move |e| e.tuning(tuning)));
        self
    }

    /// The tier it sits on: a container's inner tier (`tier.up()`) inside a card, sheet or popover
    /// (docs/widgets-surface.md).
    pub fn tier(mut self, tier: crate::surface::SurfaceTier) -> Self {
        self.edits.push(Box::new(move |e| e.tier(tier)));
        self
    }

    /// Disabled: no input, muted colours.
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }
}

impl RenderOnce for Switch {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let state = bind(
            self.id,
            self.on,
            self.on_change,
            |on, cx| ElasticSwitchState::new(*on, cx),
            window,
            cx,
        );
        state.update(cx, |s, _| s.disabled = self.disabled);
        edited(ElasticSwitch::new(&state), self.edits)
    }
}

/// The generic slider, controlled: shows `value` (0..=100, steps of 1), reports each change while the user drags
/// or steps it. Renders [`ElasticSlider`].
#[derive(IntoElement)]
pub struct Slider {
    id: ElementId,
    value: f32,
    on_change: Option<OnChange<f32>>,
    edits: Vec<Edit<ElasticSlider>>,
}

impl Slider {
    /// A slider keyed `id` (unique among its siblings), showing `value`, 300 px wide, no label.
    pub fn new(id: impl Into<ElementId>, value: f32) -> Self {
        Self {
            id: id.into(),
            value,
            on_change: None,
            edits: vec![Box::new(|e| e.label(""))],
        }
    }

    /// Called with the new value as the user moves it. Without it, the knob springs back on release.
    pub fn on_change(mut self, f: impl Fn(&f32, &mut Window, &mut App) + 'static) -> Self {
        self.on_change = handler(f);
        self
    }

    /// The label above the track; empty for none.
    pub fn label(mut self, label: impl Into<SharedString>) -> Self {
        let label = label.into();
        self.edits.push(Box::new(move |e| e.label(label)));
        self
    }

    /// The width, logical px.
    pub fn width(mut self, width: f32) -> Self {
        self.edits.push(Box::new(move |e| e.width(width)));
        self
    }

    /// Sizes for this instance, over the theme's.
    pub fn metrics(mut self, metrics: ElasticMetrics) -> Self {
        self.edits.push(Box::new(move |e| e.metrics(metrics)));
        self
    }

    /// The feel for this instance, over the theme's.
    pub fn tuning(mut self, tuning: ElasticTuning) -> Self {
        self.edits.push(Box::new(move |e| e.tuning(tuning)));
        self
    }

    /// The tier it sits on: a container's inner tier (`tier.up()`) inside a card, sheet or popover
    /// (docs/widgets-surface.md).
    pub fn tier(mut self, tier: crate::surface::SurfaceTier) -> Self {
        self.edits.push(Box::new(move |e| e.tier(tier)));
        self
    }
}

impl RenderOnce for Slider {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let state = bind(
            self.id,
            self.value,
            self.on_change,
            |value, cx| ElasticSliderState::new(*value, cx),
            window,
            cx,
        );
        edited(ElasticSlider::new(&state), self.edits)
    }
}

/// The generic button: reports a click (pointer, tap, Space or Enter); shows the app's work [`Phase`]. Renders
/// [`ElasticButton`].
#[derive(IntoElement)]
pub struct Button {
    id: ElementId,
    label: SharedString,
    icon: Icon,
    phase: Phase,
    disabled: bool,
    on_click: Option<OnChange<Phase>>,
    edits: Vec<Edit<ElasticButton>>,
}

impl Button {
    /// A filled button keyed `id` (unique among its siblings), labelled `label`, idle.
    pub fn new(id: impl Into<ElementId>, label: impl Into<SharedString>) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
            // The elastic button's own default ("the arrow otherwise"); drawn only with an icon layout.
            icon: Icon::ArrowUp,
            phase: Phase::Idle,
            disabled: false,
            on_click: None,
            edits: Vec::new(),
        }
    }

    /// Called when the user activates it.
    pub fn on_click(mut self, f: impl Fn(&ButtonClicked, &mut Window, &mut App) + 'static) -> Self {
        self.on_click = handler(move |_: &Phase, window: &mut Window, cx: &mut App| {
            f(&ButtonClicked, window, cx)
        });
        self
    }

    /// The work phase to show: loading turns a spinner, done opens it into a tick. The app owns it.
    pub fn phase(mut self, phase: Phase) -> Self {
        self.phase = phase;
        self
    }

    /// The labels while loading and when done.
    pub fn phase_labels(
        mut self,
        loading: impl Into<SharedString>,
        done: impl Into<SharedString>,
    ) -> Self {
        let (loading, done) = (loading.into(), done.into());
        self.edits
            .push(Box::new(move |e| e.phase_labels(loading, done)));
        self
    }

    /// An icon before the label.
    pub fn icon(mut self, icon: Icon) -> Self {
        self.icon = icon;
        self.edits.push(Box::new(move |e| e.icon(icon)));
        self
    }

    /// An icon after the label.
    pub fn trailing_icon(mut self, icon: Icon) -> Self {
        self.icon = icon;
        self.edits.push(Box::new(move |e| e.trailing_icon(icon)));
        self
    }

    /// Only an icon; the label names it for assistive tech.
    pub fn icon_only(mut self, icon: Icon) -> Self {
        self.icon = icon;
        self.edits.push(Box::new(move |e| e.icon_only(icon)));
        self
    }

    /// Only the `parallax-icons` icon `name`; the label names it for assistive tech.
    pub fn icon_only_named(mut self, name: &'static str) -> Self {
        self.edits.push(Box::new(move |e| e.icon_only_named(name)));
        self
    }

    /// The fill's look.
    pub fn variant(mut self, variant: Variant) -> Self {
        self.edits.push(Box::new(move |e| e.variant(variant)));
        self
    }

    /// Sizes for this instance, over the theme's.
    pub fn metrics(mut self, metrics: ButtonMetrics) -> Self {
        self.edits.push(Box::new(move |e| e.metrics(metrics)));
        self
    }

    /// The feel for this instance, over the theme's.
    pub fn tuning(mut self, tuning: ButtonTuning) -> Self {
        self.edits.push(Box::new(move |e| e.tuning(tuning)));
        self
    }

    /// The tier it sits on: a container's inner tier (`tier.up()`) inside a card, sheet or popover
    /// (docs/widgets-surface.md).
    pub fn tier(mut self, tier: crate::surface::SurfaceTier) -> Self {
        self.edits.push(Box::new(move |e| e.tier(tier)));
        self
    }

    /// Disabled: no pointer or keys, muted colours.
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }
}

impl RenderOnce for Button {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let icon = self.icon;
        let state = bind(
            self.id,
            self.phase,
            self.on_click,
            move |_, cx| ElasticButtonState::new(icon, cx),
            window,
            cx,
        );
        state.update(cx, |s, _| s.disabled = self.disabled);
        edited(ElasticButton::new(&state, self.label), self.edits)
    }
}

/// The generic checkbox, controlled: shows `checked` (or the dash, with [`Checkbox::mixed`]), reports the user's
/// toggle. Renders [`ElasticCheckbox`].
#[derive(IntoElement)]
pub struct Checkbox {
    id: ElementId,
    checked: bool,
    mixed: bool,
    disabled: bool,
    on_change: Option<OnChange<Check>>,
    edits: Vec<Edit<ElasticCheckbox>>,
}

impl Checkbox {
    /// A checkbox keyed `id` (unique among its siblings), showing `checked`, 300 px wide, no label.
    pub fn new(id: impl Into<ElementId>, checked: bool) -> Self {
        Self {
            id: id.into(),
            checked,
            mixed: false,
            disabled: false,
            on_change: None,
            edits: vec![Box::new(|e| e.label(""))],
        }
    }

    /// Called with the new value when the user toggles it (a click on the dash checks it, as Flutter's
    /// `tristate`). Without it, a toggle springs back.
    pub fn on_change(mut self, f: impl Fn(&bool, &mut Window, &mut App) + 'static) -> Self {
        self.on_change = handler(move |check: &Check, window: &mut Window, cx: &mut App| {
            f(&(*check == Check::On), window, cx)
        });
        self
    }

    /// Shows the dash (some of a set) in place of `checked`.
    pub fn mixed(mut self, mixed: bool) -> Self {
        self.mixed = mixed;
        self
    }

    /// The label after the box; empty for none.
    pub fn label(mut self, label: impl Into<SharedString>) -> Self {
        let label = label.into();
        self.edits.push(Box::new(move |e| e.label(label)));
        self
    }

    /// The row's width, logical px.
    pub fn width(mut self, width: f32) -> Self {
        self.edits.push(Box::new(move |e| e.width(width)));
        self
    }

    /// Sizes for this instance, over the theme's.
    pub fn metrics(mut self, metrics: CheckboxMetrics) -> Self {
        self.edits.push(Box::new(move |e| e.metrics(metrics)));
        self
    }

    /// The feel for this instance, over the theme's.
    pub fn tuning(mut self, tuning: CheckboxTuning) -> Self {
        self.edits.push(Box::new(move |e| e.tuning(tuning)));
        self
    }

    /// Disabled: no input, muted colours.
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }
}

impl RenderOnce for Checkbox {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        // (mixed, checked) → what the box shows.
        let value = match (self.mixed, self.checked) {
            (true, _) => Check::Mixed,
            (false, true) => Check::On,
            (false, false) => Check::Off,
        };
        let state = bind(
            self.id,
            value,
            self.on_change,
            |value, cx| CheckboxState::checkbox(*value, cx),
            window,
            cx,
        );
        state.update(cx, |s, _| s.disabled = self.disabled);
        edited(ElasticCheckbox::new(&state), self.edits)
    }
}

/// The generic radio group, controlled: shows `chosen` (one of `labels`, or none yet), reports the user's choice.
/// Renders [`ElasticRadioGroup`]. The number of radios is read when the group is first shown.
#[derive(IntoElement)]
pub struct RadioGroup {
    id: ElementId,
    chosen: Option<usize>,
    labels: Vec<SharedString>,
    disabled: bool,
    on_change: Option<OnChange<Option<usize>>>,
    edits: Vec<Edit<ElasticRadioGroup>>,
}

impl RadioGroup {
    /// A group keyed `id` (unique among its siblings), one radio per label, showing `chosen`, 300 px wide.
    pub fn new(
        id: impl Into<ElementId>,
        chosen: Option<usize>,
        labels: impl IntoIterator<Item = impl Into<SharedString>>,
    ) -> Self {
        Self {
            id: id.into(),
            chosen,
            labels: labels.into_iter().map(Into::into).collect(),
            disabled: false,
            on_change: None,
            edits: Vec::new(),
        }
    }

    /// Called with the chosen index when the user chooses. Without it, a choice springs back.
    pub fn on_change(mut self, f: impl Fn(&usize, &mut Window, &mut App) + 'static) -> Self {
        self.on_change = handler(
            move |chosen: &Option<usize>, window: &mut Window, cx: &mut App| {
                if let Some(i) = chosen {
                    f(i, window, cx);
                }
            },
        );
        self
    }

    /// The group's width, logical px.
    pub fn width(mut self, width: f32) -> Self {
        self.edits.push(Box::new(move |e| e.width(width)));
        self
    }

    /// Sizes for this instance, over the theme's.
    pub fn metrics(mut self, metrics: RadioMetrics) -> Self {
        self.edits.push(Box::new(move |e| e.metrics(metrics)));
        self
    }

    /// The feel for this instance, over the theme's.
    pub fn tuning(mut self, tuning: RadioTuning) -> Self {
        self.edits.push(Box::new(move |e| e.tuning(tuning)));
        self
    }

    /// Disabled: no input, muted colours.
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }
}

impl RenderOnce for RadioGroup {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let n = self.labels.len();
        let state = bind(
            self.id,
            self.chosen,
            self.on_change,
            move |chosen, cx| RadioState::radio(n, *chosen, cx),
            window,
            cx,
        );
        state.update(cx, |s, _| s.disabled = self.disabled);
        edited(ElasticRadioGroup::new(&state, self.labels), self.edits)
    }
}

/// The generic segmented control, controlled: shows segment `chosen`, reports the user's choice. Renders
/// [`ElasticSegmented`]. The number of segments is read when the control is first shown.
#[derive(IntoElement)]
pub struct Segmented {
    id: ElementId,
    chosen: usize,
    labels: Vec<SharedString>,
    disabled: bool,
    on_change: Option<OnChange<usize>>,
    edits: Vec<Edit<ElasticSegmented>>,
}

impl Segmented {
    /// A control keyed `id` (unique among its siblings), one segment per label, showing `chosen`.
    pub fn new(
        id: impl Into<ElementId>,
        chosen: usize,
        labels: impl IntoIterator<Item = impl Into<SharedString>>,
    ) -> Self {
        Self {
            id: id.into(),
            chosen,
            labels: labels.into_iter().map(Into::into).collect(),
            disabled: false,
            on_change: None,
            edits: Vec::new(),
        }
    }

    /// Called with the chosen index when the user chooses. Without it, a choice springs back.
    pub fn on_change(mut self, f: impl Fn(&usize, &mut Window, &mut App) + 'static) -> Self {
        self.on_change = handler(f);
        self
    }

    /// Sizes for this instance, over the theme's.
    pub fn metrics(mut self, metrics: SegmentedMetrics) -> Self {
        self.edits.push(Box::new(move |e| e.metrics(metrics)));
        self
    }

    /// The feel for this instance, over the theme's.
    pub fn tuning(mut self, tuning: SegmentedTuning) -> Self {
        self.edits.push(Box::new(move |e| e.tuning(tuning)));
        self
    }

    /// Disabled: no input, muted colours.
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }
}

impl RenderOnce for Segmented {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let n = self.labels.len();
        let state = bind(
            self.id,
            self.chosen,
            self.on_change,
            move |chosen, cx| SegmentedState::segmented(n, *chosen, cx),
            window,
            cx,
        );
        state.update(cx, |s, _| s.disabled = self.disabled);
        edited(ElasticSegmented::new(&state, self.labels), self.edits)
    }
}

/// The generic spin button (stepper), controlled: shows `value`, reports each step. Renders
/// [`ElasticSpinButton`]. The range and step are read when it is first shown.
#[derive(IntoElement)]
pub struct SpinButton {
    id: ElementId,
    value: i32,
    label: SharedString,
    range: (i32, i32, i32),
    disabled: bool,
    on_change: Option<OnChange<i32>>,
    edits: Vec<Edit<ElasticSpinButton>>,
}

impl SpinButton {
    /// A spin button keyed `id` (unique among its siblings), showing `value` in 0..=100 by 1, named `label` for the
    /// screen reader, 300 px wide.
    pub fn new(id: impl Into<ElementId>, value: i32, label: impl Into<SharedString>) -> Self {
        Self {
            id: id.into(),
            value,
            label: label.into(),
            range: (0, 100, 1),
            disabled: false,
            on_change: None,
            edits: Vec::new(),
        }
    }

    /// Called with the new value at each step. Without it, a step springs back.
    pub fn on_change(mut self, f: impl Fn(&i32, &mut Window, &mut App) + 'static) -> Self {
        self.on_change = handler(f);
        self
    }

    /// The values `min..=max`, by `step`.
    pub fn range(mut self, min: i32, max: i32, step: i32) -> Self {
        self.range = (min, max, step);
        self
    }

    /// The box's width, logical px.
    pub fn width(mut self, width: f32) -> Self {
        self.edits.push(Box::new(move |e| e.width(width)));
        self
    }

    /// Sizes for this instance, over the theme's.
    pub fn metrics(mut self, metrics: SpinMetrics) -> Self {
        self.edits.push(Box::new(move |e| e.metrics(metrics)));
        self
    }

    /// The feel for this instance, over the theme's.
    pub fn tuning(mut self, tuning: SpinTuning) -> Self {
        self.edits.push(Box::new(move |e| e.tuning(tuning)));
        self
    }

    /// Disabled: no input, muted colours.
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }
}

impl RenderOnce for SpinButton {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let (min, max, step) = self.range;
        let state = bind(
            self.id,
            self.value,
            self.on_change,
            move |value, cx| SpinState::spin_button(min, max, step, *value, cx),
            window,
            cx,
        );
        state.update(cx, |s, _| s.disabled = self.disabled);
        edited(ElasticSpinButton::new(&state, self.label), self.edits)
    }
}
