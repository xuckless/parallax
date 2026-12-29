// Shares the elastic slider's and switch's machinery (fixed-step clock, `Part`, `Rule`, springs) and the owner's
// baseline (docs/widget-harness.md): every part on whole device pixels, every number a derived field, every motion a
// spring that retargets from where it is.

//! The picker family's shared kit: a [`Subject`] is a pure motion model plus its drawn parts; [`PickerState`] holds it
//! with a clock, focus and a journal, and [`Picker`] draws any subject on a canvas, so the calendar, the fields, the
//! date picker, the time dial and the colour picker share one element, one paint table and one input path.

use std::rc::Rc;

use gpui::prelude::FluentBuilder as _;
use gpui::{
    App, Bounds, ContentMask, Context, Entity, EventEmitter, FocusHandle, Hsla,
    InteractiveElement as _, IntoElement, KeyDownEvent, MouseButton, MouseDownEvent,
    MouseMoveEvent, MouseUpEvent, ParentElement as _, Pixels, Point, RenderOnce, ScrollEvent,
    SharedString, StatefulInteractiveElement as _, Styled as _, TextAlign, TextRun, TouchDragKind,
    Window, canvas, div, note_vertical_scroll_room, point, px, size,
};
use parallax_motion::touch_physics::{SpringState, spring_step};

use crate::ActiveTheme as _;
use crate::overlays::{Curve, OverlayBase, Room, Tween};
use crate::slider::elastic::{Clock, Part, Rule, Timed, elastic_font};
use crate::switch::elastic::{contrast, mix};
use crate::text_field::elastic::field_fill;
use crate::theme_contrast::edged;
use crate::{DeferredPopover, GlobalState, TouchHold, TouchPointer, on_touch_pointer};

/// The picker family's base numbers. Every widget's metrics and tuning derive from these, as the switch's do.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PickerBase {
    /// Grid unit, px: even, so half of any multiple lands on a whole pixel at 1x (shared with the slider).
    pub u: f32,
    /// Minimum touch target, px (Fitts; Apple HIG 44 pt, WCAG 2.5.8 24 px minimum).
    pub target: f32,
    /// The golden ratio.
    pub phi: f32,
    /// Line-height ratio for text boxes (√2, inside the 1.3–1.5 UI band).
    pub line: f32,
    /// Body font size, px (the owner's 14).
    pub font: f32,
    /// The travelling indicator's spring: damping ratio (1: no bounce, owner's Encouraged #13).
    pub settle_zeta: f32,
    /// Its settling time, s (the owner's surface, 200 ms).
    pub settle_time: f32,
    /// The stretch spring's damping ratio (0.7: the squash may overshoot, damped).
    pub stretch_zeta: f32,
    /// The stretch spring's settling time, s (Material short 200 ms).
    pub stretch_time: f32,
    /// Most a knob stretches with speed (owner's Encouraged #5: 12%).
    pub stretch_max: f32,
    /// The details' lag behind the body, s (Overlap: the owner's 70–120 ms staggers).
    pub detail_lag_time: f32,
    /// Least contrast for non-text parts (WCAG 1.4.11 non-text contrast 3:1).
    pub contrast: f32,
    /// Least contrast for text (WCAG 1.4.3 text 4.5:1).
    pub text_contrast: f32,
}

impl PickerBase {
    /// Today's base numbers.
    pub const DEFAULT: Self = Self {
        u: 2.,
        target: 44.,
        phi: std::f32::consts::GOLDEN_RATIO,
        line: std::f32::consts::SQRT_2,
        font: 14.,
        settle_zeta: 1.,
        settle_time: 0.2,
        stretch_zeta: 0.7,
        stretch_time: 0.2,
        stretch_max: 0.12,
        detail_lag_time: 0.1,
        contrast: 3.,
        text_contrast: 4.5,
    };
}

impl Default for PickerBase {
    fn default() -> Self {
        Self::DEFAULT
    }
}

/// A colour role of the theme. A new role is a variant here and a row in [`Role::of`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Role {
    /// The page behind a widget.
    Background,
    /// Text on the page.
    Foreground,
    /// A field's fill: a quiet one that is seen on the page.
    Field,
    /// The selection: indicators, hands, highlights.
    Primary,
    /// Text on the selection.
    OnPrimary,
    /// Quiet text: placeholders, disabled.
    Quiet,
    /// The focus ring.
    Ring,
}

impl Role {
    /// The theme's colour for this role; disabled widgets use the muted roles (WCAG exempts them), never opacity.
    pub fn of(self, cx: &App, disabled: bool) -> Hsla {
        let c = cx.theme().colors;
        match (self, disabled) {
            (Role::Background, _) => c.background,
            (Role::Foreground, false) => c.foreground,
            (Role::Field, false) => field_fill(&c),
            (Role::Primary, false) => c.primary,
            (Role::OnPrimary, false) => c.primary_foreground,
            (Role::Quiet, _) => c.muted_foreground,
            (Role::Ring, _) => c.ring,
            (Role::Foreground | Role::OnPrimary, true) => c.muted_foreground,
            (Role::Field | Role::Primary, true) => c.muted,
        }
    }
}

