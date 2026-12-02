// Ported from longbridge/gpui-kit crates/base/src/slider.rs @ 57db94a. Copyright 2024 - 2026 Longbridge. Apache-2.0,
// see third_party/gpui-kit/LICENSE.
//
// Dropped: `ValueMapping` (logarithmic and custom mappings, whose builders assert) and the deprecated `SliderScale`;
// the unstyled parts `SliderTrack`, `SliderIndicator` and `SliderThumb` (one themed `Slider` draws track, fill and
// thumbs); the cached `percentage` (computed from the value when drawn); the test-support observation and the
// retained-views test (gpui-fast). Changed: `dragging` and `touch_drag` are one `Drag` state; a touch drag competes
// for the touch (wins past the touch slop of the platform behaviour row, so a tap stays a tap that jumps the thumb)
// instead of claiming it at touch down; a range slider's thumbs are each a focusable slider node with its own keys
// (the WAI-ARIA multi-thumb slider) instead of the keys moving the end thumb only. Added: themed track, fill and
// thumbs, thumb motion on the theme's `motion.toggle`, touch-target hit area.

//! A slider: one value or a range, horizontal or vertical, on a step grid; keys, pointer, touch and screen readers.

use std::ops::Range;

use gpui::{
    AccessibleAction, Along as _, App, AppContext as _, Axis, Bounds, Context, Div, Empty, Entity,
    EntityId, EventEmitter, FocusHandle, HitboxBehavior, InteractiveElement, IntoElement,
    KeyDownEvent, Keystroke, MouseButton, Orientation, ParentElement, Pixels, Point, Render,
    RenderOnce, Role, SharedString, Stateful, StatefulInteractiveElement, StyleRefinement, Styled,
    TouchDragEvent, TouchDragKind, TouchDragStart, TouchPhase, Window, accesskit::ActionData,
    canvas, div, prelude::FluentBuilder as _, px, relative,
};

use crate::{
    ActiveTheme as _, LayoutDirection,
    a11y_disabled::A11yDisabledExt as _,
    toggle_control::{ThumbMotion, ink},
};

/// Events emitted by the [`SliderState`].
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum SliderEvent {
    /// The value changed while the user moves a thumb.
    Change(SliderValue),
    /// The user let go after a press or drag, and after each key or screen reader step.
    Release(SliderValue),
}

/// A slider's value: one value, or a range from a start thumb to an end thumb.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum SliderValue {
    Single(f32),
    Range(f32, f32),
}

impl std::fmt::Display for SliderValue {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            SliderValue::Single(value) => write!(f, "{value}"),
            SliderValue::Range(start, end) => write!(f, "{start}..{end}"),
        }
    }
}

impl From<f32> for SliderValue {
    fn from(value: f32) -> Self {
        SliderValue::Single(value)
    }
}

impl From<(f32, f32)> for SliderValue {
    fn from(value: (f32, f32)) -> Self {
        SliderValue::Range(value.0, value.1)
    }
}

impl From<Range<f32>> for SliderValue {
    fn from(value: Range<f32>) -> Self {
        SliderValue::Range(value.start, value.end)
    }
}

impl SliderValue {
    /// Clamps the value into `min..=max`.
    pub fn clamp(self, min: f32, max: f32) -> Self {
        match self {
            SliderValue::Single(value) => SliderValue::Single(value.clamp(min, max)),
            SliderValue::Range(start, end) => {
                SliderValue::Range(start.clamp(min, max), end.clamp(min, max))
            }
        }
    }

    /// Whether this is a range.
    pub fn is_range(&self) -> bool {
        matches!(self, SliderValue::Range(_, _))
    }

    /// The start value (a single value's only one).
    pub fn start(&self) -> f32 {
        match self {
            SliderValue::Single(value) | SliderValue::Range(value, _) => *value,
        }
    }

    /// The end value (a single value's only one).
    pub fn end(&self) -> f32 {
        match self {
            SliderValue::Single(value) | SliderValue::Range(_, value) => *value,
        }
    }

