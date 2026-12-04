// The volume slider's feel is ported from the owner's design (widgets.tsx `ElasticSlider`, ultra.css `.ur-slider*`):
// the knob follows the finger while held, rubber-bands past both ends, stretches with speed and springs home on
// release; the value bubble shows while held and the value text hides. Same names and constants where kept.
// Changed ("calmer", owner, 2026-12-04): stretch up to 12% instead of 55%, damping raised so the settle is short,
// a small squash on release, a press that jumps the knob does not count as speed, and the stretch is symmetric about
// the fill's end (the original's 70%/30% transform origin would move the thumb off it). Added: the bubble follows a
// beat later (Overlap), a fixed-step clock so any time can be replayed, and every part snapped to device pixels.

//! The elastic slider: one value, horizontal, the owner's design made calmer. Its motion is a pure model
//! ([`ElasticModel`]) advanced by an explicit clock, so a harness can replay recorded input at any time, and its
//! geometry is a pure function ([`elastic_parts`]) of that model, in the device pixels it is drawn on.

use gpui::{
    App, Bounds, Context, Entity, EventEmitter, FocusHandle, Hsla, InteractiveElement as _,
    IntoElement, KeyDownEvent, MouseButton, MouseDownEvent, MouseMoveEvent, MouseUpEvent,
    ParentElement as _, Pixels, Point, RenderOnce, Role, SharedString,
    StatefulInteractiveElement as _, Styled as _, TextAlign, TextRun, Window, canvas, div, point,
    px, size,
};
use parallax_motion::touch_physics::{SpringState, band_clamp, spring_step};

use super::{SliderEvent, SliderValue};
use crate::ActiveTheme as _;

/// The fixed physics step: 0.25 ms, so a quarter of a 240 Hz frame is still a whole number of steps.
pub const STEP: f64 = 1. / 4000.;

/// The feel's numbers. Defaults are the calmer feel; the harness tunes them live.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ElasticTuning {
    /// Most the knob stretches with speed (the original's 0.55).
    pub stretch_max: f32,
    /// Speed (px/s) per unit of stretch (the original's 1500).
    pub stretch_speed: f32,
    /// Rubber band asymptote past either end, px (the original's 26).
    pub band: f32,
    /// The knob's spring home after release: stiffness, damping (the original's 300, 15).
    pub settle: (f32, f32),
    /// The stretch spring (the original's 700, 24).
    pub stretch_spring: (f32, f32),
    /// Velocity kicked into the stretch on release, per second: the small squash.
    pub release_squash: f32,
    /// The bubble's follow spring: it settles a beat after the knob (Overlap).
    pub detail: (f32, f32),
    /// Most the bubble trails the knob, px: a beat behind, never detached.
    pub detail_lag: f32,
    /// The bubble's show and hide spring.
    pub fade: (f32, f32),
}

impl ElasticTuning {
    /// The calmer feel the owner chose.
    pub const CALM: Self = Self {
        stretch_max: 0.12,
        stretch_speed: 1500.,
        band: 26.,
        settle: (300., 26.),
        stretch_spring: (700., 36.),
        release_squash: 2.,
        detail: (420., 41.),
        detail_lag: 12.,
        fade: (500., 45.),
    };
}

/// Sizes, logical px, from the owner's design (ultra.css): a 14 px label row, a 44 px pointer area, a 6 px track, a
/// 24 px thumb with a 5 px ring of the stage colour, a 36 × 22 bubble that sits 2 px into the area.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ElasticMetrics {
    /// Label row height.
    pub label_row: f32,
    /// Gap under the label row.
    pub gap: f32,
    /// Pointer area height; the track runs along its centre line.
    pub area: f32,
    /// Track thickness.
    pub track: f32,
    /// Thumb diameter at rest.
    pub thumb: f32,
    /// Ring around the thumb, in the stage colour.
    pub ring: f32,
    /// Bubble width and height.
    pub bubble: (f32, f32),
    /// How far the bubble rises as it shows.
    pub bubble_rise: f32,
    /// Label and value font size.
    pub font: f32,
    /// Bubble font size.
    pub bubble_font: f32,
}

