// Ported from longbridge/gpui-kit crates/base/src/date_picker.rs @ 57db94a. Copyright 2024 - 2026 Longbridge.
// Apache-2.0, see third_party/gpui-kit/LICENSE.
//
// Dropped: the app-owned children, style and test-support observation of the unstyled root, and its own Enter/Escape
// handlers (the foundation's `Popover` owns opening, Escape and focus return). Added: `DatePickerState` (after
// gpui-kit's styled `crates/component/src/time/date_picker.rs`, without its time of day): the committed value apart
// from the calendar's draft (pushed to the calendar on open and restored on close, so an unfinished range or Escape
// changes nothing), `cleanable` / `clean` and the Delete/Backspace keys, `DateRangePreset` (single and range; its
// `DateTime` variant waits for a time-of-day value), `set_year_range`; the trigger as a themed `Button` with
// gpui-base's combo box role, the calendar in a `Popover` that closes on a complete pick. Also added: calendar bounds,
// the calendar's labels and day names passed through, and typed entry (`DateEntry::Field`: a `DateField` per end
// beside a calendar button, as the APG date picker dialog's text input + button and React Aria's `DatePicker`).

//! A date picker: a trigger showing the value (or typed date segments) and a popover holding a [`Calendar`]. See
//! docs/widgets-date-picker.md.

use std::rc::Rc;

use gpui::{AnyElement, Refineable as _};
use gpui::{
    App, AppContext as _, Context, ElementId, Entity, EventEmitter, FocusHandle, Focusable,
    InteractiveElement as _, IntoElement, KeyBinding, ParentElement as _, Render, RenderOnce, Role,
    SharedString, StatefulInteractiveElement as _, StyleRefinement, Styled, Subscription, Window,
    accesskit::HasPopup, actions, div, prelude::FluentBuilder as _,
};
use jiff::civil::{self, Weekday};
use parallax_motion::Transition;

use crate::calendar::styled_button;
use crate::{
    ActiveTheme as _, Button, ButtonVariant, Calendar, CalendarEvent, CalendarItemKind,
    CalendarState, ControlSize, Date, DateBounds, DateField, DateFieldEvent, DateFieldState,
    DateOrder, Matcher, Popover, SegmentLabel, StyledExt as _,
};
use crate::{Customize, MotionTokens, PartStyles, PopoverPart, State, StateStyle};

actions!(date_picker, [Clear]);

const CONTEXT: &str = "DatePickerTrigger";

/// The trigger's keys (gpui-kit's `Delete` rows); they clear only a [`DatePicker::cleanable`] picker.
pub(crate) fn init(cx: &mut App) {
    cx.bind_keys([
        KeyBinding::new("delete", Clear, Some(CONTEXT)),
        KeyBinding::new("backspace", Clear, Some(CONTEXT)),
    ]);
}

/// Events emitted by [`DatePickerState`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DatePickerEvent {
    /// The user committed a value: a picked day, a range's second end, a preset, a typed date, or a clear.
    Change(Date),
}

/// What a preset commits.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DatePresetValue {
    Single(civil::Date),
    Range(civil::Date, civil::Date),
}

/// A preset shown beside the calendar ("Today", "Last 7 days"): one press commits its value and closes.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DateRangePreset {
    label: SharedString,
    value: DatePresetValue,
}

impl DateRangePreset {
    /// A preset of one date.
    pub fn single(label: impl Into<SharedString>, date: civil::Date) -> Self {
        Self {
            label: label.into(),
            value: DatePresetValue::Single(date),
        }
    }
    /// A preset of a range of dates.
    pub fn range(label: impl Into<SharedString>, start: civil::Date, end: civil::Date) -> Self {
        Self {
            label: label.into(),
            value: DatePresetValue::Range(start, end),
        }
    }
}

/// How the user enters the date (two rows of Flutter's `DatePickerEntryMode`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum DateEntry {
    /// A button showing the value opens the calendar.
    #[default]
    Button,
    /// Typed segments (a [`DateField`] per end) beside a button that opens the calendar.
    Field,
}