    /// The value of `thumb`.
    pub fn thumb(&self, thumb: Thumb) -> f32 {
        match thumb {
            Thumb::Start => self.start(),
            Thumb::End => self.end(),
        }
    }

    /// Moves `thumb` to `value`, never past the other thumb. A single value has only the end thumb.
    fn set_thumb(&mut self, thumb: Thumb, value: f32) {
        *self = match (*self, thumb) {
            (SliderValue::Range(_, end), Thumb::Start) => SliderValue::Range(value.min(end), end),
            (SliderValue::Range(start, _), Thumb::End) => {
                SliderValue::Range(start, value.max(start))
            }
            (SliderValue::Single(_), _) => SliderValue::Single(value),
        };
    }
}

/// A slider's thumbs: a range has both, a single value only `End`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Thumb {
    Start,
    End,
}

impl Thumb {
    /// The thumbs a value has, in order.
    fn of(value: SliderValue) -> &'static [Thumb] {
        if value.is_range() {
            &[Thumb::Start, Thumb::End]
        } else {
            &[Thumb::End]
        }
    }
}

/// What holds a slider's thumb, if anything.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Drag {
    Idle,
    /// A mouse (or a tap's synthesized press) holds `thumb`.
    Pointer(Thumb),
    /// A touch on the slider was offered as a drag and the slider competes for it, until it travels past the slop.
    TouchOffered {
        start_position: Point<Pixels>,
    },
    /// A touch drag won: it moves `thumb`. Every event of one drag carries the same start.
    Touch {
        start_position: Point<Pixels>,
        thumb: Thumb,
    },
}

impl Drag {
    /// Whether a pointer or finger holds a thumb (so the thumb follows it without animating).
    fn holds_thumb(self) -> bool {
        match self {
            Drag::Pointer(_) | Drag::Touch { .. } => true,
            Drag::Idle | Drag::TouchOffered { .. } => false,
        }
    }
}

/// A slider's value, range and step, and the track geometry pointer input maps through.
pub struct SliderState {
    min: f32,
    max: f32,
    step: f32,
    value: SliderValue,
    /// The track's bounds when last drawn.
    bounds: Bounds<Pixels>,
    drag: Drag,
}

impl EventEmitter<SliderEvent> for SliderState {}

impl SliderState {
    /// 0 to 100 in steps of 1, at 0.
    pub fn new() -> Self {
        Self {
            min: 0.0,
            max: 100.0,
            step: 1.0,
            value: SliderValue::Single(0.),
            bounds: Bounds::default(),
            drag: Drag::Idle,
        }
    }

    /// Sets the minimum, default 0.
    pub fn min(mut self, min: f32) -> Self {
        self.min = min;
        self
    }

    /// Sets the maximum, default 100.
    pub fn max(mut self, max: f32) -> Self {
        self.max = max;
        self
    }

    /// Sets the step, default 1. A step that is not a positive finite number makes the slider continuous.
    pub fn step(mut self, step: f32) -> Self {
        self.step = step;
        self
    }

    /// Sets the starting value: an `f32` for one thumb, a tuple or range for two.
    pub fn default_value(mut self, value: impl Into<SliderValue>) -> Self {
        self.value = value.into();
        self
    }

    /// Sets the value.
    pub fn set_value(&mut self, value: impl Into<SliderValue>, cx: &mut Context<Self>) {
        self.value = value.into();
        cx.notify();
    }

    pub fn value(&self) -> SliderValue {
        self.value
    }

    pub fn min_value(&self) -> f32 {
        self.min
    }

    pub fn max_value(&self) -> f32 {
        self.max
    }

    pub fn step_value(&self) -> f32 {
        self.step
    }

    /// What a key and a screen reader's Increment and Decrement move a thumb by, and the step screen readers hear:
    /// the step, or a hundredth of the range for a continuous slider.
    pub fn accessibility_step(&self) -> f32 {
        if is_step(self.step) {
            self.step
        } else {
            (self.max - self.min) / 100.
        }
    }