impl ElasticMetrics {
    /// The owner's design.
    pub const DESIGN: Self = Self {
        label_row: 20.,
        gap: 6.,
        area: 44.,
        track: 6.,
        thumb: 24.,
        ring: 5.,
        bubble: (36., 22.),
        bubble_rise: 4.,
        font: 14.,
        bubble_font: 12.,
    };

    /// The widget's height.
    pub fn height(&self) -> f32 {
        self.label_row + self.gap + self.area
    }
}

/// Who moves the knob: the finger while held, else its spring toward a resting fraction of the track.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Hold {
    /// A pointer holds the knob at `raw` px along the track (unclamped).
    Held {
        /// Pointer position along the track, px.
        raw: f32,
    },
    /// The knob springs toward `target`, a fraction of the track.
    Free {
        /// Resting fraction, 0..=1.
        target: f32,
    },
}

/// One input to the model.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Input {
    /// A pointer pressed at `raw` px along the track.
    Press(f32),
    /// The held pointer moved to `raw` px along the track.
    Move(f32),
    /// The pointer let go.
    Release,
    /// Keys or the app set the resting fraction.
    Jump(f32),
    /// The track's width became this many px.
    Width(f32),
}

/// An input at a time on the model's clock, seconds.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Timed {
    /// When, seconds.
    pub t: f64,
    /// What.
    pub input: Input,
}

/// The slider's motion: springs advanced in fixed steps up to a clock time. Clone it to replay from a point.
#[derive(Clone, Debug, PartialEq)]
pub struct ElasticModel {
    /// The feel.
    pub tuning: ElasticTuning,
    /// Track width, px.
    pub width: f32,
    /// The clock time the model has reached, seconds.
    pub time: f64,
    /// Who moves the knob.
    pub hold: Hold,
    /// The knob along the track, px.
    pub x: SpringState,
    /// The knob's stretch (1 = round).
    pub stretch: SpringState,
    /// The bubble along the track, px.
    pub bubble: SpringState,
    /// The bubble's presence, 0..=1.
    pub shown: SpringState,
    /// Filtered knob speed, px/s.
    pub velocity: f32,
}

impl ElasticModel {
    /// At rest at `fraction`, at time `t`.
    pub fn new(fraction: f32, t: f64) -> Self {
        let at_rest = |x| SpringState { x, v: 0. };
        Self {
            tuning: ElasticTuning::CALM,
            width: 0.,
            time: t,
            hold: Hold::Free { target: fraction },
            x: at_rest(0.),
            stretch: at_rest(1.),
            bubble: at_rest(0.),
            shown: at_rest(0.),
            velocity: 0.,
        }
    }

    /// The fraction the value reads: the knob while held, else where it rests.
    pub fn fraction(&self) -> f32 {
        match self.hold {
            Hold::Held { .. } if self.width > 0. => (self.x.x / self.width).clamp(0., 1.),
            Hold::Held { .. } => 0.,
            Hold::Free { target } => target,
        }
    }

    /// Whether anything still moves.
    pub fn moving(&self) -> bool {
        let rest = |s: &SpringState, at: f32| s.v == 0. && s.x == at;
        let home = match self.hold {
            Hold::Held { .. } => return true,
            Hold::Free { target } => target * self.width,
        };
        !(rest(&self.x, home)
            && rest(&self.stretch, 1.)
            && rest(&self.bubble, self.x.x)
            && rest(&self.shown, 0.)
            && self.velocity == 0.)
    }

    /// Steps the springs up to `t` (whole steps; the rest waits for the next call).
    pub fn advance_to(&mut self, t: f64) {
        while self.time + STEP <= t + 1e-9 {
            self.step(STEP as f32);
            self.time += STEP;
        }
    }