/// A date picker's committed value, open state, the calendar it shows and the fields it types into.
pub struct DatePickerState {
    /// What the app sees; the calendar holds a draft until a pick completes.
    date: Date,
    calendar: Entity<CalendarState>,
    /// Typed entry: the single date (or a range's start), then a range's end.
    fields: [Entity<DateFieldState>; 2],
    open: bool,
    date_format: SharedString,
    /// The trigger's focus unless the app passes its own ([`DatePicker::track_focus`]): where a clear returns focus.
    trigger_focus: FocusHandle,
    _subscriptions: Vec<Subscription>,
}

impl DatePickerState {
    /// A picker for one date.
    pub fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        Self::with_value(Date::Single(None), window, cx)
    }

    /// A picker for a range: it stays open until both ends are picked.
    pub fn range(window: &mut Window, cx: &mut Context<Self>) -> Self {
        Self::with_value(Date::Range(None, None), window, cx)
    }

    fn with_value(value: Date, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let calendar = cx.new(|cx| {
            let mut calendar = CalendarState::new(window, cx);
            calendar.apply_date(value);
            calendar
        });
        let fields = [(); 2].map(|_| cx.new(|cx| DateFieldState::new(window, cx)));
        let mut subscriptions =
            vec![
                cx.subscribe(&calendar, |this, _, event: &CalendarEvent, cx| {
                    let CalendarEvent::Selected(date) = event;
                    this.open = false;
                    this.commit(*date, cx);
                }),
            ];
        for (end, field) in fields.iter().enumerate() {
            subscriptions.push(
                cx.subscribe(field, move |this, _, event: &DateFieldEvent, cx| {
                    let DateFieldEvent::Change(typed) = event;
                    this.typed(end, *typed, cx);
                }),
            );
        }
        Self {
            date: value,
            calendar,
            fields,
            open: false,
            date_format: "%Y-%m-%d".into(),
            trigger_focus: cx.focus_handle().tab_stop(true),
            _subscriptions: subscriptions,
        }
    }

    /// How the trigger shows the value: a jiff `strftime` format, `%Y-%m-%d` until set.
    pub fn date_format(mut self, format: impl Into<SharedString>) -> Self {
        self.date_format = format.into();
        self
    }

    /// The typed fields' segment order ([`DateEntry::Field`]), year-month-day until set: the locale's.
    pub fn date_order(self, order: DateOrder, cx: &mut App) -> Self {
        for field in &self.fields {
            field.update(cx, |field, cx| field.set_order(order, cx));
        }
        self
    }

    /// Disables dates; [`DatePickerState::bounds`] limits navigation to a minimum and a maximum as well.
    pub fn disabled_matcher(self, matcher: impl Into<Matcher>, cx: &mut App) -> Self {
        let matcher = Rc::new(matcher.into());
        self.calendar.update(cx, |calendar, _| {
            calendar.set_disabled_matcher_shared(Some(matcher))
        });
        self
    }

    /// The first and last selectable day: the calendar stops paging at them and typed dates outside are refused.
    pub fn bounds(self, bounds: DateBounds, cx: &mut App) -> Self {
        self.calendar
            .update(cx, |calendar, cx| calendar.set_bounds(bounds, cx));
        self
    }

    pub fn set_bounds(&mut self, bounds: DateBounds, cx: &mut Context<Self>) {
        self.calendar
            .update(cx, |calendar, cx| calendar.set_bounds(bounds, cx));
        cx.notify();
    }

    /// The years the calendar's year view offers, end exclusive; 50 years either side of today until set.
    pub fn set_year_range(&mut self, range: (i32, i32), cx: &mut Context<Self>) {
        self.calendar
            .update(cx, |calendar, cx| calendar.set_year_range(range, cx));
    }

    pub fn date(&self) -> Date {
        self.date
    }

    /// Sets the value without emitting [`DatePickerEvent::Change`] (unless the bounds or the matcher refuse it).
    pub fn set_date(&mut self, date: impl Into<Date>, _: &mut Window, cx: &mut Context<Self>) {
        let date = date.into();
        if self
            .calendar
            .update(cx, |calendar, _| calendar.apply_date(date))
        {
            self.date = date;
            self.push_fields(cx);
            cx.notify();
        }
    }

    /// The calendar the popover shows.
    pub fn calendar(&self) -> &Entity<CalendarState> {
        &self.calendar
    }

    /// The typed fields: the single date (or a range's start), then a range's end.
    pub fn fields(&self) -> &[Entity<DateFieldState>; 2] {
        &self.fields
    }

    pub fn is_open(&self) -> bool {
        self.open
    }

    /// Opens or closes the popover. Opening shows the committed value's month with the keyboard day on it; closing
    /// without a complete pick (Escape, a press outside) puts the committed value back into the calendar.
    pub fn set_open(&mut self, open: bool, cx: &mut Context<Self>) {
        let date = self.date;
        self.calendar.update(cx, |calendar, _| {
            calendar.set_draft(date);
            if open {
                calendar.reset_cursor();
            }
        });
        self.open = open;
        cx.notify();
    }

    /// Empties the value and emits [`DatePickerEvent::Change`] (gpui-kit's `clean`); nothing when already empty.
    pub fn clear(&mut self, cx: &mut Context<Self>) {
        if self.date.is_some() || self.fields.iter().any(|f| !f.read(cx).is_empty(cx)) {
            let empty = match self.date {
                Date::Single(_) => Date::Single(None),
                Date::Range(..) => Date::Range(None, None),
            };
            self.open = false;
            self.commit(empty, cx);
        }
    }

    fn select_preset(&mut self, value: DatePresetValue, cx: &mut Context<Self>) {
        let date = match value {
            DatePresetValue::Single(day) => Date::Single(Some(day)),
            DatePresetValue::Range(start, end) => Date::Range(Some(start), Some(end)),
        };
        if self.allows(date, cx) {
            self.open = false;
            self.commit(date, cx);
        }
    }

    /// Whether `date` may be committed: complete (or empty), each end selectable, a range in order.
    fn allows(&self, date: Date, cx: &App) -> bool {
        let calendar = self.calendar.read(cx);
        let ends = [date.start(), date.end()];
        let ordered = !matches!(date, Date::Range(Some(a), Some(b)) if a > b);
        ordered && ends.iter().flatten().all(|d| calendar.is_selectable(d))
    }

    /// A typed field changed: commits the date it completes, if allowed; empties the value once its fields are empty.
    fn typed(&mut self, end: usize, typed: Option<civil::Date>, cx: &mut Context<Self>) {
        let other = self.fields[1 - end].read(cx).date(cx);
        let next = match (self.date, end, typed) {
            (Date::Single(_), _, typed) => Date::Single(typed),
            (Date::Range(..), 0, typed) => Date::Range(typed, other),
            (Date::Range(..), _, typed) => Date::Range(other, typed),
        };
        let empty = self.fields.iter().all(|f| f.read(cx).is_empty(cx));
        if next.is_complete() && next != self.date && self.allows(next, cx) {
            self.commit_typed(next, cx);
        } else if empty && self.date.is_some() {
            let cleared = match self.date {
                Date::Single(_) => Date::Single(None),
                Date::Range(..) => Date::Range(None, None),
            };
            self.commit_typed(cleared, cx);
        }
        cx.notify();
    }

    /// Commits a typed value without pushing it back into the fields (that would drop a half-typed segment).
    fn commit_typed(&mut self, date: Date, cx: &mut Context<Self>) {
        self.date = date;
        self.calendar
            .update(cx, |calendar, _| calendar.set_draft(date));
        cx.emit(DatePickerEvent::Change(date));
    }

    fn commit(&mut self, date: Date, cx: &mut Context<Self>) {
        self.date = date;
        self.calendar
            .update(cx, |calendar, _| calendar.set_draft(date));
        self.push_fields(cx);
        cx.emit(DatePickerEvent::Change(date));
        cx.notify();
    }

    fn push_fields(&mut self, cx: &mut Context<Self>) {
        let (start, end) = (self.date.start(), self.date.end());
        let [first, second] = self.fields.clone();
        first.update(cx, |f, cx| f.set_date(start, cx));
        second.update(cx, |f, cx| f.set_date(end, cx));
    }

    /// Whether field `end` holds a complete date the picker refuses (outside the bounds, disabled, out of order).
    fn typed_invalid(&self, end: usize, cx: &App) -> bool {
        let Some(typed) = self.fields[end].read(cx).date(cx) else {
            return false;
        };
        let candidate = match (self.date, end) {
            (Date::Single(_), _) => Date::Single(Some(typed)),
            (Date::Range(..), 0) => Date::Range(Some(typed), self.fields[1].read(cx).date(cx)),
            (Date::Range(..), _) => Date::Range(self.fields[0].read(cx).date(cx), Some(typed)),
        };
        !self.allows(candidate, cx)
    }
}