    /// Where `value` sits along the track, from 0 at `min` to 1 at `max`.
    fn value_to_fraction(&self, value: f32) -> f32 {
        let range = self.max - self.min;
        if range <= 0.0 {
            return 0.0;
        }
        // Not `clamp`: while a builder is between its `min` and `max`, `min` can stand above `max`.
        (value.min(self.max).max(self.min) - self.min) / range
    }

    /// Where the fill starts and ends along the track (a single value's starts at 0).
    pub fn fractions(&self) -> Range<f32> {
        let start = match self.value {
            SliderValue::Single(_) => 0.,
            SliderValue::Range(start, _) => self.value_to_fraction(start),
        };
        start..self.value_to_fraction(self.value.end())
    }

    /// How far `position` is from the minimum end: the start edge of a horizontal slider (the right in RTL) or the
    /// bottom of a vertical one.
    fn offset_along(&self, axis: Axis, position: Point<Pixels>, rtl: bool) -> Pixels {
        match (axis, rtl) {
            (Axis::Vertical, _) => self.bounds.bottom() - position.y,
            (Axis::Horizontal, true) => self.bounds.right() - position.x,
            (Axis::Horizontal, false) => position.x - self.bounds.left(),
        }
    }

    /// The thumb a press at `position` moves: the nearer one of a range.
    fn nearer_thumb(&self, axis: Axis, position: Point<Pixels>, rtl: bool) -> Thumb {
        if !self.value.is_range() {
            return Thumb::End;
        }
        let along = self.offset_along(axis, position, rtl) / self.bounds.size.along(axis);
        let fractions = self.fractions();
        if along < (fractions.start + fractions.end) / 2. {
            Thumb::Start
        } else {
            Thumb::End
        }
    }

    /// Moves `thumb` to the step nearest `position`, without passing the other thumb, and emits a change.
    fn move_thumb_to(
        &mut self,
        axis: Axis,
        position: Point<Pixels>,
        thumb: Thumb,
        rtl: bool,
        cx: &mut Context<Self>,
    ) {
        let total = self.bounds.size.along(axis);
        if total <= px(0.) {
            return;
        }
        let fraction = self.offset_along(axis, position, rtl).clamp(px(0.), total) / total;
        let target = self.min + (self.max - self.min) * fraction;
        self.value = thumb_value_at(self.value, thumb, target, self.min, self.max, self.step);
        cx.emit(SliderEvent::Change(self.value));
        cx.notify();
    }

    /// Moves `thumb` by `delta`, as a key and a screen reader's Increment and Decrement do, and emits a change then a
    /// release if it moved. The thumb lands on the step grid counted from `min` and stops at the other thumb and at
    /// the ends.
    pub fn step_thumb(&mut self, thumb: Thumb, delta: f32, cx: &mut Context<Self>) {
        let value = step_thumb(self.value, thumb, delta, self.min, self.max, self.step);
        self.commit(value, cx);
    }

    /// A screen reader's SetValue on `thumb`: the step nearest `target`.
    fn set_thumb_value(&mut self, thumb: Thumb, data: Option<&ActionData>, cx: &mut Context<Self>) {
        let Some(ActionData::NumericValue(target)) = data else {
            return;
        };
        if !target.is_finite() || !steppable(self.value, self.min, self.max) {
            return;
        }
        let value = thumb_value_at(
            self.value,
            thumb,
            *target as f32,
            self.min,
            self.max,
            self.step,
        );
        self.commit(value, cx);
    }

    fn commit(&mut self, value: SliderValue, cx: &mut Context<Self>) {
        // A NaN never equals itself: `steppable` kept it out before here.
        if value != self.value {
            self.set_value(value, cx);
            cx.emit(SliderEvent::Change(value));
            // A key or screen reader step is a whole gesture.
            cx.emit(SliderEvent::Release(value));
        }
    }

    /// Ends a press or drag: emits a release if a thumb was held.
    fn release(&mut self, cx: &mut Context<Self>) {
        let held = self.drag.holds_thumb();
        self.drag = Drag::Idle;
        if held {
            cx.emit(SliderEvent::Release(self.value));
            cx.notify();
        }
    }

