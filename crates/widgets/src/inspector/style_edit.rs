//! The inspector's live style editor (docs/inspector.md, "Edit styles"): the pinned element's `StyleRefinement` as
//! fields that edit it in place, a reset per field and for all, and "Copy as code" for the edits as builder calls.
//!
//! It writes through GPUI's own hook, the one Zed's div inspector uses: while an element is the inspector's active
//! element, `Div::request_layout` takes its base style from the `DivInspectorState` GPUI keeps for it, so a style
//! written there with `Window::with_inspector_state` is laid out and painted on the next frame, with no rebuild.
//! The element's style is the truth: the controls follow it on every render.

use std::rc::Rc;

use gpui::{
    AbsoluteLength, AlignItems, AnyElement, AnyWindowHandle, App, AppContext as _, BoxShadow,
    ClipboardItem, DefiniteLength, Display, DivInspectorState, Entity, FlexDirection, FlexWrap,
    GridTemplate, GridTemplateMinSize, Hsla, InspectorElementId, InteractiveElement as _,
    IntoElement as _, JustifyContent, KeyBinding, Length, ParentElement as _, Pixels, Size,
    StatefulInteractiveElement as _, StyleRefinement, Styled as _, Subscription, Window, WindowId,
    div, hsla, point, px,
};

use super::{InspectorMode, InspectorTokens, inspection};
use crate::actions::{SelectPageDown, SelectPageUp};
use crate::blueprint::RulerInk;
use crate::color_picker::to_rgba8;
use crate::slider::snap_value_to_step;
use crate::{
    Button, ColorPicker, ColorPickerEvent, ColorPickerState, ControlSize, SpinButton,
    SpinButtonEvent, SpinButtonState, Theme,
};

/// The key context around the editor's fields: Shift+arrows nudge by 10 there.
pub(super) const CONTEXT: &str = "InspectorStyle";

/// DevTools' nudges: arrows step 1 (the spin button's own keys), Shift+arrows 10 (its page, bound here).
pub(super) fn bind_keys(cx: &mut App) {
    for context in [
        "InspectorStyle > SpinButton",
        "InspectorStyle > SpinButton > TextField",
    ] {
        cx.bind_keys([
            KeyBinding::new("shift-up", SelectPageUp, Some(context)),
            KeyBinding::new("shift-down", SelectPageDown, Some(context)),
        ]);
    }
}

/// What relative lengths of the picked element resolve against, and what an unset size or font shows.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Resolve {
    pub(super) size: Size<Pixels>,
    pub(super) rem: Pixels,
    pub(super) font: Pixels,
}

/// How a number is spelled in code.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Unit {
    /// `px(16.)`.
    Px,
    /// `0.5`.
    Plain,
    /// `3`.
    Count,
}

/// A number field's limits and steps (the spin button's).
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Steps {
    pub(super) min: f64,
    pub(super) max: f64,
    pub(super) step: f64,
    pub(super) page: f64,
    pub(super) digits: usize,
}

pub(super) const LENGTH: Steps = Steps {
    min: 0.,
    max: 10_000.,
    step: 1.,
    page: 10.,
    digits: 0,
};
const SIGNED: Steps = Steps {
    min: -10_000.,
    ..LENGTH
};
const RATIO: Steps = Steps {
    min: 0.,
    max: 1.,
    step: 0.01,
    page: 0.1,
    digits: 2,
};
pub(super) const FACTOR: Steps = Steps {
    max: 100.,
    ..LENGTH
};
const TRACKS: Steps = Steps {
    min: 1.,
    max: 64.,
    ..LENGTH
};

/// The builder call a value goes into.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Call {
    /// `.{name}(value)`.
    Method(&'static str),
    /// The whole `.shadow(vec![…])`: a shadow field edits the first shadow.
    Shadow,
}