    /// Advances to `timed.t`, then applies its input.
    pub fn apply(&mut self, timed: Timed) {
        self.advance_to(timed.t);
        match timed.input {
            Input::Press(raw) => {
                self.hold = Hold::Held { raw };
                // A press away from the knob jumps it to the finger: that jump is not speed.
                self.x = SpringState {
                    x: band_clamp(raw, 0., self.width, self.tuning.band),
                    v: 0.,
                };
            }
            Input::Move(raw) => {
                if let Hold::Held { .. } = self.hold {
                    self.hold = Hold::Held { raw };
                }
            }
            Input::Release => {
                if let Hold::Held { .. } = self.hold {
                    self.hold = Hold::Free {
                        target: self.fraction(),
                    };
                    self.stretch.v -= self.tuning.release_squash;
                }
            }
            Input::Jump(fraction) => {
                self.hold = Hold::Free {
                    target: fraction.clamp(0., 1.),
                };
            }
            Input::Width(width) => {
                // As the original's ResizeObserver: the knob lands on its value at the new width, without motion.
                self.width = width;
                self.x = SpringState {
                    x: self.fraction() * width,
                    v: 0.,
                };
                self.bubble = self.x;
            }
        }
    }

    /// The original's frame loop body, frame-rate independent: one fixed step of `dt` seconds.
    fn step(&mut self, dt: f32) {
        let tuning = self.tuning;
        let before = self.x.x;
        let held = match self.hold {
            Hold::Held { raw } => {
                self.x = SpringState {
                    x: band_clamp(raw, 0., self.width, tuning.band),
                    v: 0.,
                };
                true
            }
            Hold::Free { target } => {
                let (k, c) = tuning.settle;
                spring_step(&mut self.x, target * self.width, k, c, dt);
                false
            }
        };
        // The original filters per 60 Hz frame: vel = vel·0.6 + inst·0.4. The same filter for any step length.
        let inst = (self.x.x - before) / dt;
        let keep = 0.6f32.powf(dt * 60.);
        self.velocity = self.velocity * keep + inst * (1. - keep);
        if self.velocity.abs() < 0.5 && !held {
            self.velocity = 0.;
        }
        let stretch = 1. + (self.velocity.abs() / tuning.stretch_speed).min(tuning.stretch_max);
        let (k, c) = tuning.stretch_spring;
        spring_step(&mut self.stretch, stretch, k, c, dt);
        let (k, c) = tuning.detail;
        spring_step(&mut self.bubble, self.x.x, k, c, dt);
        let lag = tuning.detail_lag;
        self.bubble.x = self.bubble.x.clamp(self.x.x - lag, self.x.x + lag);
        let (k, c) = tuning.fade;
        spring_step(&mut self.shown, if held { 1. } else { 0. }, k, c, dt);
    }
}

/// A drawn part, in device pixels, exactly as GPUI rasterizes it.
#[derive(Clone, Debug, PartialEq)]
pub struct Part {
    /// Its name: `rail`, `fill`, `ring`, `thumb`, `bubble`, `bubble-text`, `label`, `value`.
    pub name: &'static str,
    /// Bounds, device px.
    pub bounds: Bounds<f32>,
    /// Opacity it is drawn with (0 = not drawn).
    pub opacity: f32,
}

/// What [`elastic_parts`] needs besides the model.
#[derive(Clone, Copy)]
pub struct Frame<'a> {
    /// The widget's top-left, logical px.
    pub origin: Point<Pixels>,
    /// The widget's width, logical px.
    pub width: f32,
    /// Device pixels per logical pixel.
    pub scale: f32,
    /// Sizes.
    pub metrics: ElasticMetrics,
    /// The label (empty for none).
    pub label: &'a str,
    /// The value as shown (value text and bubble).
    pub value: &'a str,
    /// A text's width in logical px at a font size: the window's text system.
    pub measure: &'a dyn Fn(&str, f32) -> f32,
}

/// Rounds to whole device pixels as the slider places its parts.
fn dev(v: f32) -> f32 {
    v.round()
}