/// A fill: a role, two roles mixed (a colour that follows a travelling indicator), or a fixed colour (the picked one).
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Colour {
    /// A theme role.
    Role(Role),
    /// `a` to `b` by `t`.
    Mix(Role, Role, f32),
    /// A colour the widget itself owns.
    Raw(Hsla),
    /// Text in a field's slot: its colour at rest is the foreground (or, for a placeholder, the muted role mixed
    /// toward the foreground just until it reaches that contrast on the field fill), turning to the on-selection
    /// colour as the highlight arrives (`near`); `shown` fades it to the slot's actual background, which is the field
    /// fill turning to the selection colour with `near`, so a fade never passes through a colour the slot lacks.
    Slot {
        /// The role the text has at rest (foreground, primary for today, quiet when inactive).
        rest: Role,
        /// The surface the slot sits on.
        ground: Role,
        /// How much the highlight covers the slot, 0 to 1.
        near: f32,
        /// How visible the text is, 0 to 1.
        shown: f32,
        /// A placeholder's least contrast on the field fill (WCAG 1.4.3), when it is one.
        placeholder: Option<f32>,
    },
}

impl Colour {
    fn of(self, cx: &App, disabled: bool) -> Hsla {
        match self {
            Colour::Role(r) => r.of(cx, disabled),
            Colour::Mix(a, b, t) => mix(a.of(cx, disabled), b.of(cx, disabled), t),
            Colour::Raw(c) => c,
            Colour::Slot {
                rest: role,
                ground,
                near,
                shown,
                placeholder,
            } => {
                let (fill, quiet, fg) = (
                    ground.of(cx, disabled),
                    Role::Quiet.of(cx, disabled),
                    role.of(cx, disabled),
                );
                // The placeholder: muted mixed toward the foreground until it reads (per theme).
                let rest = match placeholder {
                    Some(min) if !disabled => (0..=50)
                        .map(|i| mix(quiet, Role::Foreground.of(cx, false), i as f32 / 50.))
                        .find(|c| contrast(*c, fill) >= min)
                        .unwrap_or(Role::Foreground.of(cx, false)),
                    Some(_) => quiet,
                    None => fg,
                };
                let back = mix(fill, Role::Primary.of(cx, disabled), near);
                mix(
                    mix(rest, Role::OnPrimary.of(cx, disabled), near),
                    back,
                    1. - shown,
                )
            }
        }
    }
}

/// How a drawn part is painted. Add a variant and a row in [`Draw`]'s painter to draw something new.
#[derive(Clone, Debug, PartialEq)]
pub enum Look {
    /// Not drawn: a hit and measuring box.
    Bare,
    /// A filled rounded rectangle.
    Fill(Colour),
    /// An outline of this width (device px), just inside the part's bounds.
    Ring(Colour, f32),
    /// Text in the box, centred or at its start.
    Text {
        /// The text.
        text: String,
        /// Font size, logical px.
        size: f32,
        /// Colour.
        colour: Colour,
        /// Centred in the box (else at its start edge).
        centred: bool,
    },
    /// A `parallax-icons` icon by name, on its 24 keyline box centred in the part's box.
    Icon(&'static str, Colour),
    /// A stroke from one point to another, device px, this wide.
    Line(Colour, f32, (f32, f32), (f32, f32)),
    /// A two-stop linear gradient (GPUI angle in degrees) over a rounded rectangle.
    Gradient {
        /// GPUI's gradient angle.
        angle: f32,
        /// Colour at the start.
        from: Hsla,
        /// Colour at the end.
        to: Hsla,
    },
}

/// Which corners a part rounds: a bar of segments rounds only its outer ends, so the caps are exact.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Round {
    /// All four.
    All,
    /// The left two.
    Left,
    /// The right two.
    Right,
}

/// One drawn part: its box (device px, whole), its corner radius (device px), how it is painted, and what clips it.
#[derive(Clone, Debug, PartialEq)]
pub struct Draw {
    /// Name and bounds, as the harness measures them (opacity 0: not drawn).
    pub part: Part,
    /// Corner radius, device px.
    pub radius: f32,
    /// How it is painted.
    pub look: Look,
    /// The box it is clipped to, device px.
    pub clip: Option<Bounds<f32>>,
    /// Which corners the radius rounds.
    pub round: Round,
}

impl Draw {
    /// A drawn part.
    pub fn new(name: &'static str, bounds: Bounds<f32>, radius: f32, look: Look) -> Self {
        Self {
            part: Part {
                name,
                bounds,
                opacity: 1.,
            },
            radius,
            look,
            clip: None,
            round: Round::All,
        }
    }

    /// The same, clipped to `clip`.
    pub fn clipped(mut self, clip: Bounds<f32>) -> Self {
        self.clip = Some(clip);
        self
    }

    /// The same, rounding only these corners.
    pub fn rounded(mut self, round: Round) -> Self {
        self.round = round;
        self
    }

    /// The same, drawn only when `shown`.
    pub fn when(mut self, shown: bool) -> Self {
        self.part.opacity = f32::from(u8::from(shown));
        self
    }
}

/// What a subject lays out and measures with.
#[derive(Clone, Copy)]
pub struct Frame<'a> {
    /// The widget's top-left, logical px.
    pub origin: Point<Pixels>,
    /// The width it was given, logical px.
    pub width: f32,
    /// Device pixels per logical pixel.
    pub scale: f32,
    /// Whether the focus ring shows (keyboard focus).
    pub ring: bool,
    /// Width of a text at a font size, logical px.
    pub measure: &'a dyn Fn(&str, f32) -> f32,
}