impl Focusable for DatePickerState {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.trigger_focus.clone()
    }
}

impl EventEmitter<DatePickerEvent> for DatePickerState {}

impl Render for DatePickerState {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        gpui::Empty
    }
}

type Labeler = Rc<dyn Fn(CalendarItemKind, i32) -> SharedString>;
type DayNamer = Rc<dyn Fn(civil::Date) -> SharedString>;
type SegmentLabeler = Rc<dyn Fn(SegmentLabel) -> SharedString>;
type ValueSlot = Rc<dyn Fn(Date, &mut Window, &mut App) -> AnyElement>;
type FieldCustomizer = Rc<dyn Fn(DateField) -> DateField>;

/// The pieces a date picker draws itself, for [`DatePicker::part`] and [`DatePicker::part_state`]
/// (docs/widgets-styling.md). The calendar and the typed fields take their own parts through
/// [`DatePicker::calendar`] and [`DatePicker::field`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DatePickerPart {
    /// The trigger button's visible box ([`DateEntry::Button`]); `Selected` while the calendar shows, `Disabled`.
    Trigger,
    /// The calendar button beside typed fields ([`DateEntry::Field`]).
    CalendarButton,
    /// The clear button.
    ClearButton,
    /// A preset button.
    Preset,
    /// The popover's panel around the calendar and presets.
    Surface,
}