    /// A touch drag event on a slider whose touch layer is hit (`hit`, at the drag's start) along `axis`.
    fn touch_drag(
        &mut self,
        event: &TouchDragEvent,
        axis: Axis,
        hit: bool,
        rtl: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let start_position = event.start_position;
        match (event.phase, event.start, self.drag) {
            // The offer at touch down: compete, so a tap stays a tap and a drag wins past the slop.
            (TouchPhase::Started, TouchDragStart::Down, _) => {
                self.release(cx);
                if hit && !window.default_prevented() {
                    window.compete_for_touch_drag(touch_drag_kind(axis));
                    self.drag = Drag::TouchOffered { start_position };
                }
            }
            // Won past the slop.
            (
                TouchPhase::Started,
                TouchDragStart::PastSlop(_),
                Drag::TouchOffered {
                    start_position: offered,
                },
            ) if offered == start_position => {
                cx.stop_propagation();
                let thumb = self.nearer_thumb(axis, start_position, rtl);
                self.drag = Drag::Touch {
                    start_position,
                    thumb,
                };
                self.move_thumb_to(axis, event.position, thumb, rtl, cx);
            }
            (
                TouchPhase::Moved,
                _,
                Drag::Touch {
                    start_position: s,
                    thumb,
                },
            ) if s == start_position => {
                cx.stop_propagation();
                self.move_thumb_to(axis, event.position, thumb, rtl, cx);
            }
            (
                TouchPhase::Ended | TouchPhase::Cancelled,
                _,
                Drag::Touch {
                    start_position: s, ..
                },
            ) if s == start_position => {
                cx.stop_propagation();
                self.release(cx);
            }
            _ => {}
        }
    }
}

impl Default for SliderState {
    fn default() -> Self {
        Self::new()
    }
}

/// The touch drag a slider competes for: horizontal travel for a horizontal slider, any travel for a vertical one
/// (GPUI has no vertical-only kind).
fn touch_drag_kind(axis: Axis) -> TouchDragKind {
    match axis {
        Axis::Horizontal => TouchDragKind::Horizontal,
        Axis::Vertical => TouchDragKind::Pan,
    }
}

/// How far a key moves a thumb, in what unit.
#[derive(Clone, Copy)]
enum KeyUnit {
    Step,
    /// Ten steps (Page Up, Page Down).
    Page,
    /// The whole range (Home, End).
    Range,
}

/// Steps Page Up and Page Down move a thumb.
const PAGE_STEPS: f32 = 10.;

/// The WAI-ARIA slider keys: (key, direction toward the end, unit, mirrored on a horizontal slider in right to left).
/// Add a key with a row.
const KEYS: [(&str, f32, KeyUnit, bool); 8] = [
    ("right", 1., KeyUnit::Step, true),
    ("left", -1., KeyUnit::Step, true),
    ("up", 1., KeyUnit::Step, false),
    ("down", -1., KeyUnit::Step, false),
    ("pageup", 1., KeyUnit::Page, false),
    ("pagedown", -1., KeyUnit::Page, false),
    ("home", -1., KeyUnit::Range, false),
    ("end", 1., KeyUnit::Range, false),
];

/// How far `keystroke` moves a thumb, or `None` for another key or one held with a modifier.
fn key_delta(keystroke: &Keystroke, axis: Axis, rtl: bool, step: f32, range: f32) -> Option<f32> {
    if keystroke.modifiers.modified() {
        return None;
    }
    let (_, direction, unit, mirrored) = KEYS
        .iter()
        .find(|(key, ..)| *key == keystroke.key.as_str())?;
    // A horizontal slider grows to the left in a right-to-left layout.
    let flip = if *mirrored && rtl && axis == Axis::Horizontal {
        -1.
    } else {
        1.
    };
    let amount = match unit {
        KeyUnit::Step => step,
        KeyUnit::Page => step * PAGE_STEPS,
        KeyUnit::Range => range,
    };
    Some(direction * flip * amount)
}