/// A widget's surface over the page (see [`Subject::over`]).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Over {
    /// The box the widget has in the page, open or closed, logical px.
    pub closed: (f32, f32),
    /// Whether the surface is open, or opening.
    pub open: bool,
    /// How far it is open, 0..=1.
    pub shown: f32,
    /// The name of the part that is the surface: it casts the theme's floating shadow as it opens.
    pub surface: &'static str,
}

/// A pointer event, logical px from the widget's top-left.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Ptr {
    /// Went down.
    Down(f32, f32),
    /// Moved while held.
    Move(f32, f32),
    /// Let go.
    Up,
}

/// A picker widget's motion model and drawing. Implementors are plain values advanced by an explicit clock.
pub trait Subject: Clone + std::fmt::Debug + PartialEq + 'static {
    /// Sizes.
    type Metrics: Copy + std::fmt::Debug + PartialEq + 'static;
    /// The feel.
    type Tuning: Copy + std::fmt::Debug + PartialEq + 'static;
    /// What can happen to it.
    type Input: Copy + std::fmt::Debug + PartialEq + 'static;
    /// The accessible role.
    const ROLE: gpui::Role;
    /// The finger drag the widget competes for (none: a finger's pan scrolls what holds it). A widget whose
    /// pointer moves do something sets it.
    const TOUCH_DRAG: Option<TouchDragKind> = None;

    /// This widget's sizes and feel in the theme.
    fn tokens(tokens: &PickerTokens) -> (Self::Metrics, Self::Tuning);
    /// `metrics` with letters `k` times as large (the system's text size), and the boxes that hold them.
    fn text_scaled(metrics: Self::Metrics, k: f32) -> Self::Metrics {
        let _ = k;
        metrics
    }
    /// The clock time reached, s.
    fn time(&self) -> f64;
    /// Sets the clock time without stepping.
    fn set_time(&mut self, t: f64);
    /// Steps the springs up to `t`.
    fn advance_to(&mut self, t: f64);
    /// Advances to the input's time, then applies it.
    fn apply(&mut self, timed: Timed<Self::Input>);
    /// Whether anything still moves.
    fn moving(&self) -> bool;
    /// Whether a pointer holds the widget.
    fn held(&self) -> bool;
    /// Takes the feel.
    fn set_tuning(&mut self, tuning: Self::Tuning);
    /// The same model let go: no pointer holds it.
    fn released(self) -> Self;
    /// The size, logical px, for a width.
    fn size(m: &Self::Metrics, width: f32) -> (f32, f32);
    /// The parts, in drawing order, device px.
    fn draws(&self, m: &Self::Metrics, f: &Frame) -> Vec<Draw>;
    /// What a pointer event does.
    fn pointer(&self, m: &Self::Metrics, f: &Frame, ptr: Ptr) -> Vec<Self::Input>;
    /// What a key does (`shift` held).
    fn key(&self, key: &str, shift: bool) -> Option<Self::Input>;
    /// The input that tells the model its size (laid out px), when it needs one.
    fn resize(&self, m: &Self::Metrics, width: f32) -> Option<Self::Input>;
    /// Takes the metrics each frame, for a model whose motion depends on them (the colour picker's thumb travel).
    /// Most models need nothing.
    fn fit(&mut self, _m: &Self::Metrics) {}
    /// For a widget whose open surface lies over the page: the closed box and how open it is. [`Subject::size`] is then
    /// the open surface's. None: all of the widget is in the page.
    fn over(&self, _m: &Self::Metrics, _f: &Frame) -> Option<Over> {
        None
    }
    /// Where on the open surface the item with the keys lies, top and bottom, logical px from the surface's top: a
    /// surface lower than its content (a low window) scrolls to it.
    fn marked(&self, _m: &Self::Metrics) -> Option<(f32, f32)> {
        None
    }
    /// What a press outside an open surface, or the focus leaving it, does.
    fn dismiss(&self) -> Option<Self::Input> {
        None
    }
    /// The geometry table.
    fn rules(m: &Self::Metrics, t: &Self::Tuning) -> Vec<Rule>;
    /// Whether `rule` holds now.
    fn applies(&self, rule: &Rule) -> bool;
    /// The value as text (the accessible value).
    fn value_text(&self) -> String;
    /// What gaining or losing keyboard focus does (the field's segment highlight); most widgets ignore it.
    fn focus(&self, _on: bool) -> Option<Self::Input> {
        None
    }
    /// The accessible nodes laid over the canvas, in logical px from the widget's top-left (cells, headings).
    fn a11y(&self, _m: &Self::Metrics, _width: f32) -> Vec<Node> {
        Vec::new()
    }
}

/// One accessible node over a canvas-drawn part.
#[derive(Clone, Debug, PartialEq)]
pub struct Node {
    /// Its spoken name.
    pub label: String,
    /// Its role.
    pub role: gpui::Role,
    /// Its box, logical px: left, top, width, height.
    pub at: (f32, f32, f32, f32),
    /// Whether it is the selected one.
    pub selected: bool,
    /// Whether it cannot be picked.
    pub disabled: bool,
}