/// The transitions a date picker runs; defaults from `theme.motion`. Change them with [`DatePicker::motion`]; the
/// calendar's month change is [`CalendarMotion::page`](crate::CalendarMotion), through [`DatePicker::calendar`].
#[derive(Clone)]
pub struct DatePickerMotion {
    /// The popover fading in (`theme.motion.open`).
    pub open: Transition,
    /// The popover fading out (`theme.motion.close`).
    pub close: Transition,
}

impl DatePickerMotion {
    /// The theme's transitions.
    pub fn from_theme(motion: &MotionTokens) -> Self {
        Self {
            open: motion.open.clone(),
            close: motion.close.clone(),
        }
    }

    pub fn open(mut self, transition: impl Into<Transition>) -> Self {
        self.open = transition.into();
        self
    }

    pub fn close(mut self, transition: impl Into<Transition>) -> Self {
        self.close = transition.into();
        self
    }
}

/// A date picker: a combo box trigger showing the value (or the placeholder) and, while open, a popover dialog with
/// the calendar. Click, tap, Enter or Space on the trigger opens it and focuses the calendar's keyboard day; a
/// complete pick or a preset commits and closes it, Escape closes it unchanged; both give focus back to the trigger.
/// With [`DateEntry::Field`] the date is also typed into segments beside a calendar button.
#[derive(IntoElement)]
pub struct DatePicker {
    id: ElementId,
    state: Entity<DatePickerState>,
    placeholder: SharedString,
    label: SharedString,
    clear_label: SharedString,
    disabled: bool,
    cleanable: bool,
    entry: DateEntry,
    presets: Vec<DateRangePreset>,
    number_of_months: usize,
    first_day_of_week: Weekday,
    calendar_label: Option<Labeler>,
    day_name: Option<DayNamer>,
    segment_label: Option<SegmentLabeler>,
    accessibility_id: Option<SharedString>,
    focus_handle: Option<FocusHandle>,
    style: StyleRefinement,
    parts: PartStyles<DatePickerPart>,
    motion: Option<Customize<DatePickerMotion>>,
    value: Option<ValueSlot>,
    calendar: Option<Customize<Calendar>>,
    field: Option<FieldCustomizer>,
}

impl DatePicker {
    pub fn new(id: impl Into<ElementId>, state: &Entity<DatePickerState>) -> Self {
        Self {
            id: id.into(),
            state: state.clone(),
            placeholder: "Select a date".into(),
            label: "Choose date".into(),
            clear_label: "Clear".into(),
            disabled: false,
            cleanable: false,
            entry: DateEntry::Button,
            presets: Vec::new(),
            number_of_months: 1,
            first_day_of_week: Weekday::Sunday,
            calendar_label: None,
            day_name: None,
            segment_label: None,
            accessibility_id: None,
            focus_handle: None,
            style: StyleRefinement::default(),
            parts: PartStyles::default(),
            motion: None,
            value: None,
            calendar: None,
            field: None,
        }
    }