/// Whether `step` divides the range into steps: a positive finite number.
fn is_step(step: f32) -> bool {
    step > 0. && step.is_finite()
}

/// `value` on the nearest step counted from `min`, kept inside the range. A step that is not a positive finite
/// number leaves the value continuous.
fn snap_to_step(value: f32, min: f32, max: f32, step: f32) -> f32 {
    if !is_step(step) {
        return value;
    }
    (min + ((value - min) / step).round() * step)
        .min(max)
        .max(min)
}

/// Whether `value` can be stepped inside `min..=max`: not for a NaN value or bound, a `min` above `max`, or a range
/// whose start is past its end.
fn steppable(value: SliderValue, min: f32, max: f32) -> bool {
    let (start, end) = (value.start(), value.end());
    min <= max && !start.is_nan() && !end.is_nan() && (!value.is_range() || start <= end)
}

/// `value` with `thumb` moved by `delta` and snapped to the step grid, inside `min..=max` and not past the other
/// thumb. A value that is not [`steppable`] comes back unchanged.
fn step_thumb(
    value: SliderValue,
    thumb: Thumb,
    delta: f32,
    min: f32,
    max: f32,
    step: f32,
) -> SliderValue {
    if !steppable(value, min, max) {
        return value;
    }
    thumb_value_at(value, thumb, value.thumb(thumb) + delta, min, max, step)
}

fn thumb_value_at(
    mut value: SliderValue,
    thumb: Thumb,
    target: f32,
    min: f32,
    max: f32,
    step: f32,
) -> SliderValue {
    value.set_thumb(
        thumb,
        snap_to_step(target, min, max, step).min(max).max(min),
    );
    value
}

/// The value a pointer drag carries: the slider it started on.
#[derive(Clone)]
struct SliderDrag(EntityId);

impl Render for SliderDrag {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        Empty
    }
}

/// Per-slider state kept across frames: each thumb's focus handle and animated position, in [`Thumb`] order.
struct SliderView {
    focus: [FocusHandle; 2],
    thumbs: [ThumbMotion; 2],
}

/// A slider: a track, a fill and one or two thumbs, from the theme. Its hit area is at least the touch-target
/// minimum across the track; GPUI's [`Styled`] API styles that outer box (a vertical slider fills its parent's
/// height unless given one).
///
/// Keys (focused): arrows a step (left and right mirrored in right to left), Page Up and Page Down ten, Home and End
/// to the ends. Pointer: a press jumps the nearer thumb there and a drag moves it. Touch: a tap jumps, a drag past
/// the touch slop moves the thumb. Screen readers: a slider node with value, minimum, maximum and step that takes
/// Increment, Decrement and SetValue; a range has one such node per thumb.
#[derive(IntoElement)]
pub struct Slider {
    state: Entity<SliderState>,
    axis: Axis,
    disabled: bool,
    accessibility_label: Option<SharedString>,
    tab_index: isize,
    base: Stateful<Div>,
}

impl Slider {
    pub fn new(state: &Entity<SliderState>) -> Self {
        Self {
            base: div().id(("slider", state.entity_id())),
            state: state.clone(),
            axis: Axis::Horizontal,
            disabled: false,
            accessibility_label: None,
            tab_index: 0,
        }
    }

    pub fn horizontal(self) -> Self {
        self.axis(Axis::Horizontal)
    }

    pub fn vertical(self) -> Self {
        self.axis(Axis::Vertical)
    }

    pub fn axis(mut self, axis: Axis) -> Self {
        self.axis = axis;
        self
    }

    /// Sets whether the slider ignores input. A disabled slider is skipped by Tab and reads as disabled.
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    /// Sets the name screen readers read (each thumb's, for a range).
    pub fn accessibility_label(mut self, label: impl Into<SharedString>) -> Self {
        self.accessibility_label = Some(label.into());
        self
    }

    /// Sets the focus traversal index. The default is `0`.
    pub fn tab_index(mut self, tab_index: isize) -> Self {
        self.tab_index = tab_index;
        self
    }
}