/// One field's editor and how it reads and writes the style.
enum Kind {
    Number {
        unit: Unit,
        steps: Steps,
        call: Call,
        get: fn(&StyleRefinement, Resolve) -> f32,
        set: fn(&mut StyleRefinement, f32),
    },
    Color {
        call: Call,
        get: fn(&StyleRefinement) -> Option<Hsla>,
        set: fn(&mut StyleRefinement, Hsla),
    },
    /// One of a few values, each a builder call of its own (`.flex_col()`); clicked through in order.
    Choice {
        len: usize,
        call: fn(usize) -> Option<&'static str>,
        get: fn(&StyleRefinement) -> Option<usize>,
        set: fn(&mut StyleRefinement, usize),
    },
}

/// One editable style field. `copy` puts the original's value back (its reset).
struct Field {
    label: &'static str,
    kind: Kind,
    copy: fn(&StyleRefinement, &mut StyleRefinement),
}

/// A field's value, compared against the original's to tell an edit.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Value {
    Number(f32),
    Color(Option<Hsla>),
    Choice(Option<usize>),
}

/// A style length the editor reads and writes in px.
trait PxSlot {
    fn read(&self, r: Resolve) -> Option<f32>;
}

impl PxSlot for Option<DefiniteLength> {
    fn read(&self, r: Resolve) -> Option<f32> {
        // A fraction is of the element's own width, as the panel's padding row reads it.
        self.map(|len| f32::from(len.to_pixels(r.size.width.into(), r.rem)))
    }
}

impl PxSlot for Option<Length> {
    fn read(&self, r: Resolve) -> Option<f32> {
        match self {
            Some(Length::Definite(len)) => Some(*len).read(r),
            Some(Length::Auto) | None => None,
        }
    }
}

impl PxSlot for Option<AbsoluteLength> {
    fn read(&self, r: Resolve) -> Option<f32> {
        self.map(|len| f32::from(len.to_pixels(r.rem)))
    }
}

/// A field whose reset copies `style.$place` back from the original.
macro_rules! field {
    ($label:literal, $($place:ident).+, $kind:expr) => {
        Field {
            label: $label,
            kind: $kind,
            copy: |from, to| to.$($place).+ = from.$($place).+.clone(),
        }
    };
}

/// A px length field at `style.$place`, set with `.$call(px(…))`; `$unset` is what it shows while unset.
macro_rules! length {
    ($label:literal, $call:literal, $steps:expr, $($place:ident).+, $unset:expr) => {
        field!(
            $label,
            $($place).+,
            Kind::Number {
                unit: Unit::Px,
                steps: $steps,
                call: Call::Method($call),
                get: |s, r| s.$($place).+.read(r).unwrap_or_else(|| $unset(r)),
                set: |s, v| s.$($place).+ = Some(px(v).into()),
            }
        )
    };
}

/// A field picking one row of `$table` (value, builder call) for `style.$place`.
macro_rules! choice {
    ($label:literal, $table:ident, $($place:ident).+) => {
        field!(
            $label,
            $($place).+,
            Kind::Choice {
                len: $table.len(),
                call: |i| $table.get(i).map(|row| row.1),
                get: |s| $table.iter().position(|row| Some(row.0) == s.$($place).+),
                set: |s, i| s.$($place).+ = $table.get(i).map(|row| row.0),
            }
        )
    };
}

/// Unset padding, margin, gap, border and radius are 0.
fn zero(_: Resolve) -> f32 {
    0.
}