    /// Styles a part in every state (docs/widgets-styling.md).
    pub fn part(
        mut self,
        part: DatePickerPart,
        build: impl FnOnce(StateStyle) -> StateStyle,
    ) -> Self {
        self.parts = self.parts.part(part, build);
        self
    }

    /// Styles a part while it is in `state`.
    pub fn part_state(
        mut self,
        part: DatePickerPart,
        state: State,
        build: impl FnOnce(StateStyle) -> StateStyle,
    ) -> Self {
        self.parts = self.parts.part_state(part, state, build);
        self
    }

    /// Changes the popover's transitions.
    pub fn motion(
        mut self,
        build: impl FnOnce(DatePickerMotion) -> DatePickerMotion + 'static,
    ) -> Self {
        self.motion = Some(Box::new(build));
        self
    }

    /// Draws the trigger's content from the committed value (the formatted value or the placeholder until set).
    pub fn value(
        mut self,
        render: impl Fn(Date, &mut Window, &mut App) -> AnyElement + 'static,
    ) -> Self {
        self.value = Some(Rc::new(render));
        self
    }

    /// Customises the popover's calendar: its parts, motion, day slot (see [`Calendar`]).
    pub fn calendar(mut self, build: impl FnOnce(Calendar) -> Calendar + 'static) -> Self {
        self.calendar = Some(Box::new(build));
        self
    }

    /// Customises the typed fields ([`DateEntry::Field`]): their parts and segment slot (see [`DateField`]).
    pub fn field(mut self, build: impl Fn(DateField) -> DateField + 'static) -> Self {
        self.field = Some(Rc::new(build));
        self
    }

    /// What the trigger shows while there is no complete value.
    pub fn placeholder(mut self, placeholder: impl Into<SharedString>) -> Self {
        self.placeholder = placeholder.into();
        self
    }

    /// The accessible name of the trigger (followed by its value) and of the popover's dialog.
    pub fn label(mut self, label: impl Into<SharedString>) -> Self {
        self.label = label.into();
        self
    }

    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    /// Shows a clear button while there is a value, and lets Delete or Backspace on the trigger clear it
    /// (gpui-kit's `cleanable`). Off until set: a required date has no way to empty it.
    pub fn cleanable(mut self, cleanable: bool) -> Self {
        self.cleanable = cleanable;
        self
    }

    /// The clear button's accessible name, "Clear" until set: the picker's locale.
    pub fn clear_label(mut self, label: impl Into<SharedString>) -> Self {
        self.clear_label = label.into();
        self
    }

    /// Presets shown beside the calendar ("Today", "Last 7 days"); one press commits and closes.
    pub fn presets(mut self, presets: impl IntoIterator<Item = DateRangePreset>) -> Self {
        self.presets = presets.into_iter().collect();
        self
    }

    /// How the date is entered: a button (until set) or typed segments with a calendar button.
    pub fn entry(mut self, entry: DateEntry) -> Self {
        self.entry = entry;
        self
    }

    pub fn number_of_months(mut self, count: usize) -> Self {
        self.number_of_months = count.max(1);
        self
    }

    /// The trigger's focus handle, owned by the app (gpui-base's `DatePicker::new` takes one), so it can focus the
    /// trigger itself.
    pub fn track_focus(mut self, focus_handle: &FocusHandle) -> Self {
        self.focus_handle = Some(focus_handle.clone());
        self
    }

    pub fn first_day_of_week(mut self, day: Weekday) -> Self {
        self.first_day_of_week = day;
        self
    }

    /// Names the calendar's items (see [`Calendar::label`]): the picker's locale.
    pub fn calendar_label(
        mut self,
        label: impl Fn(CalendarItemKind, i32) -> SharedString + 'static,
    ) -> Self {
        self.calendar_label = Some(Rc::new(label));
        self
    }

    /// Names the calendar's day cells (see [`Calendar::day_name`]).
    pub fn day_name(mut self, name: impl Fn(civil::Date) -> SharedString + 'static) -> Self {
        self.day_name = Some(Rc::new(name));
        self
    }