impl crate::Disableable for Slider {
    fn disabled(self, disabled: bool) -> Self {
        Slider::disabled(self, disabled)
    }
}

impl Styled for Slider {
    fn style(&mut self) -> &mut StyleRefinement {
        self.base.style()
    }
}

impl InteractiveElement for Slider {
    fn interactivity(&mut self) -> &mut gpui::Interactivity {
        self.base.interactivity()
    }
}

impl StatefulInteractiveElement for Slider {}

/// What a thumb's slider node needs: its own value bounds, focus and the shared settings.
struct ThumbNode<'a> {
    thumb: Thumb,
    state: &'a Entity<SliderState>,
    focus: &'a FocusHandle,
    label: Option<SharedString>,
    axis: Axis,
    disabled: bool,
    tab_index: isize,
}

impl ThumbNode<'_> {
    /// Makes `element` the slider node of this thumb: role, value, bounds (a range's thumb stops at the other),
    /// focus, keys and screen reader actions.
    fn apply(self, element: Stateful<Div>, window: &Window, cx: &App) -> Stateful<Div> {
        let Self {
            thumb,
            state,
            focus,
            label,
            axis,
            disabled,
            tab_index,
        } = self;
        let s = state.read(cx);
        let (min, max) = match (s.value, thumb) {
            (SliderValue::Range(_, end), Thumb::Start) => (s.min, end),
            (SliderValue::Range(start, _), Thumb::End) => (start, s.max),
            (SliderValue::Single(_), _) => (s.min, s.max),
        };
        let step = s.accessibility_step();
        let actions: [(AccessibleAction, f32); 2] = [
            (AccessibleAction::Increment, step),
            (AccessibleAction::Decrement, -step),
        ];
        element
            .role(Role::Slider)
            .when_some(label, |this, label| this.aria_label(label))
            .aria_numeric_value(f64::from(s.value.thumb(thumb)))
            .aria_min_numeric_value(f64::from(min))
            .aria_max_numeric_value(f64::from(max))
            .aria_numeric_value_step(f64::from(step))
            .aria_orientation(match axis {
                Axis::Horizontal => Orientation::Horizontal,
                Axis::Vertical => Orientation::Vertical,
            })
            // Keep the current focus in the dispatch tree when the slider is disabled while focused, so Tab can
            // still leave in either direction.
            .when(!disabled || focus.is_focused(window), |this| {
                this.track_focus(&focus.clone().tab_index(tab_index).tab_stop(!disabled))
            })
            .when(!disabled, |this| {
                let this = actions.into_iter().fold(this, |this, (action, delta)| {
                    let state = state.clone();
                    this.on_a11y_action(action, move |_, _, cx| {
                        state.update(cx, |state, cx| state.step_thumb(thumb, delta, cx));
                    })
                });
                let set_value = state.clone();
                let keys = state.clone();
                this.on_a11y_action(AccessibleAction::SetValue, move |data, _, cx| {
                    set_value.update(cx, |state, cx| state.set_thumb_value(thumb, data, cx));
                })
                .on_key_down(move |event: &KeyDownEvent, _, cx| {
                    let rtl = LayoutDirection::global(cx).is_rtl();
                    keys.update(cx, |state, cx| {
                        let range = state.max - state.min;
                        let step = state.accessibility_step();
                        if let Some(delta) = key_delta(&event.keystroke, axis, rtl, step, range) {
                            state.step_thumb(thumb, delta, cx);
                            cx.stop_propagation();
                        }
                    });
                })
            })
    }
}

impl RenderOnce for Slider {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = cx.theme();
        let (colors, size, t) = (theme.colors, theme.size, theme.size.toggles);
        let radius = theme.radius.full;
        let (transition, reduce_motion) = (theme.motion.toggle.clone(), theme.motion.reduce_motion);
        let (axis, disabled) = (self.axis, self.disabled);
        let rtl = LayoutDirection::global(cx).is_rtl();
        let entity_id = self.state.entity_id();