/// The picker family's defaults in the theme (`theme.parts.pickers`): a brand sets them app-wide; an instance's
/// `.metrics(..)` / `.tuning(..)` win over them.
#[derive(Clone, Copy, Debug, PartialEq, Default)]
pub struct PickerTokens {
    /// The calendar.
    pub calendar: crate::calendar::elastic::CalendarTokens,
    /// The date and time fields.
    pub field: crate::time_field::elastic::FieldTokens,
    /// The date picker.
    pub date_picker: crate::date_picker::elastic::DatePickerTokens,
    /// The time dial.
    pub time_dial: crate::time_dial::elastic::DialTokens,
    /// The colour picker.
    pub colour: crate::color_picker::elastic::ColourTokens,
}

/// Steps `s` toward `target` with a spring `(k, c)`.
pub(crate) fn go(s: &mut SpringState, target: f32, (k, c): (f32, f32), dt: f32) {
    let was = s.x;
    spring_step(s, target, k, c, dt);
    // A thousand cells away an `f32` is too coarse for the last steps: the spring would stand short of its target with
    // a speed that moves nothing, and ask for frames for ever.
    if s.x == was && (target - s.x).abs() <= s.x.abs() * f32::EPSILON * 128. {
        *s = SpringState { x: target, v: 0. };
    }
}

/// Whether `s` rests at `target`.
pub(crate) fn rests(s: &SpringState, target: f32) -> bool {
    s.v == 0. && s.x == target
}

/// The state: the model, its clock, focus, and whether it is disabled.
pub struct PickerState<S: Subject> {
    /// The motion.
    pub model: S,
    /// Where time comes from.
    pub clock: Clock,
    /// Every input since recording began, when recording.
    pub journal: Option<Vec<Timed<S::Input>>>,
    /// Disabled: no input, muted colours.
    pub disabled: bool,
    /// Keyboard focus.
    pub focus: FocusHandle,
    /// A finger's drag, which the model takes as the pointer's down, moves and up.
    touch: TouchHold,
    /// Whether the model was last told it has focus (see [`Subject::focus`]).
    focused: bool,
    /// Counts among the window's open popups while its surface is open, so an OS view steps back.
    popup: Option<DeferredPopover>,
    /// How far the content of an open surface is scrolled, logical px, in a window lower than it.
    scroll: Tween,
    /// How far it scrolls.
    range: f32,
}

/// The value changed.
#[derive(Clone, Debug, PartialEq)]
pub struct Changed(pub String);

impl<S: Subject> EventEmitter<Changed> for PickerState<S> {}

impl<S: Subject> PickerState<S> {
    /// Over `model` on the live clock.
    pub fn new(mut model: S, cx: &mut Context<Self>) -> Self {
        let clock = Clock::live(cx);
        model.set_time(clock.now(cx));
        Self {
            model,
            clock,
            journal: None,
            disabled: false,
            focus: cx.focus_handle(),
            touch: TouchHold::IDLE,
            focused: false,
            popup: None,
            scroll: Tween::rest(0.),
            range: 0.,
        }
    }

    /// Scrolls an open surface to `to`; whether there was a way to go.
    fn scroll_to(&mut self, to: f32, cx: &mut Context<Self>) -> bool {
        let to = to.clamp(0., self.range);
        let goes = to != self.scroll.at(self.model.time());
        if goes {
            self.scroll = Tween::rest(to);
            cx.notify();
        }
        goes
    }

    /// Scrolls an open surface so that what the keys are on shows.
    fn follow_keys(&mut self, m: &S::Metrics, height: f32, cx: &App) {
        let Some((a, b)) = self.model.marked(m).filter(|_| self.range > 0.) else {
            return;
        };
        let shown = height - self.range;
        let to = self.scroll.to.max(b - shown).min(a).clamp(0., self.range);
        match cx.theme().motion.reduce_motion.resolve(cx.reduce_motion()) {
            true => self.scroll = Tween::rest(to),
            false => {
                let (now, dur) = (self.model.time(), OverlayBase::DEFAULT.lead);
                self.scroll.go(now, to, 0., dur, Curve::Ease);
            }
        }
    }

    /// Applies `input` now: records it, advances the model, emits a change.
    pub fn input(&mut self, input: S::Input, cx: &mut Context<Self>) {
        let timed = Timed {
            t: self.clock.now(cx),
            input,
        };
        if let Some(journal) = &mut self.journal {
            journal.push(timed);
        }
        let was = self.model.value_text();
        self.model.apply(timed);
        let now = self.model.value_text();
        if now != was {
            cx.emit(Changed(now));
        }
        cx.notify();
    }
}

type PartsHook = Box<dyn Fn(&[Part], &mut Window, &mut App)>;

/// The element for any [`Subject`]: draws its parts on a canvas and routes the pointer and keys to it.
#[derive(IntoElement)]
pub struct Picker<S: Subject> {
    state: Entity<PickerState<S>>,
    label: SharedString,
    width: f32,
    metrics: Option<S::Metrics>,
    tuning: Option<S::Tuning>,
    on_parts: Option<PartsHook>,
}

impl<S: Subject> Picker<S> {
    /// A picker over `state`, `width` logical px wide.
    pub fn new(state: &Entity<PickerState<S>>, width: f32) -> Self {
        Self {
            state: state.clone(),
            label: "".into(),
            width,
            metrics: None,
            tuning: None,
            on_parts: None,
        }
    }