// Each choice: the values in the order a click steps through them, with the builder call that sets each. Add a row
// for a value GPUI gains a builder for.
const DISPLAY: [(Display, &str); 4] = [
    (Display::Flex, ".flex()"),
    (Display::Grid, ".grid()"),
    (Display::Block, ".block()"),
    (Display::None, ".hidden()"),
];
const DIRECTION: [(FlexDirection, &str); 4] = [
    (FlexDirection::Row, ".flex_row()"),
    (FlexDirection::Column, ".flex_col()"),
    (FlexDirection::RowReverse, ".flex_row_reverse()"),
    (FlexDirection::ColumnReverse, ".flex_col_reverse()"),
];
const WRAP: [(FlexWrap, &str); 3] = [
    (FlexWrap::NoWrap, ".flex_nowrap()"),
    (FlexWrap::Wrap, ".flex_wrap()"),
    (FlexWrap::WrapReverse, ".flex_wrap_reverse()"),
];
const ITEMS: [(AlignItems, &str); 5] = [
    (AlignItems::FlexStart, ".items_start()"),
    (AlignItems::Center, ".items_center()"),
    (AlignItems::FlexEnd, ".items_end()"),
    (AlignItems::Baseline, ".items_baseline()"),
    (AlignItems::Stretch, ".items_stretch()"),
];
const JUSTIFY: [(JustifyContent, &str); 6] = [
    (JustifyContent::Start, ".justify_start()"),
    (JustifyContent::Center, ".justify_center()"),
    (JustifyContent::End, ".justify_end()"),
    (JustifyContent::SpaceBetween, ".justify_between()"),
    (JustifyContent::SpaceAround, ".justify_around()"),
    (JustifyContent::SpaceEvenly, ".justify_evenly()"),
];

/// The first shadow, made (black at a quarter, no offset or blur) when there is none, handed to `f`.
fn with_shadow(s: &mut StyleRefinement, f: impl FnOnce(&mut BoxShadow)) {
    let shadows = s.box_shadow.get_or_insert_with(Vec::new);
    if shadows.is_empty() {
        shadows.push(BoxShadow {
            color: hsla(0., 0., 0., 0.25),
            offset: point(px(0.), px(0.)),
            blur_radius: px(0.),
            spread_radius: px(0.),
            inset: false,
        });
    }
    if let Some(first) = shadows.first_mut() {
        f(first)
    }
}

fn shadow(s: &StyleRefinement) -> Option<&BoxShadow> {
    s.box_shadow.as_ref()?.first()
}

/// A shadow field reading `$get` of the first shadow and writing `$set`; reset puts the whole shadow back.
macro_rules! shadow {
    ($label:literal, $get:expr, $set:expr) => {
        field!(
            $label,
            box_shadow,
            Kind::Number {
                unit: Unit::Px,
                steps: SIGNED,
                call: Call::Shadow,
                get: |s, _| shadow(s).map_or(0., $get),
                set: |s, v| with_shadow(s, |shadow| $set(shadow, px(v))),
            }
        )
    };
}