/// Rounds to an even number of device pixels, so a part centred on a whole pixel keeps both edges whole.
fn even(v: f32) -> f32 {
    (v / 2.).round() * 2.
}

fn rect(left: f32, top: f32, w: f32, h: f32) -> Bounds<f32> {
    Bounds::new(point(left, top), size(w, h))
}

/// The slider's parts for `model`, in drawing order. Every edge is a whole device pixel and every centred part has
/// an even size about a whole-pixel centre, so GPUI's edge snapping draws exactly these rectangles.
pub fn elastic_parts(model: &ElasticModel, frame: &Frame) -> Vec<Part> {
    let s = frame.scale;
    let m = frame.metrics;
    let (ox, oy) = (
        dev(f32::from(frame.origin.x) * s),
        dev(f32::from(frame.origin.y) * s),
    );
    let w = dev(frame.width * s);
    let row = dev(m.label_row * s);
    let area_top = oy + row + dev(m.gap * s);
    let cy = area_top + dev(m.area * s / 2.);
    let track = even(m.track * s);
    let x = dev(model.x.x * s);
    let sx = model.stretch.x;
    let (tw, th) = (even(m.thumb * s * sx), even(m.thumb * s / sx.sqrt()));
    let ring = dev(m.ring * s);
    let (bw, bh) = (even(m.bubble.0 * s), dev(m.bubble.1 * s));
    let bx = ox + dev(model.bubble.x.clamp(0., frame.width) * s);
    let shown = model.shown.x.clamp(0., 1.);
    let b_bottom = area_top + dev(2. * s) + dev((1. - shown) * m.bubble_rise * s);
    let measure = |text: &str, font: f32| (frame.measure)(text, font) * s;
    let (label_w, value_w, bubble_text_w) = (
        measure(frame.label, m.font),
        measure(frame.value, m.font),
        measure(frame.value, m.bubble_font),
    );
    let centred = |cx: f32, width: f32| cx - dev(width / 2.);
    let mut parts = vec![
        Part {
            name: "label",
            bounds: rect(ox, oy, dev(label_w), row),
            opacity: if frame.label.is_empty() { 0. } else { 1. },
        },
        Part {
            name: "value",
            bounds: rect(ox + w - dev(value_w), oy, dev(value_w), row),
            opacity: 1. - shown,
        },
        Part {
            name: "rail",
            bounds: rect(ox + x.min(0.), cy - track / 2., x.max(w) - x.min(0.), track),
            opacity: 1.,
        },
        Part {
            name: "fill",
            bounds: rect(ox, cy - track / 2., x.max(0.), track),
            opacity: if x > 0. { 1. } else { 0. },
        },
        Part {
            name: "ring",
            bounds: rect(
                ox + x - tw / 2. - ring,
                cy - th / 2. - ring,
                tw + 2. * ring,
                th + 2. * ring,
            ),
            opacity: 1.,
        },
        Part {
            name: "thumb",
            bounds: rect(ox + x - tw / 2., cy - th / 2., tw, th),
            opacity: 1.,
        },
        Part {
            name: "bubble",
            bounds: rect(bx - bw / 2., b_bottom - bh, bw, bh),
            opacity: shown,
        },
        Part {
            name: "bubble-text",
            bounds: rect(
                centred(bx, bubble_text_w),
                b_bottom - bh,
                dev(bubble_text_w),
                bh,
            ),
            opacity: shown,
        },
    ];
    parts.retain(|part| part.bounds.size.width >= 0.);
    parts
}

/// The elastic slider's state: value range and step, the motion model and its clock.
pub struct ElasticSliderState {
    min: f32,
    max: f32,
    step: f32,
    /// The motion.
    pub model: ElasticModel,
    /// Where time comes from.
    pub clock: Clock,
    /// Every input since recording began, when recording.
    pub journal: Option<Vec<Timed>>,
    focus: FocusHandle,
    last: f32,
}