    /// Sizes for this instance, over the theme's.
    pub fn metrics(mut self, metrics: S::Metrics) -> Self {
        self.metrics = Some(metrics);
        self
    }

    /// The feel for this instance, over the theme's.
    pub fn tuning(mut self, tuning: S::Tuning) -> Self {
        self.tuning = Some(tuning);
        self
    }

    /// The accessible label.
    pub fn label(mut self, label: impl Into<SharedString>) -> Self {
        self.label = label.into();
        self
    }

    /// Debug hook: `hook` gets every drawn part each paint, in device px.
    pub fn on_parts(mut self, hook: impl Fn(&[Part], &mut Window, &mut App) + 'static) -> Self {
        self.on_parts = Some(Box::new(hook));
        self
    }
}

/// Width of `text` at `size` px in `font`, logical px.
pub fn measure_text(window: &Window, font: &gpui::Font, text: &str, size: f32) -> f32 {
    let run = TextRun {
        len: text.len(),
        font: font.clone(),
        color: gpui::black(),
        background_color: None,
        underline: None,
        strikethrough: None,
    };
    f32::from(
        window
            .text_system()
            .shape_line(text.to_string().into(), px(size), &[run], None)
            .width,
    )
}

/// The theme's (or instance's) metrics and tuning for `S`.
fn resolved<S: Subject>(
    cx: &App,
    metrics: Option<S::Metrics>,
    tuning: Option<S::Tuning>,
) -> (S::Metrics, S::Tuning) {
    let (m, t) = S::tokens(&cx.theme().parts.pickers);
    let metrics = S::text_scaled(metrics.unwrap_or(m), cx.text_scale_factor());
    (metrics, tuning.unwrap_or(t))
}

/// Whether part `name` keeps its place while an open surface's content scrolls: the surface, its ring, and the boxes in
/// the page.
fn stays(over: &Over, name: &str) -> bool {
    name == over.surface || ["ring", "frame", "field-box"].contains(&name)
}

/// Makes the surface `(full, low).1` px high instead of its full height, its content scrolled `by` px and cut at its
/// edge. The surface's box and corner radius, device px.
fn lower(
    draws: &mut [Draw],
    over: &Over,
    (full, low): (f32, f32),
    by: f32,
    s: f32,
) -> Option<(Bounds<f32>, f32)> {
    let (surface, radius) = draws
        .iter()
        .find(|d| d.part.name == over.surface)
        .map(|d| (d.part.bounds, d.radius))?;
    // It grows from the closed widget's height to `low`, in step with the full one.
    let closed = over.closed.1 * s;
    let grown = (surface.size.height - closed) * (low - over.closed.1) / (full - over.closed.1);
    let less = surface.size.height - (closed + grown).round();
    let down = (by * s).round();
    for draw in draws.iter_mut().filter(|d| stays(over, d.part.name)) {
        draw.part.bounds.origin.y += down;
    }
    for draw in draws
        .iter_mut()
        .filter(|d| d.part.name == over.surface || d.part.name == "ring")
    {
        draw.part.bounds.size.height -= less;
    }
    let mut surface = surface;
    surface.origin.y += down;
    surface.size.height -= less;
    Some((surface, radius))
}