/// Every field the editor shows, in panel order. Add a row for another style field (a `length!`, `choice!` or
/// `field!` with its `Kind`); its control, reset and code follow from the row.
const FIELDS: &[Field] = &[
    length!("width", "w", LENGTH, size.width, |r: Resolve| f32::from(
        r.size.width
    )),
    length!("height", "h", LENGTH, size.height, |r: Resolve| f32::from(
        r.size.height
    )),
    length!("padding top", "pt", LENGTH, padding.top, zero),
    length!("padding right", "pr", LENGTH, padding.right, zero),
    length!("padding bottom", "pb", LENGTH, padding.bottom, zero),
    length!("padding left", "pl", LENGTH, padding.left, zero),
    length!("margin top", "mt", SIGNED, margin.top, zero),
    length!("margin right", "mr", SIGNED, margin.right, zero),
    length!("margin bottom", "mb", SIGNED, margin.bottom, zero),
    length!("margin left", "ml", SIGNED, margin.left, zero),
    length!("gap x", "gap_x", LENGTH, gap.width, zero),
    length!("gap y", "gap_y", LENGTH, gap.height, zero),
    field!(
        "background",
        background,
        Kind::Color {
            call: Call::Method("bg"),
            get: |s| s.background.as_ref()?.color()?.as_solid(),
            set: |s, c| s.background = Some(c.into()),
        }
    ),
    field!(
        "text colour",
        text.color,
        Kind::Color {
            call: Call::Method("text_color"),
            get: |s| s.text.color,
            set: |s, c| s.text.color = Some(c),
        }
    ),
    length!(
        "text size",
        "text_size",
        LENGTH,
        text.font_size,
        |r: Resolve| { f32::from(r.font) }
    ),
    field!(
        "border colour",
        border_color,
        Kind::Color {
            call: Call::Method("border_color"),
            get: |s| s.border_color,
            set: |s, c| s.border_color = Some(c),
        }
    ),
    length!("border top", "border_t", LENGTH, border_widths.top, zero),
    length!(
        "border right",
        "border_r",
        LENGTH,
        border_widths.right,
        zero
    ),
    length!(
        "border bottom",
        "border_b",
        LENGTH,
        border_widths.bottom,
        zero
    ),
    length!("border left", "border_l", LENGTH, border_widths.left, zero),
    length!(
        "radius top left",
        "rounded_tl",
        LENGTH,
        corner_radii.top_left,
        zero
    ),
    length!(
        "radius top right",
        "rounded_tr",
        LENGTH,
        corner_radii.top_right,
        zero
    ),
    length!(
        "radius bottom right",
        "rounded_br",
        LENGTH,
        corner_radii.bottom_right,
        zero
    ),
    length!(
        "radius bottom left",
        "rounded_bl",
        LENGTH,
        corner_radii.bottom_left,
        zero
    ),
    field!(
        "opacity",
        opacity,
        Kind::Number {
            unit: Unit::Plain,
            steps: RATIO,
            call: Call::Method("opacity"),
            get: |s, _| s.opacity.unwrap_or(1.),
            set: |s, v| s.opacity = Some(v),
        }
    ),
    shadow!(
        "shadow x",
        |s: &BoxShadow| f32::from(s.offset.x),
        |s: &mut BoxShadow, v| s.offset.x = v
    ),
    shadow!(
        "shadow y",
        |s: &BoxShadow| f32::from(s.offset.y),
        |s: &mut BoxShadow, v| s.offset.y = v
    ),
    shadow!(
        "shadow blur",
        |s: &BoxShadow| f32::from(s.blur_radius),
        |s: &mut BoxShadow, v| s.blur_radius = v
    ),
    shadow!(
        "shadow spread",
        |s: &BoxShadow| f32::from(s.spread_radius),
        |s: &mut BoxShadow, v| s.spread_radius = v
    ),
    field!(
        "shadow colour",
        box_shadow,
        Kind::Color {
            call: Call::Shadow,
            get: |s| shadow(s).map(|shadow| shadow.color),
            set: |s, c| with_shadow(s, |shadow| shadow.color = c),
        }
    ),
    choice!("display", DISPLAY, display),
    choice!("direction", DIRECTION, flex_direction),
    choice!("wrap", WRAP, flex_wrap),
    choice!("align items", ITEMS, align_items),
    choice!("justify", JUSTIFY, justify_content),
    field!(
        "flex grow",
        flex_grow,
        Kind::Number {
            unit: Unit::Plain,
            steps: FACTOR,
            call: Call::Method("flex_grow"),
            get: |s, _| s.flex_grow.unwrap_or(0.),
            set: |s, v| s.flex_grow = Some(v),
        }
    ),
    field!(
        "flex shrink",
        flex_shrink,
        Kind::Number {
            unit: Unit::Plain,
            steps: FACTOR,
            call: Call::Method("flex_shrink"),
            get: |s, _| s.flex_shrink.unwrap_or(1.),
            set: |s, v| s.flex_shrink = Some(v),
        }
    ),
    field!(
        "grid columns",
        grid_cols,
        Kind::Number {
            unit: Unit::Count,
            steps: TRACKS,
            call: Call::Method("grid_cols"),
            get: |s, _| s.grid_cols.map_or(0., |grid| f32::from(grid.repeat)),
            // `.grid_cols(n)`'s template, so the copied code builds what is shown.
            set: |s, v| {
                s.grid_cols = Some(GridTemplate {
                    repeat: v as u16,
                    min_size: GridTemplateMinSize::Zero,
                })
            },
        }
    ),
    field!(
        "grid rows",
        grid_rows,
        Kind::Number {
            unit: Unit::Count,
            steps: TRACKS,
            call: Call::Method("grid_rows"),
            get: |s, _| s.grid_rows.map_or(0., |grid| f32::from(grid.repeat)),
            set: |s, v| {
                s.grid_rows = Some(GridTemplate {
                    repeat: v as u16,
                    min_size: GridTemplateMinSize::Zero,
                })
            },
        }
    ),
];