/// The model's clock.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Clock {
    /// Seconds since the app's epoch, read from the system clock every frame.
    Live(web_time::Instant),
    /// A time a harness sets; nothing advances on its own.
    Virtual(f64),
}

impl Clock {
    /// The time now, seconds.
    pub fn now(&self) -> f64 {
        match self {
            Clock::Live(epoch) => epoch.elapsed().as_secs_f64(),
            Clock::Virtual(t) => *t,
        }
    }
}

impl EventEmitter<SliderEvent> for ElasticSliderState {}

impl ElasticSliderState {
    /// 0..=100 in steps of 1, at `value`, on the live clock.
    pub fn new(value: f32, cx: &mut Context<Self>) -> Self {
        let clock = Clock::Live(web_time::Instant::now());
        Self {
            min: 0.,
            max: 100.,
            step: 1.,
            model: ElasticModel::new(value / 100., clock.now()),
            clock,
            journal: None,
            focus: cx.focus_handle(),
            last: value,
        }
    }

    /// The value: the knob's while held, else where it rests, on the step grid.
    pub fn value(&self) -> f32 {
        self.value_of(&self.model)
    }

    /// The value `model` shows (a replayed model, for a harness).
    pub fn value_of(&self, model: &ElasticModel) -> f32 {
        let raw = self.min + model.fraction() * (self.max - self.min);
        super::snap_to_step(raw, self.min, self.max, self.step)
    }

    /// Applies `input` now: records it, advances the model, emits the value events.
    pub fn input(&mut self, input: Input, cx: &mut Context<Self>) {
        let timed = Timed {
            t: self.clock.now(),
            input,
        };
        if let Some(journal) = &mut self.journal {
            journal.push(timed);
        }
        self.model.apply(timed);
        if let Input::Release = input {
            // The knob rests on the step grid, as the original rounds to whole percent on release.
            let fraction = (self.value() - self.min) / (self.max - self.min);
            self.model.hold = Hold::Free { target: fraction };
        }
        let value = self.value();
        let event = match input {
            Input::Press(_) => Some(SliderEvent::Start(SliderValue::Single(value))),
            Input::Release | Input::Jump(_) => {
                Some(SliderEvent::Release(SliderValue::Single(value)))
            }
            Input::Move(_) | Input::Width(_) => None,
        };
        if let Some(event) = event {
            cx.emit(event);
        }
        if value != self.last {
            self.last = value;
            cx.emit(SliderEvent::Change(SliderValue::Single(value)));
        }
        cx.notify();
    }

    fn key(&mut self, event: &KeyDownEvent, cx: &mut Context<Self>) {
        let step = if event.keystroke.modifiers.shift {
            10.
        } else {
            self.step
        };
        let value = self.value();
        // The original's key map: arrows step, shift ×10, page ±10, home and end.
        let target = match event.keystroke.key.as_str() {
            "left" | "down" => value - step,
            "right" | "up" => value + step,
            "pagedown" => value - 10.,
            "pageup" => value + 10.,
            "home" => self.min,
            "end" => self.max,
            _ => return,
        };
        let target = target.clamp(self.min, self.max);
        self.input(Input::Jump((target - self.min) / (self.max - self.min)), cx);
    }
}

/// The font the slider's text is drawn in: the window's text style in the theme's family.
pub fn elastic_font(window: &Window, cx: &App) -> gpui::Font {
    let mut font = window.text_style().font();
    if let Some(family) = cx.theme().text.font_family.clone() {
        font.family = family;
    }
    font
}

/// The parts hook: called each paint with the drawn parts (debug harnesses).
type PartsHook = Box<dyn Fn(&[Part], &mut Window, &mut App)>;

/// The elastic slider element.
#[derive(IntoElement)]
pub struct ElasticSlider {
    state: Entity<ElasticSliderState>,
    label: SharedString,
    width: f32,
    on_parts: Option<PartsHook>,
}