impl<S: Subject> RenderOnce for Picker<S> {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let (metrics, tuning) = resolved::<S>(cx, self.metrics, self.tuning);
        let state = self.state.clone();
        state.update(cx, |s, cx| {
            crate::slider::elastic::advance(
                &mut s.clock,
                &mut s.model,
                cx,
                |m, t| m.advance_to(t),
                |m| m.moving(),
            );
            s.model.set_tuning(tuning);
            s.model.fit(&metrics);
        });
        let (disabled, focus) = {
            let s = state.read(cx);
            (s.disabled, s.focus.clone())
        };
        let font = elastic_font(window, cx);
        let width = self.width;
        let full = S::size(&metrics, width);
        let over = {
            let measure = |text: &str, size: f32| measure_text(window, &font, text, size);
            state.read(cx).model.over(
                &metrics,
                &Frame {
                    origin: Point::default(),
                    width,
                    scale: window.scale_factor(),
                    ring: false,
                    measure: &measure,
                },
            )
        };
        let (w, h) = over.map_or(full, |o| o.closed);
        // The surface lies over the page from its first frame to its last; at rest the closed widget is in the page.
        let up = over.is_some_and(|o| o.open || o.shown > 0.);
        let open = over.is_some_and(|o| o.open);
        // The window less its margins: the surface is never higher, and its content scrolls in it.
        let margin = cx.theme().size.overlay_margin;
        let room = {
            let inner = Room::of(window, cx).inner;
            Bounds::from_corners(
                inner.origin + point(margin, margin),
                inner.bottom_right() - point(margin, margin),
            )
        };
        let low = match up {
            true => {
                let least = over.map_or(0., |o| o.closed.1);
                full.1.min(f32::from(room.size.height).max(least).floor())
            }
            false => full.1,
        };
        state.update(cx, |s, cx| {
            s.range = full.1 - low;
            if !up {
                s.scroll = Tween::rest(0.);
            }
            if s.popup.is_some() != open {
                s.popup = open.then(|| GlobalState::register_deferred_popover(cx));
            }
        });
        // From the widget's place in the page to the open surface's: the least move that keeps all of it in the window.
        let shift = move |at: Point<Pixels>| {
            if !up {
                return Point::default();
            }
            let end =
                |lo: Pixels, hi: Pixels, at: Pixels, len: f32| at.min(hi - px(len)).max(lo) - at;
            point(
                end(room.left(), room.right(), at.x, full.0),
                end(room.top(), room.bottom(), at.y, low),
            )
        };
        let nodes = state.read(cx).model.a11y(&metrics, width);
        let value = SharedString::from(state.read(cx).model.value_text());
        let on_parts = self.on_parts;
        let paint_state = state.clone();
        let key_state = state.clone();
        let ring_focus = focus.clone();
        let label = self.label.clone();
        div()
            .id(("picker", state.entity_id()))
            .track_focus(&focus.clone().tab_stop(!disabled))
            .role(S::ROLE)
            .aria_label(label)
            .aria_value(value)
            .aria_disabled(disabled)
            .when_some(over, |this, o| this.aria_expanded(o.open))
            .relative()
            .w(px(w))
            .h(px(h))
            .children(
                // Behind the canvas, so the pointer still reaches it: one accessible node per cell or heading.
                nodes.into_iter().enumerate().map(|(i, n)| {
                    let (x, y, nw, nh) = n.at;
                    div()
                        .id(("picker-node", i))
                        .absolute()
                        .left(px(x))
                        .top(px(y))
                        .w(px(nw))
                        .h(px(nh))
                        .role(n.role)
                        .aria_label(SharedString::from(n.label))
                        .aria_selected(n.selected)
                        .aria_disabled(n.disabled)
                }),
            )
            .on_key_down(move |event: &KeyDownEvent, _, cx| {
                if crate::slider::chorded(&event.keystroke.modifiers) {
                    return;
                }
                let shift = event.keystroke.modifiers.shift;
                let input = key_state
                    .read(cx)
                    .model
                    .key(event.keystroke.key.as_str(), shift);
                if let Some(input) = input.filter(|_| !key_state.read(cx).disabled) {
                    key_state.update(cx, |s, cx| {
                        s.input(input, cx);
                        s.follow_keys(&metrics, full.1, cx);
                    });
                    cx.stop_propagation();
                }
            })
            .child({
                let body = canvas(
                    move |bounds, window, _| {
                        let by = shift(bounds.origin);
                        let open = Bounds::new(bounds.origin + by, size(px(full.0), px(low)));
                        let hitbox = match over {
                            Some(o) if o.open => {
                                window.insert_hitbox(open, gpui::HitboxBehavior::BlockMouse)
                            }
                            _ => window.insert_hitbox(bounds, gpui::HitboxBehavior::Normal),
                        };
                        (hitbox, by)
                    },
                    move |bounds, (hitbox, by), window, cx| {
                        let s = window.scale_factor();
                        let measure_font = font.clone();
                        let text_system = window.text_system().clone();
                        let measure = move |text: &str, size: f32| {
                            let run = TextRun {
                                len: text.len(),
                                font: measure_font.clone(),
                                color: gpui::black(),
                                background_color: None,
                                underline: None,
                                strikethrough: None,
                            };
                            f32::from(
                                text_system
                                    .shape_line(text.to_string().into(), px(size), &[run], None)
                                    .width,
                            )
                        };
                        // Tell the model its laid-out size when it changed (as the switch's travel).
                        let resize = paint_state.read(cx).model.resize(&metrics, width);
                        if let Some(input) = resize {
                            paint_state.update(cx, |st, cx| st.input(input, cx));
                        }
                        // Focus reaches the model from the handle, so keyboard focus, a pick and a focus move away all count.
                        let on = ring_focus.is_focused(window);
                        if paint_state.read(cx).focused != on {
                            paint_state.update(cx, |st, cx| {
                                st.focused = on;
                                if let Some(input) = st.model.dismiss().filter(|_| !on) {
                                    st.input(input, cx);
                                }
                                if let Some(input) = st.model.focus(on) {
                                    st.input(input, cx);
                                }
                            });
                        }
                        let (model, disabled, scroll, range) = {
                            let st = paint_state.read(cx);
                            (st.model.clone(), st.disabled, st.scroll, st.range)
                        };
                        let shown = over.map_or(0., |o| o.shown);
                        // The content goes up by its scroll, and back down as the surface closes.
                        let at = scroll.at(model.time());
                        let up_by = (at * shown * s).round() / s;
                        let frame = Frame {
                            origin: bounds.origin + by * shown - point(px(0.), px(up_by)),
                            width,
                            scale: s,
                            ring: crate::part_draw::ring_visible(&ring_focus, window, cx),
                            measure: &measure,
                        };
                        let mut draws = model.draws(&metrics, &frame);
                        let cut = match over.filter(|_| up && range > 0.) {
                            Some(o) => lower(&mut draws, &o, (full.1, low), up_by, s),
                            None => None,
                        };
                        let logical = |b: &Bounds<f32>| {
                            Bounds::new(
                                point(px(b.origin.x / s), px(b.origin.y / s)),
                                size(px(b.size.width / s), px(b.size.height / s)),
                            )
                        };
                        for draw in draws.iter().filter(|d| d.part.opacity > 0.) {
                            if let Some(o) = over.filter(|o| up && o.surface == draw.part.name) {
                                let shadow: Vec<_> = (cx.theme().shadow.md.iter())
                                    .map(|b| gpui::BoxShadow {
                                        color: b.color.opacity(o.shown),
                                        ..*b
                                    })
                                    .collect();
                                let on = logical(&draw.part.bounds);
                                let (radii, shape) = (cx.theme().radius)
                                    .corners(gpui::Corners::all(px(draw.radius / s)), on.size);
                                window.paint_drop_shadows(on, radii, shape, &shadow);
                            }
                            let paint = |window: &mut Window, cx: &mut App| {
                                let b = logical(&draw.part.bounds);
                                window.with_element_opacity(
                                    Some(draw.part.opacity.min(1.)),
                                    |window| paint_draw(draw, &b, s, disabled, &font, window, cx),
                                )
                            };
                            // Content that is cut follows the surface's round corners.
                            let round = cut
                                .filter(|_| over.is_some_and(|o| !stays(&o, draw.part.name)))
                                .map(|(b, radius)| {
                                    let within = logical(&b);
                                    let (radii, shape) = (cx.theme().radius)
                                        .corners(gpui::Corners::all(px(radius / s)), within.size);
                                    ContentMask::rounded(within, radii, shape)
                                });
                            window.with_content_mask(round, |window| match &draw.clip {
                                Some(clip) => window.with_content_mask(
                                    Some(ContentMask::rect(logical(clip))),
                                    |window| paint(window, cx),
                                ),
                                None => paint(window, cx),
                            });
                        }
                        if let Some(hook) = &on_parts {
                            let parts: Vec<Part> = draws.iter().map(|d| d.part.clone()).collect();
                            hook(&parts, window, cx);
                        }
                        if (model.moving() || !scroll.done(model.time()))
                            && matches!(paint_state.read(cx).clock, Clock::Live(_))
                        {
                            window.request_animation_frame();
                        }
                        // An opening surface is pressed where it will be.
                        let origin = match open {
                            true => bounds.origin + by - point(px(0.), px(at)),
                            false => bounds.origin,
                        };
                        let rel = move |p: Point<Pixels>| {
                            (f32::from(p.x - origin.x), f32::from(p.y - origin.y))
                        };
                        // One pointer step into the model, the mouse's or a finger's: a press, then moves and the
                        // release while held.
                        let step = Rc::new(
                            move |st: &mut PickerState<S>,
                                  ptr: Ptr,
                                  cx: &mut Context<PickerState<S>>| {
                                if !matches!(ptr, Ptr::Down(..)) && !st.model.held() {
                                    return;
                                }
                                let frame = Frame {
                                    origin,
                                    width,
                                    scale: s,
                                    ring: false,
                                    measure: &measure,
                                };
                                for input in st.model.pointer(&metrics, &frame, ptr) {
                                    st.input(input, cx);
                                }
                            },
                        );
                        // Touch: a won finger drag feeds the mouse's down, moves and up.
                        if let Some(kind) = S::TOUCH_DRAG {
                            let touch_hit = hitbox.clone();
                            let touch_step = step.clone();
                            on_touch_pointer(
                                window,
                                &paint_state,
                                kind,
                                |st| &mut st.touch,
                                move |st, _, window| touch_hit.is_hovered(window) && !st.disabled,
                                move |st, pointer, window, cx| {
                                    let ptr = match pointer {
                                        TouchPointer::Down(at) => {
                                            window.focus(&st.focus, cx);
                                            let (x, y) = rel(at);
                                            Ptr::Down(x, y)
                                        }
                                        TouchPointer::Move(at) => {
                                            let (x, y) = rel(at);
                                            Ptr::Move(x, y)
                                        }
                                        TouchPointer::Up => Ptr::Up,
                                    };
                                    touch_step(st, ptr, cx);
                                },
                            );
                        }
                        if open {
                            let (out_state, inside) = (paint_state.clone(), hitbox.clone());
                            window.on_mouse_event(move |_: &MouseDownEvent, phase, window, cx| {
                                if phase.capture() && !inside.is_hovered(window) {
                                    out_state.update(cx, |st, cx| {
                                        if let Some(input) = st.model.dismiss() {
                                            st.input(input, cx);
                                        }
                                    });
                                }
                            });
                        }
                        if open && range > 0. {
                            note_vertical_scroll_room(
                                &hitbox,
                                move || (px(-at), px(range)),
                                window,
                            );
                            let (scroll_state, inside) = (paint_state.clone(), hitbox.clone());
                            window.on_mouse_event(move |event: &ScrollEvent, phase, window, cx| {
                                if phase.bubble() && inside.is_hovered(window) {
                                    let line = event.delta.pixel_delta(px(16.), inside.bounds.size);
                                    let goes = scroll_state.update(cx, |st, cx| {
                                        let at = st.scroll.at(st.model.time());
                                        st.scroll_to(at - f32::from(line.y), cx)
                                    });
                                    if goes {
                                        cx.stop_propagation();
                                    }
                                }
                            });
                        }
                        let press_state = paint_state.clone();
                        let press_step = step.clone();
                        window.on_mouse_event(move |event: &MouseDownEvent, phase, window, cx| {
                            if phase.bubble()
                                && event.button == MouseButton::Left
                                && hitbox.is_hovered(window)
                                && !press_state.read(cx).disabled
                            {
                                let (x, y) = rel(event.position);
                                press_state.update(cx, |st, cx| {
                                    if st.touch.press(window) {
                                        window.focus(&st.focus, cx);
                                        press_step(st, Ptr::Down(x, y), cx);
                                    }
                                });
                            }
                        });
                        if model.held() {
                            let move_state = paint_state.clone();
                            let move_step = step.clone();
                            window.on_mouse_event(
                                move |event: &MouseMoveEvent, phase, window, cx| {
                                    if phase.bubble() {
                                        let (x, y) = rel(event.position);
                                        move_state.update(cx, |st, cx| {
                                            if st.touch.is_own(window) {
                                                move_step(st, Ptr::Move(x, y), cx);
                                            }
                                        });
                                    }
                                },
                            );
                        }
                        // Every frame: a touch tap's up comes in the same frame as its down.
                        let up_state = paint_state.clone();
                        window.on_mouse_event(move |event: &MouseUpEvent, phase, window, cx| {
                            if phase.bubble() && event.button == MouseButton::Left {
                                up_state.update(cx, |st, cx| {
                                    if st.touch.release(window) {
                                        step(st, Ptr::Up, cx);
                                    }
                                });
                            }
                        });
                    },
                )
                .size_full();
                match up {
                    true => gpui::deferred(body)
                        .with_priority(crate::POPUP_PRIORITY)
                        .into_any_element(),
                    false => body.into_any_element(),
                }
            })
    }
}