impl Field {
    fn value(&self, s: &StyleRefinement, r: Resolve) -> Value {
        match &self.kind {
            Kind::Number { get, .. } => Value::Number(get(s, r)),
            Kind::Color { get, .. } => Value::Color(get(s)),
            Kind::Choice { get, .. } => Value::Choice(get(s)),
        }
    }

    /// The builder call that sets this field to its value in `s`; `None` while it has none.
    fn code(&self, s: &StyleRefinement, r: Resolve) -> Option<String> {
        match &self.kind {
            Kind::Number {
                unit,
                call: Call::Method(name),
                get,
                ..
            } => Some(format!(".{name}({})", number(*unit, get(s, r)))),
            Kind::Color {
                call: Call::Method(name),
                get,
                ..
            } => get(s).map(|c| format!(".{name}({})", color(c))),
            Kind::Number {
                call: Call::Shadow, ..
            }
            | Kind::Color {
                call: Call::Shadow, ..
            } => Some(shadow_code(s)),
            Kind::Choice { call, get, .. } => get(s).and_then(call).map(str::to_owned),
        }
    }
}

/// `v` as code: `px(16.)`, `0.5` or `3`, shed of float noise.
pub(super) fn number(unit: Unit, v: f32) -> String {
    let v = (v * 100.).round() / 100.;
    let plain = match v.fract() == 0. {
        true => format!("{v:.0}."),
        false => format!("{v}"),
    };
    match unit {
        Unit::Px => format!("px({plain})"),
        Unit::Plain => plain,
        Unit::Count => format!("{v:.0}"),
    }
}

/// `c` as code: `rgb(0x1e1e2e)`, or `rgba(0x1e1e2e80)` when translucent.
pub(super) fn color(c: Hsla) -> String {
    match to_rgba8(c) {
        [r, g, b, 255] => format!("rgb(0x{r:02x}{g:02x}{b:02x})"),
        [r, g, b, a] => format!("rgba(0x{r:02x}{g:02x}{b:02x}{a:02x})"),
    }
}

fn shadow_code(s: &StyleRefinement) -> String {
    let shadows: Vec<String> = s
        .box_shadow
        .iter()
        .flatten()
        .map(|shadow| {
            format!(
                "BoxShadow {{ color: {}.into(), offset: point({}, {}), blur_radius: {}, spread_radius: {}, inset: {} }}",
                color(shadow.color),
                number(Unit::Px, f32::from(shadow.offset.x)),
                number(Unit::Px, f32::from(shadow.offset.y)),
                number(Unit::Px, f32::from(shadow.blur_radius)),
                number(Unit::Px, f32::from(shadow.spread_radius)),
                shadow.inset
            )
        })
        .collect();
    format!(".shadow(vec![{}])", shadows.join(", "))
}

/// The edits from `original` to `current` as builder calls, one per line, in field order.
fn code(original: &StyleRefinement, current: &StyleRefinement, r: Resolve) -> String {
    let mut calls: Vec<String> = FIELDS
        .iter()
        .filter(|field| field.value(original, r) != field.value(current, r))
        .filter_map(|field| field.code(current, r))
        .collect();
    // Every shadow field spells the same `.shadow(…)`.
    calls.dedup();
    calls.join("\n")
}