impl ElasticSlider {
    /// A slider over `state`, 300 px wide, labelled "Volume" as the owner's design.
    pub fn new(state: &Entity<ElasticSliderState>) -> Self {
        Self {
            state: state.clone(),
            label: "Volume".into(),
            width: 300.,
            on_parts: None,
        }
    }

    /// The label above the track; empty for none.
    pub fn label(mut self, label: impl Into<SharedString>) -> Self {
        self.label = label.into();
        self
    }

    /// The width, logical px.
    pub fn width(mut self, width: f32) -> Self {
        self.width = width;
        self
    }

    /// Debug hook: `hook` gets every drawn part each paint, in device px.
    pub fn on_parts(mut self, hook: impl Fn(&[Part], &mut Window, &mut App) + 'static) -> Self {
        self.on_parts = Some(Box::new(hook));
        self
    }
}

/// Colours per part, from the neutral theme's roles.
struct Paints {
    rail: Hsla,
    fill: Hsla,
    ring: Hsla,
    bubble: Hsla,
    bubble_text: Hsla,
    label: Hsla,
    value: Hsla,
}

impl RenderOnce for ElasticSlider {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let metrics = ElasticMetrics::DESIGN;
        let colors = cx.theme().colors;
        let paints = Paints {
            rail: colors.secondary,
            fill: colors.primary,
            ring: colors.surface,
            bubble: colors.foreground,
            bubble_text: colors.background,
            label: colors.muted_foreground,
            value: colors.foreground,
        };
        let state = self.state.clone();
        // The clock advances the model before anything is measured, so every part reads the same instant.
        state.update(cx, |s, _| {
            let now = s.clock.now();
            s.model.advance_to(now);
        });
        let (model, value, focus) = {
            let s = state.read(cx);
            (s.model.clone(), s.value(), s.focus.clone())
        };
        let font = elastic_font(window, cx);
        let label = self.label.clone();
        let width = self.width;
        let on_parts = self.on_parts;
        let held = matches!(model.hold, Hold::Held { .. });
        let paint_state = state.clone();
        let key_state = state.clone();
        div()
            .id(("elastic-slider", state.entity_id()))
            .track_focus(&focus)
            .role(Role::Slider)
            .aria_label(label.clone())
            .w(px(width))
            .h(px(metrics.height()))
            .on_key_down(move |event, _, cx| key_state.update(cx, |s, cx| s.key(event, cx)))
            .child(
                canvas(
                    move |bounds, window, _| {
                        let area = Bounds::new(
                            point(
                                bounds.origin.x,
                                bounds.origin.y + px(metrics.label_row + metrics.gap),
                            ),
                            size(bounds.size.width, px(metrics.area)),
                        );
                        window.insert_hitbox(area, gpui::HitboxBehavior::Normal)
                    },
                    move |bounds, hitbox, window, cx| {
                        let s = window.scale_factor();
                        let shape =
                            |text: SharedString, size: f32, color: Hsla, window: &mut Window| {
                                let run = TextRun {
                                    len: text.len(),
                                    font: font.clone(),
                                    color,
                                    background_color: None,
                                    underline: None,
                                    strikethrough: None,
                                };
                                window
                                    .text_system()
                                    .shape_line(text, px(size), &[run], None)
                            };
                        let value_text: SharedString = format!("{value}").into();
                        let label_line = shape(label.clone(), metrics.font, paints.label, window);
                        let value_line =
                            shape(value_text.clone(), metrics.font, paints.value, window);
                        let bubble_line =
                            shape(value_text, metrics.bubble_font, paints.bubble_text, window);
                        let track_px = f32::from(bounds.size.width);
                        if model.width != track_px {
                            paint_state.update(cx, |s, cx| s.input(Input::Width(track_px), cx));
                        }
                        let widths = [
                            (label.to_string(), metrics.font, f32::from(label_line.width)),
                            (value.to_string(), metrics.font, f32::from(value_line.width)),
                            (
                                value.to_string(),
                                metrics.bubble_font,
                                f32::from(bubble_line.width),
                            ),
                        ];
                        let measure = |text: &str, font: f32| {
                            widths
                                .iter()
                                .find(|(t, f, _)| t == text && *f == font)
                                .map_or(0., |(_, _, w)| *w)
                        };
                        let value_string = value.to_string();
                        let frame = Frame {
                            origin: bounds.origin,
                            width: track_px,
                            scale: s,
                            metrics,
                            label: &label,
                            value: &value_string,
                            measure: &measure,
                        };
                        let model = paint_state.read(cx).model.clone();
                        let parts = elastic_parts(&model, &frame);
                        let logical = |b: &Bounds<f32>| {
                            Bounds::new(
                                point(px(b.origin.x / s), px(b.origin.y / s)),
                                size(px(b.size.width / s), px(b.size.height / s)),
                            )
                        };
                        for part in &parts {
                            if part.opacity <= 0. {
                                continue;
                            }
                            let b = logical(&part.bounds);
                            let radius =
                                px(part.bounds.size.height.min(part.bounds.size.width) / 2. / s);
                            let quad = |color: Hsla, radius: Pixels| {
                                gpui::fill(b, color.opacity(part.opacity))
                                    .corner_radii(gpui::Corners::all(radius))
                            };
                            let line_h = b.size.height;
                            let text = |line: &gpui::ShapedLine,
                                        window: &mut Window,
                                        cx: &mut App| {
                                window.with_element_opacity(Some(part.opacity), |window| {
                                    line.paint(b.origin, line_h, TextAlign::Left, None, window, cx)
                                })
                            };
                            // Part → how it is drawn. A new part adds a row.
                            let painted = match part.name {
                                "rail" => Ok(window.paint_quad(quad(paints.rail, radius))),
                                "fill" => Ok(window.paint_quad(quad(paints.fill, radius))),
                                "ring" => Ok(window.paint_quad(quad(paints.ring, radius))),
                                "thumb" => Ok(window.paint_quad(quad(paints.fill, radius))),
                                "bubble" => Ok(window.paint_quad(quad(paints.bubble, px(8.)))),
                                "bubble-text" => text(&bubble_line, window, cx),
                                "label" => text(&label_line, window, cx),
                                "value" => text(&value_line, window, cx),
                                _ => Ok(()),
                            };
                            if let Err(error) = painted {
                                log::warn!("elastic slider: {error}");
                            }
                        }
                        if let Some(hook) = &on_parts {
                            hook(&parts, window, cx);
                        }
                        if model.moving() && matches!(paint_state.read(cx).clock, Clock::Live(_)) {
                            window.request_animation_frame();
                        }
                        // Pointer: a press in the pointer area holds the knob; moves and the release go anywhere.
                        let along =
                            move |position: Point<Pixels>| f32::from(position.x - bounds.origin.x);
                        let press_state = paint_state.clone();
                        window.on_mouse_event(move |event: &MouseDownEvent, phase, window, cx| {
                            if phase.bubble()
                                && event.button == MouseButton::Left
                                && hitbox.is_hovered(window)
                            {
                                press_state.update(cx, |s, cx| {
                                    window.focus(&s.focus, cx);
                                    s.input(Input::Press(along(event.position)), cx)
                                });
                            }
                        });
                        if held {
                            let move_state = paint_state.clone();
                            window.on_mouse_event(move |event: &MouseMoveEvent, phase, _, cx| {
                                if phase.bubble() {
                                    move_state.update(cx, |s, cx| {
                                        s.input(Input::Move(along(event.position)), cx)
                                    });
                                }
                            });
                            let up_state = paint_state.clone();
                            window.on_mouse_event(move |event: &MouseUpEvent, phase, _, cx| {
                                if phase.bubble() && event.button == MouseButton::Left {
                                    up_state.update(cx, |s, cx| s.input(Input::Release, cx));
                                }
                            });
                        }
                    },
                )
                .size_full(),
            )
    }
}