        let (value, fractions, held) = {
            let s = self.state.read(cx);
            (s.value, s.fractions(), s.drag.holds_thumb())
        };
        let view = window.use_keyed_state(("slider-view", entity_id), cx, |_, cx| SliderView {
            focus: [cx.focus_handle(), cx.focus_handle()],
            thumbs: [fractions.start, fractions.end].map(|at| ThumbMotion::new(at, reduce_motion)),
        });
        // A held thumb follows the finger; a key, click or screen reader step slides it.
        let transition = (!held).then_some(transition);
        let (focus, at) = view.update(cx, |view, cx| {
            let [start, end] = &mut view.thumbs;
            let at = [
                start.sample(fractions.start, transition.clone(), window, cx),
                end.sample(fractions.end, transition, window, cx),
            ];
            (view.focus.clone(), at)
        });
        let focus_of = |thumb: Thumb| match thumb {
            Thumb::Start => &focus[0],
            Thumb::End => &focus[1],
        };
        let node = |thumb: Thumb| ThumbNode {
            thumb,
            state: &self.state,
            focus: focus_of(thumb),
            label: self.accessibility_label.clone(),
            axis,
            disabled,
            tab_index: self.tab_index,
        };

        let ink = ink(disabled, &colors);
        let track_color = if disabled { colors.muted } else { colors.input };
        // Along the track from the minimum end: which edge that is, per axis and direction.
        let place = move |el: Div, from: f32, length: Option<f32>| -> Div {
            let el = match (axis, rtl) {
                (Axis::Vertical, _) => el.bottom(relative(from)),
                (Axis::Horizontal, true) => el.right(relative(from)),
                (Axis::Horizontal, false) => el.left(relative(from)),
            };
            match (length, axis, rtl) {
                (None, _, _) => el,
                (Some(to), Axis::Vertical, _) => el.top(relative(1. - to)),
                (Some(to), Axis::Horizontal, true) => el.left(relative(1. - to)),
                (Some(to), Axis::Horizontal, false) => el.right(relative(1. - to)),
            }
        };
        let fill = place(
            div().absolute(),
            at[0] * f32::from(value.is_range()),
            Some(at[1]),
        )
        .when(axis == Axis::Horizontal, |this| this.top_0().h_full())
        .when(axis == Axis::Vertical, |this| this.left_0().w_full())
        .rounded(radius)
        .bg(ink);
        let cross = (t.slider_track - t.slider_thumb) / 2.;
        let half = -(t.slider_thumb / 2.);
        let ring = size.focus_ring_width;
        let thumbs = Thumb::of(value).iter().map(|&thumb| {
            let at = match thumb {
                Thumb::Start => at[0],
                Thumb::End => at[1],
            };
            let focused = focus_of(thumb).is_focused(window);
            let positioned = place(div(), at, None)
                .absolute()
                .size(t.slider_thumb)
                .rounded(radius)
                .border(size.border_width * 2.)
                .border_color(ink)
                .bg(colors.background)
                .when(focused, |this| {
                    this.child(
                        div()
                            .absolute()
                            .top(-ring * 2.)
                            .left(-ring * 2.)
                            .right(-ring * 2.)
                            .bottom(-ring * 2.)
                            .rounded(radius)
                            .border(ring)
                            .border_color(colors.ring),
                    )
                });
            let positioned = match (axis, rtl) {
                (Axis::Vertical, _) => positioned.left(cross).mb(half),
                (Axis::Horizontal, true) => positioned.top(cross).mr(half),
                (Axis::Horizontal, false) => positioned.top(cross).ml(half),
            };
            let element = positioned.id(match thumb {
                Thumb::Start => "slider-thumb-start",
                Thumb::End => "slider-thumb-end",
            });
            // A range's thumbs are each a slider node; a single value's node is the whole slider.
            match value.is_range() {
                true => node(thumb)
                    .apply(element, window, cx)
                    .a11y_disabled(disabled)
                    .into_any_element(),
                false => element.into_any_element(),
            }
        });
        let thumbs: Vec<_> = thumbs.collect();