    /// Names the typed fields' segments (see [`DateField::segment_label`]).
    pub fn segment_label(mut self, label: impl Fn(SegmentLabel) -> SharedString + 'static) -> Self {
        self.segment_label = Some(Rc::new(label));
        self
    }

    /// Names the trigger's accessibility node `id`, the calendar's `id-calendar` (see
    /// [`Calendar::accessibility_id`]), the clear button `id-clear`, presets `id-preset-<n>`, and with typed entry
    /// the fields `id-field` / `id-field-end` (see [`DateField::accessibility_id`]), for tests and automation.
    pub fn accessibility_id(mut self, id: impl Into<SharedString>) -> Self {
        self.accessibility_id = Some(id.into());
        self
    }
}

impl Styled for DatePicker {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}

impl RenderOnce for DatePicker {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let gap = cx.theme().size.control(ControlSize::Medium).gap;
        let motion = DatePickerMotion::from_theme(&cx.theme().motion);
        let motion = match self.motion {
            Some(build) => build(motion),
            None => motion,
        };
        let trigger_content = match &self.value {
            Some(slot) => slot(self.state.read(cx).date, window, cx),
            None => {
                let picker = self.state.read(cx);
                picker
                    .date
                    .format(&picker.date_format)
                    .unwrap_or(self.placeholder.clone())
                    .into_any_element()
            }
        };
        let picker = self.state.read(cx);
        let calendar = picker.calendar.clone();
        let open = picker.open && !self.disabled;
        let value = picker.date;
        let shown = value
            .format(&picker.date_format)
            .unwrap_or(self.placeholder.clone());
        let trigger_focus = self
            .focus_handle
            .clone()
            .unwrap_or_else(|| picker.trigger_focus.clone());
        let invalid = [0, 1].map(|end| picker.typed_invalid(end, cx));
        let fields = picker.fields.clone();
        let focus = calendar.read(cx).focus_handle.clone();
        let sub_id = |suffix: &str| -> Option<SharedString> {
            self.accessibility_id
                .as_ref()
                .map(|id| format!("{id}-{suffix}").into())
        };
        let calendar_id = sub_id("calendar");
        let (months, first_day) = (self.number_of_months, self.first_day_of_week);
        let (calendar_label, day_name) = (self.calendar_label.clone(), self.day_name.clone());
        let preset_ids: Vec<Option<SharedString>> = (0..self.presets.len())
            .map(|n| sub_id(&format!("preset-{n}")))
            .collect();
        let state = self.state.clone();
        let clear_state = self.state.clone();
        let clear_focus = trigger_focus.clone();
        let cleanable = self.cleanable && !self.disabled;
        let clear = move |window: &mut Window, cx: &mut App| {
            clear_state.update(cx, |state, cx| state.clear(cx));
            clear_focus.focus(window, cx);
        };
        let clear = Rc::new(clear);

        let parts = &self.parts;
        let trigger = match self.entry {
            DateEntry::Button => {
                styled_button(Button::new("trigger"), parts, DatePickerPart::Trigger)
                    .debug_selector(|| "date-picker-trigger".into())
                    .when_some(self.accessibility_id.clone(), |this, id| {
                        this.accessibility_id(id)
                    })
                    .role(Role::ComboBox)
                    .accessibility_label(format!("{}, {shown}", self.label))
                    .child(trigger_content)
            }
            // The calendar button; the fields sit beside it.
            DateEntry::Field => styled_button(
                Button::new("trigger"),
                parts,
                DatePickerPart::CalendarButton,
            )
            .debug_selector(|| "date-picker-trigger".into())
            .when_some(sub_id("button"), |this, id| this.accessibility_id(id))
            .variant(ButtonVariant::Ghost)
            .accessibility_label(self.label.clone())
            .child("▾"),
        }
        .track_focus(&trigger_focus)
        // Says the trigger opens a dialog (APG date picker dialog; patch 0108).
        .aria_has_popup(HasPopup::Dialog)
        .disabled(self.disabled)
        .when(cleanable, |this| {
            let clear = clear.clone();
            this.key_context(CONTEXT)
                .on_action(move |_: &Clear, window, cx| clear(window, cx))
        })
        // The popover opens on the press (mouse, a tap through touch to mouse, a screen reader's click, which GPUI
        // sends as a press and release) and on Enter or Space; this handler only gives the trigger its Click action
        // in the accessibility tree.
        .on_click(|_, _, _| {});