/// Paints one part. Look → how it is drawn; a new [`Look`] adds a row.
fn paint_draw(
    draw: &Draw,
    b: &Bounds<Pixels>,
    s: f32,
    disabled: bool,
    font: &gpui::Font,
    window: &mut Window,
    cx: &mut App,
) {
    let radius = px(draw.radius / s);
    let none = px(0.);
    let corners = match draw.round {
        Round::All => gpui::Corners::all(radius),
        Round::Left => gpui::Corners {
            top_left: radius,
            bottom_left: radius,
            top_right: none,
            bottom_right: none,
        },
        Round::Right => gpui::Corners {
            top_left: none,
            bottom_left: none,
            top_right: radius,
            bottom_right: radius,
        },
    };
    match &draw.look {
        Look::Bare => {}
        Look::Fill(c) => {
            let fill = gpui::fill(*b, c.of(cx, disabled)).corner_radii(corners);
            let fill = match c {
                Colour::Role(Role::Field) | Colour::Mix(Role::Field, Role::Background, _) => {
                    edged(fill, cx)
                }
                _ => fill,
            };
            window.paint_quad(cx.theme().radius.shaped(fill))
        }
        Look::Ring(c, width) => window.paint_quad(cx.theme().radius.shaped(gpui::quad(
            *b,
            gpui::Corners::all(radius),
            gpui::transparent_black(),
            gpui::Edges::all(px(width / s)),
            c.of(cx, disabled),
            gpui::BorderStyle::Solid,
        ))),
        Look::Gradient { angle, from, to } => window.paint_quad(
            cx.theme().radius.shaped(
                gpui::fill(
                    *b,
                    gpui::linear_gradient(
                        *angle,
                        gpui::linear_color_stop(*from, 0.),
                        gpui::linear_color_stop(*to, 1.),
                    ),
                )
                .corner_radii(corners),
            ),
        ),
        Look::Text {
            text,
            size: font_size,
            colour,
            centred,
        } => {
            if text.is_empty() {
                return;
            }
            let run = TextRun {
                len: text.len(),
                font: font.clone(),
                color: colour.of(cx, disabled),
                background_color: None,
                underline: None,
                strikethrough: None,
            };
            let line = window.text_system().shape_line(
                SharedString::from(text.clone()),
                px(*font_size),
                &[run],
                None,
            );
            let x = if *centred {
                b.origin.x + (b.size.width - line.width) / 2.
            } else {
                b.origin.x
            };
            let origin = point(x, b.origin.y);
            if let Err(error) = line.paint(origin, b.size.height, TextAlign::Left, None, window, cx)
            {
                log::warn!("picker: {error}");
            }
        }
        Look::Icon(name, c) => {
            let Some(data) = parallax_icons::lookup(name) else {
                return;
            };
            let paths: Vec<_> = data
                .paths
                .iter()
                .filter_map(|d| parallax_icons::parse_path(d).ok())
                .collect();
            let mut style = cx
                .try_global::<parallax_icons::IconTheme>()
                .map(|t| t.style)
                .unwrap_or_default();
            // The 24 keyline box, centred in the part's box: the icon never moves with the part's phase.
            style.size = px(parallax_icons::GRID);
            parallax_icons::paint_paths(&paths, *b, &style, c.of(cx, disabled), window);
        }
        Look::Line(c, width, from, to) => {
            let mut path = gpui::PathBuilder::stroke(px(width / s));
            path.move_to(point(px(from.0 / s), px(from.1 / s)));
            path.line_to(point(px(to.0 / s), px(to.1 / s)));
            if let Ok(path) = path.build() {
                window.paint_path(path, c.of(cx, disabled));
            }
        }
    }
}

pub use crate::surface::best_on;