        let bounds_state = self.state.clone();
        let track = div()
            .relative()
            .flex_none()
            .rounded(radius)
            .bg(track_color)
            .when(axis == Axis::Horizontal, |this| {
                this.w_full().h(t.slider_track)
            })
            .when(axis == Axis::Vertical, |this| {
                this.h_full().w(t.slider_track)
            })
            // Records the track's bounds, which pointer positions map through.
            .child(
                canvas(
                    move |bounds, _, cx| {
                        if bounds_state.read(cx).bounds != bounds {
                            bounds_state.update(cx, |state, _| state.bounds = bounds);
                        }
                    },
                    |_, _, _, _| {},
                )
                .absolute()
                .size_full(),
            )
            .child(fill)
            .children(thumbs);

        // Touch: GPUI offers a finger drag as a `TouchDragEvent`; `on_drag` below is mouse-only.
        let touch_layer = (!disabled).then(|| {
            let state = self.state.clone();
            canvas(
                |bounds, window, _| window.insert_hitbox(bounds, HitboxBehavior::Normal),
                move |_, hitbox, window, _| {
                    let state = state.clone();
                    window.on_mouse_event(move |event: &TouchDragEvent, phase, window, cx| {
                        if !phase.bubble() {
                            return;
                        }
                        let rtl = LayoutDirection::global(cx).is_rtl();
                        let hit = hitbox.is_hovered(window);
                        state.update(cx, |state, cx| {
                            state.touch_drag(event, axis, hit, rtl, window, cx)
                        });
                    });
                },
            )
            .absolute()
            .size_full()
        });

        let root = self
            .base
            .relative()
            .flex()
            .items_center()
            .justify_center()
            .when(axis == Axis::Horizontal, |this| {
                this.w_full().min_h(size.min_touch_target)
            })
            .when(axis == Axis::Vertical, |this| {
                this.h_full().min_w(size.min_touch_target)
            });
        let root = match value.is_range() {
            // A range is a group of two slider nodes.
            true => root
                .role(Role::Group)
                .when_some(self.accessibility_label.clone(), |this, label| {
                    this.aria_label(label)
                }),
            false => node(Thumb::End).apply(root, window, cx),
        };
        let state = self.state.clone();
        root.when(!disabled, |this| {
            this.on_mouse_down(MouseButton::Left, {
                let state = state.clone();
                let focus = focus.clone();
                move |event, window, cx| {
                    let rtl = LayoutDirection::global(cx).is_rtl();
                    let thumb = state.read(cx).nearer_thumb(axis, event.position, rtl);
                    let handle = match thumb {
                        Thumb::Start => &focus[0],
                        Thumb::End => &focus[1],
                    };
                    window.focus(handle, cx);
                    state.update(cx, |state, cx| {
                        state.drag = Drag::Pointer(thumb);
                        state.move_thumb_to(axis, event.position, thumb, rtl, cx);
                    });
                }
            })
            .on_drag(SliderDrag(entity_id), |drag, _, _, cx| {
                cx.stop_propagation();
                cx.new(|_| drag.clone())
            })
            .on_drag_move({
                let state = state.clone();
                move |event: &gpui::DragMoveEvent<SliderDrag>, _, cx| {
                    if event.drag(cx).0 != entity_id {
                        return;
                    }
                    let rtl = LayoutDirection::global(cx).is_rtl();
                    let position = event.event.position;
                    state.update(cx, |state, cx| {
                        if let Drag::Pointer(thumb) = state.drag {
                            state.move_thumb_to(axis, position, thumb, rtl, cx);
                        }
                    });
                }
            })
            .on_mouse_up(MouseButton::Left, {
                let state = state.clone();
                move |_, _, cx| state.update(cx, |state, cx| state.release(cx))
            })
            .on_mouse_up_out(MouseButton::Left, move |_, _, cx| {
                state.update(cx, |state, cx| state.release(cx))
            })
        })
        .child(track)
        .children(touch_layer)
        .a11y_disabled(disabled)
    }
}

#[cfg(test)]
mod tests;