/// A field's control: the widget it edits with, and what of its field's [`Kind`] it reads the style by.
#[derive(Clone)]
enum Control {
    Number {
        spin: Entity<SpinButtonState>,
        steps: Steps,
        get: fn(&StyleRefinement, Resolve) -> f32,
    },
    Color {
        picker: Entity<ColorPickerState>,
        get: fn(&StyleRefinement) -> Option<Hsla>,
    },
    /// A button showing the current call; a click takes the next one.
    Choice {
        len: usize,
        call: fn(usize) -> Option<&'static str>,
        get: fn(&StyleRefinement) -> Option<usize>,
        set: fn(&mut StyleRefinement, usize),
    },
}

/// The editor for one pinned element: its style as GPUI first handed it over (what reset puts back and code is
/// measured from) and one control per [`FIELDS`] row.
pub(super) struct StyleEditor {
    id: InspectorElementId,
    original: Rc<StyleRefinement>,
    controls: Vec<Control>,
    /// The colour field whose picker is unfolded.
    unfolded: Option<usize>,
    _subscriptions: Vec<Subscription>,
}

/// The style editor's life on one window. Transitions: [`Edit::follow`] (the inspector's mode) and [`editor`] (the
/// first frame GPUI hands the pinned element's style over).
pub(super) enum Edit {
    /// Nothing pinned.
    Idle,
    /// `id` is pinned; its editor is built when its style comes.
    Pending(InspectorElementId),
    /// The pinned element's editor. Kept while the inspector hovers again: GPUI keeps the element's state (and so
    /// its edits) until another element is picked.
    Editing(Box<StyleEditor>),
}

impl Edit {
    /// The edit once the inspector is in `mode`.
    pub(super) fn follow(self, mode: &InspectorMode) -> Self {
        match (self, mode) {
            (Self::Editing(editor), InspectorMode::Pinned(id)) if &editor.id == id => {
                Self::Editing(editor)
            }
            (Self::Pending(pending), InspectorMode::Pinned(id)) if &pending == id => {
                Self::Pending(pending)
            }
            (Self::Idle | Self::Pending(_) | Self::Editing(_), InspectorMode::Pinned(id)) => {
                Self::Pending(id.clone())
            }
            (Self::Editing(editor), InspectorMode::Hover) => Self::Editing(editor),
            (Self::Idle | Self::Pending(_), InspectorMode::Hover)
            | (
                Self::Idle | Self::Pending(_) | Self::Editing(_),
                InspectorMode::Off | InspectorMode::Open,
            ) => Self::Idle,
        }
    }
}

fn edit_mut(window: WindowId, cx: &mut App) -> Option<&mut Edit> {
    Some(&mut inspection(cx)?.open.get_mut(&window)?.edit)
}

/// Writes `edit` into `id`'s style through GPUI's inspector state; nothing once `id` is no longer GPUI's active
/// element. Call it from an event, never while GPUI renders the inspector (it updates the inspector).
fn apply(
    window: &mut Window,
    cx: &mut App,
    id: &InspectorElementId,
    edit: impl FnOnce(&mut StyleRefinement),
) {
    window.with_inspector_state::<DivInspectorState, _>(Some(id), cx, |state, _| {
        if let Some(state) = state {
            edit(&mut state.base_style)
        }
    });
    window.refresh();
}

/// [`apply`] from a widget's event, which runs outside any window update.
fn apply_in(
    handle: AnyWindowHandle,
    cx: &mut App,
    id: &InspectorElementId,
    edit: impl FnOnce(&mut StyleRefinement),
) {
    // A closed window has nothing left to edit.
    handle
        .update(cx, |_, window, cx| apply(window, cx, id, edit))
        .ok();
}