        let surface = parts.resolve(DatePickerPart::Surface, &[]);
        let calendar_customizer = self.calendar;
        // Built here, where the picker's parts are: the content closure runs once and takes them whole.
        let mut preset_buttons = Vec::new();
        for (n, (preset, id)) in self.presets.iter().zip(preset_ids).enumerate() {
            let picker = self.state.clone();
            let value = preset.value;
            preset_buttons.push(
                styled_button(Button::new(("preset", n)), parts, DatePickerPart::Preset)
                    .debug_selector(move || format!("date-picker-preset-{n}"))
                    .when_some(id, |this, id| this.accessibility_id(id))
                    .variant(ButtonVariant::Ghost)
                    .size(ControlSize::Small)
                    .accessibility_label(preset.label.clone())
                    .child(preset.label.clone())
                    .on_click(move |_, _, cx| {
                        picker.update(cx, |p, cx| p.select_preset(value, cx));
                    }),
            );
        }
        let popover = Popover::new(self.id.clone())
            .label(self.label.clone())
            .part(PopoverPart::Surface, move |mut s| {
                s.style().refine(&surface);
                s
            })
            .motion(move |m| m.open(motion.open).close(motion.close))
            .open(open)
            .on_open_change(move |open, _, cx| {
                state.update(cx, |state, cx| state.set_open(*open, cx));
            })
            .track_focus(&focus)
            .trigger(trigger)
            .content(move |_, _, cx| {
                let calendar = Calendar::new("calendar", &calendar)
                    .number_of_months(months)
                    .first_day_of_week(first_day)
                    .when_some(calendar_id, |this, id| this.accessibility_id(id))
                    .when_some(calendar_label, |this, label| {
                        this.label(move |kind, value| label(kind, value))
                    })
                    .when_some(day_name, |this, name| this.day_name(move |date| name(date)));
                let calendar = match calendar_customizer {
                    Some(build) => build(calendar),
                    None => calendar,
                };
                let gap = cx.theme().size.overlay_padding;
                let column = div()
                    .flex()
                    .flex_col()
                    .gap(gap / 2.)
                    .children(preset_buttons);
                div().flex().gap(gap).child(column).child(calendar)
            });

        let clear_button = (cleanable && value.is_some()).then(|| {
            styled_button(Button::new("clear"), parts, DatePickerPart::ClearButton)
                .debug_selector(|| "date-picker-clear".into())
                .when_some(sub_id("clear"), |this, id| this.accessibility_id(id))
                .variant(ButtonVariant::Ghost)
                .size(ControlSize::Small)
                .accessibility_label(self.clear_label.clone())
                .child("×")
                .on_click(move |_, window, cx| clear(window, cx))
        });

        let field = |end: usize, id: Option<SharedString>| {
            let field = DateField::new(("field", end), &fields[end])
                .label(self.label.clone())
                .disabled(self.disabled)
                .invalid(invalid[end])
                .when_some(id, |this, id| this.accessibility_id(id))
                .when_some(self.segment_label.clone(), |this, label| {
                    this.segment_label(move |text| label(text))
                });
            match &self.field {
                Some(build) => build(field),
                None => field,
            }
        };
        let typed = (self.entry == DateEntry::Field).then(|| {
            div()
                .flex()
                .items_center()
                .gap(gap)
                .child(field(0, sub_id("field")))
                .when(!value.is_single(), |this| {
                    this.child("–").child(field(1, sub_id("field-end")))
                })
        });

        div()
            .id(self.id)
            .debug_selector(|| "date-picker".into())
            .when(self.entry == DateEntry::Field, |this| {
                this.role(Role::Group)
                    .aria_label(self.label.clone())
                    .when_some(self.accessibility_id.clone(), |this, id| {
                        this.accessibility_id(id)
                    })
            })
            .flex()
            .items_center()
            .gap(gap)
            .children(typed)
            .child(popover)
            .children(clear_button)
            .refine_style(&self.style)
    }
}

#[cfg(test)]
mod tests;