impl StyleEditor {
    fn new(
        id: InspectorElementId,
        style: &StyleRefinement,
        r: Resolve,
        window: &mut Window,
        cx: &mut App,
    ) -> Self {
        let handle = window.window_handle();
        let mut subscriptions = Vec::new();
        let controls = FIELDS
            .iter()
            .map(|field| match &field.kind {
                Kind::Number {
                    steps, get, set, ..
                } => {
                    let set = *set;
                    let spin = cx.new(|cx| {
                        SpinButtonState::new(f64::from(get(style, r)), field.label, window, cx)
                            .range(steps.min, steps.max)
                            .steps(steps.step, steps.page)
                            .digits(steps.digits)
                    });
                    let id = id.clone();
                    subscriptions.push(cx.subscribe(&spin, move |_, event, cx| match event {
                        SpinButtonEvent::Change(v) => {
                            apply_in(handle, cx, &id, |s| set(s, *v as f32))
                        }
                    }));
                    Control::Number {
                        spin,
                        steps: *steps,
                        get: *get,
                    }
                }
                Kind::Color { get, set, .. } => {
                    let set = *set;
                    let start = get(style).unwrap_or(hsla(0., 0., 1., 1.));
                    let picker = cx.new(|cx| {
                        ColorPickerState::new(format!("inspector-{}", field.label), cx)
                            .default_value(start)
                    });
                    let id = id.clone();
                    subscriptions.push(cx.subscribe(&picker, move |_, event, cx| match event {
                        ColorPickerEvent::Change(c) => apply_in(handle, cx, &id, |s| set(s, *c)),
                        ColorPickerEvent::Release(_) => {}
                    }));
                    Control::Color { picker, get: *get }
                }
                Kind::Choice {
                    len,
                    call,
                    get,
                    set,
                } => Control::Choice {
                    len: *len,
                    call: *call,
                    get: *get,
                    set: *set,
                },
            })
            .collect();
        Self {
            id,
            original: Rc::new(style.clone()),
            controls,
            unfolded: None,
            _subscriptions: subscriptions,
        }
    }
}

/// The editor for the picked element `id` when it is the pinned one (built on its first frame), else `None`.
pub(super) fn editor(
    id: &InspectorElementId,
    state: &DivInspectorState,
    r: Resolve,
    tokens: InspectorTokens,
    ink: &RulerInk,
    window: &mut Window,
    cx: &mut App,
) -> Option<AnyElement> {
    // Its controls draw with the theme, which a window without one lacks.
    Theme::try_global(cx).ok()?;
    let wid = window.window_handle().window_id();
    if matches!(edit_mut(wid, cx), Some(Edit::Pending(pending)) if pending == id) {
        let built = StyleEditor::new(id.clone(), &state.base_style, r, window, cx);
        if let Some(edit) = edit_mut(wid, cx) {
            *edit = Edit::Editing(Box::new(built));
        }
    }
    let (original, controls, unfolded) = match edit_mut(wid, cx)? {
        Edit::Editing(editor) if &editor.id == id => (
            editor.original.clone(),
            editor.controls.clone(),
            editor.unfolded,
        ),
        Edit::Editing(_) | Edit::Pending(_) | Edit::Idle => return None,
    };
    let current = &state.base_style;
    let code = code(&original, current, r);
    let mut rows = Vec::new();
    for (i, (field, control)) in FIELDS.iter().zip(controls).enumerate() {
        let edited = field.value(current, r) != field.value(&original, r);
        let input = match control {
            Control::Number { spin, steps, get } => {
                let v = get(current, r);
                // Follow the style (a reset, an edit GPUI dropped); compared snapped and within half a step, as the
                // spin button holds it, so a value finer than its step (or float noise) does not reset it every frame.
                let want = snap_value_to_step(f64::from(v), steps.min, steps.max, steps.step);
                if (spin.read(cx).value() - want).abs() > steps.step / 2. {
                    spin.update(cx, |spin, cx| spin.set_value(want, window, cx));
                }
                SpinButton::new(("inspector-style", i), &spin).into_any_element()
            }
            Control::Color { picker, get } => {
                let c = get(current);
                if let Some(c) = c
                    && to_rgba8(picker.read(cx).value()) != to_rgba8(c)
                {
                    picker.update(cx, |picker, cx| picker.set_value(c, cx));
                }
                let swatch = div()
                    .id(("inspector-swatch", i))
                    .flex()
                    .gap(tokens.space / 2.)
                    .cursor_pointer()
                    .child(
                        div()
                            .size(tokens.text_size)
                            .border_1()
                            .border_color(ink.tick)
                            .bg(c.unwrap_or(hsla(0., 0., 0., 0.))),
                    )
                    .child(c.map_or("unset".to_owned(), color))
                    .on_click(move |_, window, cx| {
                        if let Some(Edit::Editing(editor)) = edit_mut(wid, cx) {
                            editor.unfolded = match editor.unfolded == Some(i) {
                                true => None,
                                false => Some(i),
                            };
                        }
                        window.refresh();
                    });
                let picker = (unfolded == Some(i))
                    .then(|| ColorPicker::new(&picker).alpha(true).into_any_element());
                div()
                    .flex()
                    .flex_col()
                    .gap(tokens.space / 2.)
                    .child(swatch)
                    .children(picker)
                    .into_any_element()
            }
            Control::Choice {
                len,
                call,
                get,
                set,
            } => {
                let (at, id) = (get(current), id.clone());
                let next = at.map_or(0, |at| (at + 1) % len);
                Button::new(("inspector-choice", i))
                    .size(ControlSize::Small)
                    .label(at.and_then(call).unwrap_or("unset"))
                    .on_click(move |_, window, cx| apply(window, cx, &id, |s| set(s, next)))
                    .into_any_element()
            }
        };
        let reset = edited.then(|| {
            let (copy, id, original) = (field.copy, id.clone(), original.clone());
            Button::new(("inspector-reset", i))
                .size(ControlSize::Small)
                .label("Reset")
                .on_click(move |_, window, cx| apply(window, cx, &id, |s| copy(&original, s)))
        });
        rows.push(
            div()
                .flex()
                .items_center()
                .gap(tokens.space / 2.)
                .child(
                    div()
                        .w(tokens.space * 7.)
                        .flex_none()
                        .text_color(match edited {
                            true => ink.text,
                            false => ink.tick,
                        })
                        .child(field.label),
                )
                .child(div().flex_1().child(input))
                .children(reset),
        );
    }
    let actions = (!code.is_empty()).then(|| {
        let (id, original, copied) = (id.clone(), original.clone(), code.clone());
        div()
            .flex()
            .gap(tokens.space / 2.)
            .child(
                Button::new("inspector-copy-code")
                    .size(ControlSize::Small)
                    .label("Copy as code")
                    .on_click(move |_, _, cx| {
                        cx.write_clipboard(
                            gpui::ClipboardKind::Standard,
                            ClipboardItem::new_string(copied.clone()),
                        )
                    }),
            )
            .child(
                Button::new("inspector-reset-all")
                    .size(ControlSize::Small)
                    .label("Reset all")
                    .on_click(move |_, window, cx| {
                        apply(window, cx, &id, |s| *s = (*original).clone())
                    }),
            )
    });
    Some(
        div()
            .key_context(CONTEXT)
            .flex()
            .flex_col()
            .gap(tokens.space / 2.)
            .pt(tokens.space)
            .child("Style")
            .children(actions)
            .children((!code.is_empty()).then(|| {
                div()
                    .p(tokens.space / 2.)
                    .border_1()
                    .border_color(ink.tick)
                    .children(code.lines().map(|line| div().child(line.to_owned())))
            }))
            .children(rows)
            .into_any_element(),
    )
}
