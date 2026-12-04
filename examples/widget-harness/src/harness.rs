//! The harness window: blueprint canvas, the widget on its stage, owner marks, rulers and guides, bounds overlay,
//! loupe, the motion timeline and the alignment report. One view; the twin (twin.rs) renders the same view offscreen
//! for pixels (loupe, shot.png).

use std::rc::Rc;

use parallax::gpui::{
    App, Bounds, ClickEvent, Context, Entity, FocusHandle, Hsla, KeyDownEvent, MouseButton,
    MouseDownEvent, MouseMoveEvent, MouseUpEvent, PathBuilder, Pixels, Point, Render, SharedString,
    TextAlign, TextRun, Window, canvas, div, hsla, point, prelude::*, px, rgb, rgba, size,
};
use parallax::widgets::slider::elastic::{
    self as slider_elastic, Clock, ElasticMetrics, ElasticSlider, ElasticSliderState,
    ElasticTuning, Frame, Hold, Part, Rule, Timed, elastic_font, elastic_parts, measure,
};
use parallax::widgets::switch::elastic::{
    self as switch_elastic, ElasticSwitch, ElasticSwitchState, SwitchMetrics, SwitchModel,
    SwitchTuning,
};
use parallax::widgets::{ActiveTheme as _, Appearance, Theme};

use crate::notes::{self, Canvas, Guide, Mark, Pt};
use crate::subject::{Act, Model};
use crate::timeline::{self, Recording, Report};
use crate::twin::Twin;

pub const RULER: f32 = 20.;
pub const SIDE: f32 = 320.;
pub const BOTTOM: f32 = 250.;
const WIDGET_W: f32 = 300.;
/// The stage's margin around the widget.
const MARGIN: (f32, f32) = (120., 100.);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tool {
    Interact,
    Measure,
    Line,
    Rect,
    Circle,
    Arrow,
    Free,
    Text,
}

/// Tool → key and name. Add a row for a new tool.
const TOOLS: [(Tool, &str, &str); 8] = [
    (Tool::Interact, "v", "Interact"),
    (Tool::Measure, "m", "Measure / guides"),
    (Tool::Line, "l", "Line"),
    (Tool::Rect, "r", "Rectangle"),
    (Tool::Circle, "o", "Circle"),
    (Tool::Arrow, "a", "Arrow"),
    (Tool::Free, "f", "Freehand"),
    (Tool::Text, "t", "Text comment"),
];

/// What a held pointer is doing on the harness itself.
#[derive(Clone, Debug, PartialEq)]
pub enum Drag {
    None,
    Mark(Mark),
    Guide(usize),
    Scrub,
}

#[derive(Clone, Copy, Debug)]
pub struct Play {
    pub wall: web_time::Instant,
    pub from: f64,
}

#[derive(Clone, Debug)]
pub enum Mode {
    Live,
    Recording {
        start: Model,
        frames: Vec<f64>,
    },
    Replay {
        rec: Rc<Recording>,
        t: f64,
        play: Option<Play>,
    },
}

/// Overlay switches, each its own key.
#[derive(Clone, Copy, Debug)]
pub struct Show {
    pub bounds: bool,
    pub centre: bool,
    pub loupe: bool,
    pub onion: bool,
    /// The geometry table for every part, not just the hovered one (J).
    pub justify: bool,
}

/// Everything the view draws from: cloned into the twin for a shot.
#[derive(Clone)]
pub struct Data {
    pub dark: bool,
    pub tool: Tool,
    pub canvas: Canvas,
    pub drag: Drag,
    pub typing: Option<(Pt, String)>,
    pub show: Show,
    pub cursor: Option<Point<Pixels>>,
    pub tuning: ElasticTuning,
    pub switch_tuning: SwitchTuning,
    pub speed: f64,
    pub mode: Mode,
    pub report: Option<Rc<Report>>,
    pub reports: Vec<Rc<Report>>,
    pub samples: Rc<Vec<Sample>>,
    pub status: String,
}

/// One quarter-frame sample for the graphs, device px.
#[derive(Clone, Copy, Debug)]
pub struct Sample {
    pub t: f64,
    pub thumb_x: f32,
    pub thumb_w: f32,
    pub thumb_h: f32,
    pub bubble_x: f32,
    pub velocity: f32,
}

/// Which page the harness shows. Add a variant per widget page, with its key and picker button.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Page {
    Slider,
    Switch,
    Glass,
}

/// Page → its picker name, notes folder and widget height (logical px). Add a row per page.
const PAGES: [(Page, &str, &str, f32); 3] = [
    (
        Page::Slider,
        "Slider",
        "slider",
        ElasticMetrics::DESIGN.height(),
    ),
    (
        Page::Switch,
        "Switch",
        "switch",
        SwitchMetrics::DESIGN.height,
    ),
    (Page::Glass, "Glass", "glass", 0.),
];

impl Page {
    fn row(self) -> (Page, &'static str, &'static str, f32) {
        PAGES
            .into_iter()
            .find(|(p, ..)| *p == self)
            .unwrap_or(PAGES[0])
    }

    /// The notes folder.
    pub fn widget(self) -> &'static str {
        self.row().2
    }

    /// The scripted motions on this page: (name, button).
    fn scripts(self) -> &'static [(&'static str, &'static str)] {
        match self {
            Page::Slider => timeline::SLIDER_SCRIPTS,
            Page::Switch => timeline::SWITCH_SCRIPTS,
            Page::Glass => &[],
        }
    }
}

pub struct Harness {
    pub page: Page,
    pub glass: Option<Entity<crate::glass_page::GlassPage>>,
    pub d: Data,
    pub slider: Entity<ElasticSliderState>,
    pub switch: Entity<ElasticSwitchState>,
    /// Parts the slider drew this frame (its debug hook).
    pub parts: Vec<Part>,
    /// The live model while a recording is replayed.
    stash: Option<Model>,
    epoch: web_time::Instant,
    focus: FocusHandle,
    /// The offscreen renderer (live window only).
    twin: Option<Twin>,
    /// Text widths by (text, font size bits), for `parts_of`.
    widths: std::cell::RefCell<std::collections::HashMap<(String, u32), f32>>,
    /// The last offscreen frame, for the loupe, and whether it is stale.
    pixels: Option<(image::RgbaImage, bool)>,
}

/// Where things sit, logical px, the widget's origin on whole device pixels.
#[derive(Clone, Copy)]
pub struct Layout {
    pub canvas: Bounds<Pixels>,
    pub stage: Bounds<Pixels>,
    pub widget: Point<Pixels>,
}

pub fn layout(window: &Window, page: Page) -> Layout {
    let view = window.viewport_size();
    let s = window.scale_factor();
    let snap = |v: f32| (v * s).round() / s;
    let canvas = Bounds::new(
        point(px(RULER), px(RULER)),
        size(
            view.width - px(RULER + SIDE),
            view.height - px(RULER + BOTTOM),
        ),
    );
    let h = page.row().3;
    let centre = canvas.center();
    let widget = point(
        px(snap(f32::from(centre.x) - WIDGET_W / 2.)),
        px(snap(f32::from(centre.y) - h / 2.)),
    );
    let stage = Bounds::new(
        point(widget.x - px(MARGIN.0), widget.y - px(MARGIN.1)),
        size(px(WIDGET_W + 2. * MARGIN.0), px(h + 2. * MARGIN.1)),
    );
    Layout {
        canvas,
        stage,
        widget,
    }
}

/// Blueprint palette, dark and light.
struct Ink {
    paper: Hsla,
    fine: Hsla,
    major: Hsla,
    ruler: Hsla,
    tick: Hsla,
    text: Hsla,
    panel: Hsla,
    edge: Hsla,
    mark: Hsla,
    note: Hsla,
    note_text: Hsla,
    guide: Hsla,
    centre: Hsla,
    ok: Hsla,
    bad: Hsla,
}

fn palette(dark: bool) -> Ink {
    let c = |v: u32| -> Hsla { rgb(v).into() };
    let a = |v: u32| -> Hsla { rgba(v).into() };
    if dark {
        Ink {
            paper: c(0x0a2442),
            fine: a(0x78b4ff14),
            major: a(0x78b4ff33),
            ruler: c(0x061a30),
            tick: a(0xb4d2ffaa),
            text: c(0xa8c8f0),
            panel: a(0x05162af2),
            edge: a(0x78b4ff40),
            mark: c(0xff6b3d),
            note: c(0xffd84d),
            note_text: c(0x2a2000),
            guide: c(0x22d3ee),
            centre: c(0xf472b6),
            ok: c(0x4ade80),
            bad: c(0xef4444),
        }
    } else {
        Ink {
            paper: c(0xe9f1fa),
            fine: a(0x1e5aaa16),
            major: a(0x1e5aaa38),
            ruler: c(0xd5e4f4),
            tick: a(0x1d4a80aa),
            text: c(0x1d4a80),
            panel: a(0xf3f8fdf2),
            edge: a(0x1e5aaa40),
            mark: c(0xe8452a),
            note: c(0xffd84d),
            note_text: c(0x2a2000),
            guide: c(0x0891b2),
            centre: c(0xdb2777),
            ok: c(0x16a34a),
            bad: c(0xdc2626),
        }
    }
}

impl Harness {
    pub fn new(twin: bool, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let slider = cx.new(|cx| ElasticSliderState::new(64., cx));
        cx.observe(&slider, |_, _, cx| cx.notify()).detach();
        let switch = cx.new(|cx| ElasticSwitchState::new(true, cx));
        cx.observe(&switch, |_, _, cx| cx.notify()).detach();
        let epoch = match slider.read(cx).clock {
            Clock::Live(epoch) => epoch,
            Clock::Virtual(_) => web_time::Instant::now(),
        };
        let focus = cx.focus_handle();
        window.focus(&focus, cx);
        Self {
            d: Data {
                dark: true,
                tool: Tool::Interact,
                canvas: notes::load(Page::Slider.widget()),
                drag: Drag::None,
                typing: None,
                show: Show {
                    bounds: true,
                    centre: true,
                    loupe: false,
                    onion: true,
                    justify: false,
                },
                cursor: None,
                tuning: ElasticTuning::calm(),
                switch_tuning: SwitchTuning::calm(),
                speed: 0.25,
                mode: Mode::Live,
                report: None,
                reports: Vec::new(),
                samples: Rc::default(),
                status: String::new(),
            },
            slider,
            switch,
            parts: Vec::new(),
            stash: None,
            epoch,
            focus,
            twin: (!twin).then(Twin::default),
            widths: Default::default(),
            page: Page::Slider,
            glass: None,
            pixels: None,
        }
    }

    /// The twin shows `data` on `page` with its widget at `model`, frozen.
    pub fn show_frozen(&mut self, data: Data, page: Page, model: Model, cx: &mut Context<Self>) {
        self.d = data;
        self.page = page;
        self.d.cursor = None;
        self.d.show.loupe = false;
        let t = model.time();
        self.set_model(model, Clock::Virtual(t), cx);
        cx.notify();
    }

    fn now(&self) -> f64 {
        self.epoch.elapsed().as_secs_f64()
    }

    fn touched(&mut self, cx: &mut Context<Self>) {
        if let Some((_, stale)) = &mut self.pixels {
            *stale = true;
        }
        cx.notify();
    }

    fn save_canvas(&self) {
        notes::save(self.page.widget(), &self.d.canvas);
    }

    /// The drawn parts of `model`, as its widget would draw them in this window.
    fn parts_of(&self, model: &Model, window: &Window, cx: &App) -> Vec<Part> {
        let lay = layout(window, self.page);
        let font = elastic_font(window, cx);
        let text = window.text_system().clone();
        let measure = |t: &str, size: f32| {
            // Shaped once per (text, size): a report over 10k quarter frames shapes a few hundred strings.
            let key = (t.to_string(), size.to_bits());
            if let Some(w) = self.widths.borrow().get(&key) {
                return *w;
            }
            let run = TextRun {
                len: t.len(),
                font: font.clone(),
                color: hsla(0., 0., 0., 1.),
                background_color: None,
                underline: None,
                strikethrough: None,
            };
            let w = f32::from(
                text.shape_line(t.to_string().into(), px(size), &[run], None)
                    .width,
            );
            self.widths.borrow_mut().insert(key, w);
            w
        };
        let parts = &cx.theme().parts;
        match model {
            Model::Slider(model) => {
                let value = self.slider.read(cx).value_of(model).to_string();
                elastic_parts(
                    model,
                    &Frame {
                        origin: lay.widget,
                        width: WIDGET_W,
                        scale: window.scale_factor(),
                        metrics: parts.elastic_slider.metrics,
                        label: "Volume",
                        value: &value,
                        measure: &measure,
                    },
                )
            }
            Model::Switch(model) => {
                let metrics = parts.elastic_switch.metrics;
                switch_elastic::switch_parts(
                    model,
                    &switch_elastic::Frame {
                        origin: lay.widget,
                        width: WIDGET_W,
                        scale: window.scale_factor(),
                        label: SWITCH_LABEL,
                        label_width: measure(SWITCH_LABEL, metrics.font),
                        ring: false,
                        metrics,
                    },
                )
            }
        }
    }

    /// The page's geometry rows as set (theme metrics, live tuning), and as derived from their base.
    fn rules(&self, cx: &App) -> (Vec<Rule>, Vec<Rule>) {
        let parts = &cx.theme().parts;
        match self.page {
            Page::Switch => {
                let m = parts.elastic_switch.metrics;
                let d = SwitchMetrics::derive(m.base);
                (
                    switch_elastic::geometry(&m, &self.d.switch_tuning),
                    switch_elastic::geometry(&d, &SwitchTuning::derive(&d)),
                )
            }
            Page::Slider | Page::Glass => {
                let m = parts.elastic_slider.metrics;
                let d = ElasticMetrics::derive(m.base);
                (
                    slider_elastic::geometry(&m, &self.d.tuning),
                    slider_elastic::geometry(&d, &ElasticTuning::derive(&d)),
                )
            }
        }
    }

    /// Every alignment problem of `model` as drawn: the structural checks and the measured geometry rows.
    fn issues_of(&self, model: &Model, window: &Window, cx: &App) -> Vec<String> {
        let parts = self.parts_of(model, window, cx);
        let mut found = timeline::check(&parts);
        found.extend(timeline::derived(
            &self.rules(cx).0,
            &parts,
            model,
            window.scale_factor(),
        ));
        found
    }

    /// The live widget's model.
    fn live_model(&self, cx: &App) -> Model {
        match self.page {
            Page::Switch => Model::Switch(self.switch.read(cx).model.clone()),
            Page::Slider | Page::Glass => Model::Slider(self.slider.read(cx).model.clone()),
        }
    }

    fn live_clock(&self, cx: &App) -> Clock {
        match self.page {
            Page::Switch => self.switch.read(cx).clock,
            Page::Slider | Page::Glass => self.slider.read(cx).clock,
        }
    }

    /// Starts (Some) or stops (None) the live widget's journal; returns what it held.
    fn journal(&mut self, start: bool, cx: &mut Context<Self>) -> Vec<Timed<Act>> {
        let wrap = |t: f64, input| Timed { t, input };
        match self.page {
            Page::Switch => self.switch.update(cx, |s, _| {
                let taken = std::mem::replace(&mut s.journal, start.then(Vec::new));
                taken
                    .unwrap_or_default()
                    .into_iter()
                    .map(|i| wrap(i.t, Act::Switch(i.input)))
                    .collect()
            }),
            Page::Slider | Page::Glass => self.slider.update(cx, |s, _| {
                let taken = std::mem::replace(&mut s.journal, start.then(Vec::new));
                taken
                    .unwrap_or_default()
                    .into_iter()
                    .map(|i| wrap(i.t, Act::Slider(i.input)))
                    .collect()
            }),
        }
    }

    // ── modes ──

    fn set_model(&mut self, model: Model, clock: Clock, cx: &mut Context<Self>) {
        match model {
            Model::Slider(model) => self.slider.update(cx, |s, cx| {
                s.model = model;
                s.clock = clock;
                cx.notify();
            }),
            Model::Switch(model) => self.switch.update(cx, |s, cx| {
                s.model = model;
                s.clock = clock;
                cx.notify();
            }),
        }
    }

    fn toggle_record(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let now = self.now();
        match std::mem::replace(&mut self.d.mode, Mode::Live) {
            Mode::Live | Mode::Replay { .. } => {
                self.go_live(cx);
                let mut start = self.live_model(cx);
                start.advance_to(now);
                self.journal(true, cx);
                self.d.mode = Mode::Recording {
                    start,
                    frames: Vec::new(),
                };
                self.d.status = "Recording: use the widget, Space to stop".into();
            }
            Mode::Recording { start, frames } => {
                let inputs = self.journal(false, cx);
                let rec = Recording {
                    name: "recorded".into(),
                    start,
                    inputs,
                    frames,
                    end: now,
                    cached: Vec::new(),
                };
                self.replay(rec, window, cx);
            }
        }
        self.touched(cx);
    }

    fn replay(&mut self, mut rec: Recording, window: &mut Window, cx: &mut Context<Self>) {
        if self.stash.is_none() {
            self.stash = Some(self.live_model(cx).released());
        }
        match &mut rec.start {
            Model::Slider(m) => m.tuning = self.d.tuning,
            Model::Switch(m) => m.tuning = self.d.switch_tuning,
        }
        let began = web_time::Instant::now();
        rec.cache();
        let report = timeline::report(&rec, &|m| self.issues_of(m, window, cx));
        log::info!("harness report: {}", report.summary());
        for issue in report.issues.iter().take(40) {
            log::info!("  frame {:.2}: {}", issue.frame, issue.text);
        }
        self.d.samples = Rc::new(self.samples(&rec, window, cx));
        log::info!(
            "harness replay prepared in {} ms ({} quarter frames, once)",
            began.elapsed().as_millis(),
            rec.cached.len()
        );
        self.d.report = Some(report);
        let t = rec.t0();
        self.d.mode = Mode::Replay {
            rec: Rc::new(rec),
            t,
            play: None,
        };
        self.seek(t, cx);
    }

    fn samples(&self, rec: &Recording, window: &Window, cx: &App) -> Vec<Sample> {
        let find = |parts: &[Part], name: &str| {
            parts
                .iter()
                .find(|p| p.name == name)
                .map(|p| p.bounds)
                .unwrap_or_default()
        };
        let mut out: Vec<Sample> = rec
            .cached
            .iter()
            .map(|(t, m, _)| {
                let t = *t;
                let parts = self.parts_of(m, window, cx);
                // The body (thumb or knob) and its detail: the bubble, or where the switch's colour is along the
                // track.
                let (thumb, detail_x) = match m {
                    Model::Slider(_) => {
                        let bubble = find(&parts, "bubble");
                        (
                            find(&parts, "thumb"),
                            bubble.origin.x + bubble.size.width / 2.,
                        )
                    }
                    Model::Switch(m) => {
                        let track = find(&parts, "track");
                        (
                            find(&parts, "knob"),
                            track.origin.x + track.size.width * m.tint(),
                        )
                    }
                };
                Sample {
                    t,
                    thumb_x: thumb.origin.x + thumb.size.width / 2.,
                    thumb_w: thumb.size.width,
                    thumb_h: thumb.size.height,
                    bubble_x: detail_x,
                    velocity: 0.,
                }
            })
            .collect();
        for i in 1..out.len() {
            let dt = (out[i].t - out[i - 1].t) as f32;
            if dt > 0. {
                out[i].velocity = (out[i].thumb_x - out[i - 1].thumb_x) / dt;
            }
        }
        out
    }

    fn seek(&mut self, t: f64, cx: &mut Context<Self>) {
        let Mode::Replay { rec, t: at, .. } = &mut self.d.mode else {
            return;
        };
        let t = t.clamp(rec.t0(), rec.end);
        *at = t;
        let model = rec.model_at(t);
        self.set_model(model, Clock::Virtual(t), cx);
        self.touched(cx);
    }

    fn go_live(&mut self, cx: &mut Context<Self>) {
        if let Some(mut model) = self.stash.take() {
            model.set_time(self.now());
            match &mut model {
                Model::Slider(m) => m.tuning = self.d.tuning,
                Model::Switch(m) => m.tuning = self.d.switch_tuning,
            }
            self.set_model(model, Clock::Live(self.epoch), cx);
        }
        self.d.mode = Mode::Live;
        self.touched(cx);
    }

    fn run_script(&mut self, name: &str, window: &mut Window, cx: &mut Context<Self>) {
        let live = self.stash.clone().unwrap_or_else(|| self.live_model(cx));
        let start = match live {
            Model::Slider(mut start) => {
                start.hold = Hold::Free { target: 0.5 };
                start.x.x = 0.5 * start.width;
                start.bubble.x = start.x.x;
                start.time = 0.;
                Model::Slider(start)
            }
            Model::Switch(live) => {
                // At rest on the script's side, at the live travel.
                let (on, _) = timeline::switch_script(name);
                let mut start = SwitchModel::new(on, 0.);
                start.apply(Timed {
                    t: 0.,
                    input: switch_elastic::SwitchInput::Width(live.width),
                });
                Model::Switch(start)
            }
        };
        self.replay(timeline::scripted(name, &start), window, cx);
        self.d.status = format!("Scripted {name}");
    }

    pub fn run_all_pub(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.run_all(window, cx);
    }

    fn run_all(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let mut reports = Vec::new();
        for (name, _) in self.page.scripts() {
            self.run_script(name, window, cx);
            reports.extend(self.d.report.clone());
        }
        for r in &reports {
            println!("REPORT {}", r.summary());
            for issue in r.issues.iter().take(10) {
                println!("  frame {:.2}: {}", issue.frame, issue.text);
            }
        }
        self.d.reports = reports;
    }

    fn step_frames(&mut self, frames: f64, cx: &mut Context<Self>) {
        if let Mode::Replay { rec, t, play } = &mut self.d.mode {
            *play = None;
            let f = ((rec.frame_of(*t) + frames) * 4.).round() / 4.;
            let next = rec.time_of(f);
            self.seek(next, cx);
        }
    }

    fn toggle_play(&mut self, cx: &mut Context<Self>) {
        if let Mode::Replay { rec, t, play } = &mut self.d.mode {
            *play = match play {
                Some(_) => None,
                None => {
                    if *t >= rec.end {
                        *t = rec.t0();
                    }
                    Some(Play {
                        wall: web_time::Instant::now(),
                        from: *t,
                    })
                }
            };
        }
        cx.notify();
    }

    fn tune(&mut self, row: usize, up: bool, window: &mut Window, cx: &mut Context<Self>) {
        let Some((_, get, set, step)) = tuning_rows(self.page).get(row).copied() else {
            return;
        };
        let v = get(&self.d) + if up { step } else { -step };
        set(&mut self.d, (v.max(0.) * 1000.).round() / 1000.);
        let (slider, switch) = (self.d.tuning, self.d.switch_tuning);
        match &mut self.stash {
            Some(Model::Slider(m)) => m.tuning = slider,
            Some(Model::Switch(m)) => m.tuning = switch,
            None => {}
        }
        self.slider.update(cx, |s, _| s.model.tuning = slider);
        self.switch.update(cx, |s, _| s.model.tuning = switch);
        if let Mode::Replay { rec, t, .. } = &self.d.mode {
            let (rec, t) = ((**rec).clone(), *t);
            self.replay(rec, window, cx);
            self.seek(t, cx);
        }
        self.touched(cx);
    }

    pub fn script_at(
        &mut self,
        name: &str,
        frame: f64,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.run_script(name, window, cx);
        if let Mode::Replay { rec, .. } = &self.d.mode {
            let t = rec.time_of(frame);
            self.seek(t, cx);
        }
    }

    pub fn send_pub(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.send(window, cx);
    }

    fn send(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let shot = self.shot(window, cx);
        let (frame, time, recording) = match &self.d.mode {
            Mode::Replay { rec, t, .. } => (
                Some(rec.frame_of(*t)),
                Some(*t - rec.t0()),
                Some(rec.name.as_str()),
            ),
            Mode::Live | Mode::Recording { .. } => (None, None, None),
        };
        let comments = self
            .d
            .canvas
            .marks
            .iter()
            .filter_map(|m| match m {
                Mark::Text { text, .. } => Some(text.as_str()),
                _ => None,
            })
            .collect();
        let sent = notes::Sent {
            widget: self.page.widget(),
            frame,
            time,
            recording,
            value: match self.page {
                Page::Switch => f32::from(u8::from(self.switch.read(cx).on())),
                Page::Slider | Page::Glass => self.slider.read(cx).value(),
            },
            tuning: match self.page {
                Page::Switch => format!("{:?}", self.d.switch_tuning),
                Page::Slider | Page::Glass => format!("{:?}", self.d.tuning),
            },
            marks: &self.d.canvas.marks,
            comments,
            guides: &self.d.canvas.guides,
            sent_at: jiff::Timestamp::now().to_string(),
        };
        self.d.status = match notes::send(&sent, shot.as_ref()) {
            Ok(dir) => format!("Sent to {}", dir.display()),
            Err(error) => format!("Send failed: {error}"),
        };
        log::info!("harness: {}", self.d.status);
        cx.notify();
    }

    /// The window as drawn, via the twin.
    fn shot(&mut self, window: &mut Window, cx: &mut Context<Self>) -> Option<image::RgbaImage> {
        let data = self.d.clone();
        let model = self.live_model(cx);
        let page = self.page;
        let viewport = window.viewport_size();
        let scale = window.scale_factor();
        let twin = self.twin.as_mut()?;
        match twin.render(data, page, model, viewport, scale) {
            Ok(image) => Some(image),
            Err(error) => {
                log::warn!("harness: offscreen render failed: {error}");
                None
            }
        }
    }

    fn refresh_pixels(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let fresh = self.shot(window, cx);
        self.pixels = fresh.map(|image| (image, false));
    }

    // ── input ──

    fn key(&mut self, event: &KeyDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        let k = &event.keystroke;
        if let Some((at, text)) = &mut self.d.typing {
            match k.key.as_str() {
                "enter" => {
                    let mark = Mark::Text {
                        at: *at,
                        text: text.clone(),
                    };
                    self.d.typing = None;
                    if let Mark::Text { text, .. } = &mark
                        && !text.is_empty()
                    {
                        self.d.canvas.marks.push(mark);
                        self.save_canvas();
                    }
                }
                "escape" => self.d.typing = None,
                "backspace" => {
                    text.pop();
                }
                _ => {
                    if let Some(ch) = &k.key_char {
                        text.push_str(ch);
                    }
                }
            }
            self.touched(cx);
            return;
        }
        if k.key == "g" && !k.modifiers.control {
            // G cycles the pages in picker order.
            let at = PAGES
                .iter()
                .position(|(p, ..)| *p == self.page)
                .unwrap_or(0);
            self.set_page(PAGES[(at + 1) % PAGES.len()].0, window, cx);
            return;
        }
        if self.page == Page::Glass {
            if k.key == "j"
                && let Some(glass) = &self.glass
            {
                glass.update(cx, |g, cx| {
                    g.justify = !g.justify;
                    cx.notify();
                });
            }
            return;
        }
        let (ctrl, shift) = (
            k.modifiers.control || k.modifiers.platform,
            k.modifiers.shift,
        );
        match (k.key.as_str(), ctrl, shift) {
            ("enter", true, _) | ("s", true, _) => self.send(window, cx),
            ("space", _, _) => self.toggle_record(window, cx),
            ("p", false, _) => self.toggle_play(cx),
            (",", _, false) | ("left", _, false) => self.step_frames(-1., cx),
            (".", _, false) | ("right", _, false) => self.step_frames(1., cx),
            (",", _, true) | ("<", _, _) | ("left", _, true) => self.step_frames(-0.25, cx),
            (".", _, true) | (">", _, _) | ("right", _, true) => self.step_frames(0.25, cx),
            ("home", _, _) => self.step_frames(-1e6, cx),
            ("end", _, _) => self.step_frames(1e6, cx),
            ("s", false, _) => {
                // Slow-motion speeds, cycled.
                const SPEEDS: [f64; 4] = [1., 0.25, 0.1, 0.05];
                let at = SPEEDS.iter().position(|s| *s == self.d.speed).unwrap_or(0);
                self.d.speed = SPEEDS[(at + 1) % SPEEDS.len()];
            }
            ("b", false, _) => self.d.show.bounds = !self.d.show.bounds,
            ("c", false, _) => self.d.show.centre = !self.d.show.centre,
            ("k", false, _) => self.d.show.onion = !self.d.show.onion,
            ("j", false, _) => self.d.show.justify = !self.d.show.justify,
            ("z", false, _) => {
                self.d.show.loupe = !self.d.show.loupe;
                if self.d.show.loupe {
                    self.refresh_pixels(window, cx);
                }
            }
            ("d", false, _) => self.set_dark(!self.d.dark, cx),
            ("x", false, _) => self.toggle_disabled(cx),
            ("e", false, _) => self.run_all(window, cx),
            (digit @ ("1" | "2" | "3" | "4" | "5" | "6" | "7" | "8" | "9"), false, _) => {
                let at = digit.parse::<usize>().unwrap_or(1) - 1;
                if let Some((name, _)) = self.page.scripts().get(at) {
                    self.run_script(name, window, cx);
                }
            }
            ("escape", _, _) => {
                self.d.drag = Drag::None;
                self.go_live(cx);
            }
            ("backspace", false, false) | ("delete", false, false) => {
                self.d.canvas.marks.pop();
                self.save_canvas();
            }
            ("backspace", _, true) | ("delete", _, true) => {
                self.d.canvas = Canvas::default();
                self.save_canvas();
            }
            (key, false, false) => {
                if let Some((tool, ..)) = TOOLS.iter().find(|(_, k, _)| *k == key) {
                    self.d.tool = *tool;
                }
            }
            _ => return,
        }
        self.touched(cx);
    }

    /// The switch's disabled state (muted roles, no input).
    fn toggle_disabled(&mut self, cx: &mut Context<Self>) {
        self.switch.update(cx, |s, cx| {
            s.disabled = !s.disabled;
            cx.notify();
        });
    }

    fn set_dark(&mut self, dark: bool, cx: &mut Context<Self>) {
        self.d.dark = dark;
        let appearance = if dark {
            Appearance::Dark
        } else {
            Appearance::Light
        };
        if let Ok(behaviour) = parallax::platform::behaviour::current_behaviour() {
            Theme::neutral(appearance, &behaviour).set(cx);
        }
    }

    fn rel(&self, p: Point<Pixels>, window: &Window) -> Pt {
        let o = layout(window, self.page).widget;
        (f32::from(p.x - o.x), f32::from(p.y - o.y))
    }

    fn canvas_down(&mut self, e: &MouseDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        let p = self.rel(e.position, window);
        self.d.drag = match self.d.tool {
            Tool::Interact => Drag::None,
            Tool::Measure => self
                .d
                .canvas
                .guides
                .iter()
                .position(|g| match g {
                    Guide::Vertical(x) => (x - p.0).abs() < 4.,
                    Guide::Horizontal(y) => (y - p.1).abs() < 4.,
                })
                .map_or(Drag::None, Drag::Guide),
            Tool::Line => Drag::Mark(Mark::Line { from: p, to: p }),
            Tool::Rect => Drag::Mark(Mark::Rect { from: p, to: p }),
            Tool::Circle => Drag::Mark(Mark::Circle { centre: p, edge: p }),
            Tool::Arrow => Drag::Mark(Mark::Arrow { from: p, to: p }),
            Tool::Free => Drag::Mark(Mark::Free { points: vec![p] }),
            Tool::Text => {
                self.d.typing = Some((p, String::new()));
                Drag::None
            }
        };
        self.touched(cx);
    }

    fn ruler_down(
        &mut self,
        vertical: bool,
        e: &MouseDownEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let p = self.rel(e.position, window);
        self.d.canvas.guides.push(if vertical {
            Guide::Vertical(p.0.round())
        } else {
            Guide::Horizontal(p.1.round())
        });
        self.d.drag = Drag::Guide(self.d.canvas.guides.len() - 1);
        self.touched(cx);
    }

    /// Shows `page`: the live widget, its own notes canvas and reports.
    pub fn set_page(&mut self, page: Page, window: &mut Window, cx: &mut Context<Self>) {
        self.go_live(cx);
        self.page = page;
        self.d.canvas = notes::load(page.widget());
        self.d.report = None;
        self.d.reports.clear();
        self.d.samples = Rc::default();
        self.parts.clear();
        if self.page == Page::Glass {
            let glass = self
                .glass
                .get_or_insert_with(|| cx.new(|cx| crate::glass_page::GlassPage::new(window, cx)))
                .clone();
            glass.update(cx, |g, _| g.arrive_again());
        }
        cx.notify();
    }

    fn mouse_move(&mut self, e: &MouseMoveEvent, window: &mut Window, cx: &mut Context<Self>) {
        self.d.cursor = Some(e.position);
        let p = self.rel(e.position, window);
        match &mut self.d.drag {
            Drag::None => {}
            Drag::Mark(mark) => match mark {
                Mark::Line { to, .. } | Mark::Rect { to, .. } | Mark::Arrow { to, .. } => *to = p,
                Mark::Circle { edge, .. } => *edge = p,
                Mark::Free { points } => points.push(p),
                Mark::Text { .. } => {}
            },
            Drag::Guide(i) => {
                if let Some(g) = self.d.canvas.guides.get_mut(*i) {
                    *g = match g {
                        Guide::Vertical(_) => Guide::Vertical(p.0.round()),
                        Guide::Horizontal(_) => Guide::Horizontal(p.1.round()),
                    };
                }
            }
            Drag::Scrub => self.scrub_to(e.position, window, cx),
        }
        cx.notify();
    }

    fn mouse_up(&mut self, e: &MouseUpEvent, window: &mut Window, cx: &mut Context<Self>) {
        match std::mem::replace(&mut self.d.drag, Drag::None) {
            Drag::Mark(mark) => {
                self.d.canvas.marks.push(mark);
                self.save_canvas();
            }
            Drag::Guide(i) => {
                // Dropped back on a ruler: removed.
                if e.position.x < px(RULER) || e.position.y < px(RULER) {
                    self.d.canvas.guides.remove(i);
                }
                self.save_canvas();
            }
            Drag::None | Drag::Scrub => {}
        }
        let _ = window;
        self.touched(cx);
    }

    fn scrub_to(&mut self, p: Point<Pixels>, window: &Window, cx: &mut Context<Self>) {
        let Mode::Replay { rec, play, .. } = &mut self.d.mode else {
            return;
        };
        *play = None;
        let bar = scrub_bar(window);
        let k = (f32::from(p.x - bar.origin.x) / f32::from(bar.size.width)).clamp(0., 1.) as f64;
        let frame = (k * rec.frame_count() * 4.).round() / 4.;
        let t = rec.time_of(frame);
        self.seek(t, cx);
    }
}

/// Tuning rows: name, read, write, step, over the harness's data. Add a row to tune another number live.
type Get = fn(&Data) -> f32;
type Set = fn(&mut Data, f32);
type Tune = (&'static str, Get, Set, f32);
const SLIDER_TUNING: [Tune; 10] = [
    (
        "stretch max",
        |d| d.tuning.stretch_max,
        |d, v| d.tuning.stretch_max = v,
        0.01,
    ),
    (
        "stretch speed",
        |d| d.tuning.stretch_speed,
        |d, v| d.tuning.stretch_speed = v,
        100.,
    ),
    ("band px", |d| d.tuning.band, |d, v| d.tuning.band = v, 2.),
    (
        "settle k",
        |d| d.tuning.settle.0,
        |d, v| d.tuning.settle.0 = v,
        20.,
    ),
    (
        "settle c",
        |d| d.tuning.settle.1,
        |d, v| d.tuning.settle.1 = v,
        1.,
    ),
    (
        "stretch k",
        |d| d.tuning.stretch_spring.0,
        |d, v| d.tuning.stretch_spring.0 = v,
        50.,
    ),
    (
        "stretch c",
        |d| d.tuning.stretch_spring.1,
        |d, v| d.tuning.stretch_spring.1 = v,
        2.,
    ),
    (
        "release squash",
        |d| d.tuning.release_squash,
        |d, v| d.tuning.release_squash = v,
        0.25,
    ),
    (
        "detail k",
        |d| d.tuning.detail.0,
        |d, v| d.tuning.detail.0 = v,
        20.,
    ),
    (
        "detail lag px",
        |d| d.tuning.detail_lag,
        |d, v| d.tuning.detail_lag = v,
        2.,
    ),
];
const SWITCH_TUNING: [Tune; 9] = [
    (
        "stretch max",
        |d| d.switch_tuning.stretch_max,
        |d, v| d.switch_tuning.stretch_max = v,
        0.01,
    ),
    (
        "stretch speed",
        |d| d.switch_tuning.stretch_speed,
        |d, v| d.switch_tuning.stretch_speed = v,
        50.,
    ),
    (
        "press",
        |d| d.switch_tuning.press,
        |d, v| d.switch_tuning.press = v,
        0.01,
    ),
    (
        "settle k",
        |d| d.switch_tuning.settle.0,
        |d, v| d.switch_tuning.settle.0 = v,
        20.,
    ),
    (
        "settle c",
        |d| d.switch_tuning.settle.1,
        |d, v| d.switch_tuning.settle.1 = v,
        1.,
    ),
    (
        "stretch k",
        |d| d.switch_tuning.stretch_spring.0,
        |d, v| d.switch_tuning.stretch_spring.0 = v,
        50.,
    ),
    (
        "stretch c",
        |d| d.switch_tuning.stretch_spring.1,
        |d, v| d.switch_tuning.stretch_spring.1 = v,
        2.,
    ),
    (
        "release squash",
        |d| d.switch_tuning.release_squash,
        |d, v| d.switch_tuning.release_squash = v,
        0.1,
    ),
    (
        "colour k",
        |d| d.switch_tuning.detail.0,
        |d, v| d.switch_tuning.detail.0 = v,
        20.,
    ),
];

/// The page's tuning rows.
fn tuning_rows(page: Page) -> &'static [Tune] {
    match page {
        Page::Switch => &SWITCH_TUNING,
        Page::Slider | Page::Glass => &SLIDER_TUNING,
    }
}

/// Element ids of the script buttons, by position.
const SCRIPT_IDS: [&str; 9] = ["s1", "s2", "s3", "s4", "s5", "s6", "s7", "s8", "s9"];

/// The switch's label on the harness (the owner's aria-label).
const SWITCH_LABEL: &str = "Elastic mode";

fn scrub_bar(window: &Window) -> Bounds<Pixels> {
    let view = window.viewport_size();
    Bounds::new(
        point(px(16.), view.height - px(BOTTOM) + px(44.)),
        size(view.width - px(SIDE + 32.), px(28.)),
    )
}

fn graphs(window: &Window) -> [Bounds<Pixels>; 3] {
    let view = window.viewport_size();
    let top = view.height - px(BOTTOM) + px(84.);
    let w = (view.width - px(SIDE + 32. + 32.)) / 3.;
    let h = px(BOTTOM - 84. - 14.);
    [0., 1., 2.].map(|i| Bounds::new(point(px(16.) + (w + px(16.)) * i, top), size(w, h)))
}

// ── painting ──

fn line(window: &mut Window, from: Point<Pixels>, to: Point<Pixels>, width: f32, color: Hsla) {
    let mut path = PathBuilder::stroke(px(width));
    path.move_to(from);
    path.line_to(to);
    if let Ok(path) = path.build() {
        window.paint_path(path, color);
    }
}

fn polyline(window: &mut Window, points: &[Point<Pixels>], width: f32, color: Hsla) {
    if points.len() < 2 {
        return;
    }
    let mut path = PathBuilder::stroke(px(width));
    path.move_to(points[0]);
    for p in &points[1..] {
        path.line_to(*p);
    }
    if let Ok(path) = path.build() {
        window.paint_path(path, color);
    }
}

/// A 1-device-pixel line on whole pixels: a quad, so it is crisp.
fn hair(window: &mut Window, b: Bounds<Pixels>, color: Hsla) {
    window.paint_quad(parallax::gpui::fill(b, color));
}

fn text(
    window: &mut Window,
    cx: &mut App,
    at: Point<Pixels>,
    s: &str,
    size: f32,
    color: Hsla,
) -> Pixels {
    let run = TextRun {
        len: s.len(),
        font: window.text_style().font(),
        color,
        background_color: None,
        underline: None,
        strikethrough: None,
    };
    let shaped = window
        .text_system()
        .shape_line(s.to_string().into(), px(size), &[run], None);
    let width = shaped.width;
    let _ = shaped.paint(at, px(size * 1.3), TextAlign::Left, None, window, cx);
    width
}

fn paint_mark(window: &mut Window, cx: &mut App, o: Point<Pixels>, mark: &Mark, ink: &Ink) {
    let at = |p: Pt| point(o.x + px(p.0), o.y + px(p.1));
    let w = 2.;
    match mark {
        Mark::Line { from, to } => line(window, at(*from), at(*to), w, ink.mark),
        Mark::Rect { from, to } => {
            let (a, b) = (at(*from), at(*to));
            polyline(
                window,
                &[a, point(b.x, a.y), b, point(a.x, b.y), a],
                w,
                ink.mark,
            );
        }
        Mark::Circle { centre, edge } => {
            let c = at(*centre);
            let r = ((edge.0 - centre.0).powi(2) + (edge.1 - centre.1).powi(2)).sqrt();
            let points: Vec<_> = (0..=72)
                .map(|i| {
                    let a = i as f32 / 72. * std::f32::consts::TAU;
                    point(c.x + px(r * a.cos()), c.y + px(r * a.sin()))
                })
                .collect();
            polyline(window, &points, w, ink.mark);
        }
        Mark::Arrow { from, to } => {
            let (a, b) = (at(*from), at(*to));
            line(window, a, b, w, ink.mark);
            let (dx, dy) = (to.0 - from.0, to.1 - from.1);
            let len = (dx * dx + dy * dy).sqrt().max(1.);
            let (ux, uy) = (dx / len, dy / len);
            for side in [-1f32, 1.] {
                let (hx, hy) = (-ux * 12. + side * -uy * 6., -uy * 12. + side * ux * 6.);
                line(window, b, point(b.x + px(hx), b.y + px(hy)), w, ink.mark);
            }
        }
        Mark::Free { points } => {
            let points: Vec<_> = points.iter().map(|p| at(*p)).collect();
            polyline(window, &points, w, ink.mark);
        }
        Mark::Text { at: p, text: s } => {
            let a = at(*p);
            let run = TextRun {
                len: s.len().max(1),
                font: window.text_style().font(),
                color: ink.note_text,
                background_color: None,
                underline: None,
                strikethrough: None,
            };
            let shown = if s.is_empty() {
                "…".to_string()
            } else {
                s.clone()
            };
            let run = TextRun {
                len: shown.len(),
                ..run
            };
            let shaped = window
                .text_system()
                .shape_line(shown.into(), px(13.), &[run], None);
            let b = Bounds::new(a, size(shaped.width + px(12.), px(22.)));
            window.paint_quad(parallax::gpui::fill(b, ink.note).corner_radii(px(4.)));
            let _ = shaped.paint(
                point(a.x + px(6.), a.y + px(2.)),
                px(18.),
                TextAlign::Left,
                None,
                window,
                cx,
            );
        }
    }
}

impl Render for Harness {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        if let (Page::Glass, Some(glass)) = (self.page, &self.glass) {
            return div()
                .id("harness")
                .track_focus(&self.focus)
                .size_full()
                .on_key_down(cx.listener(Self::key))
                .child(glass.clone())
                .into_any_element();
        }
        // Playback: the replay time follows the wall clock at the slow-motion speed.
        if let Mode::Replay {
            rec,
            t,
            play: Some(play),
        } = &mut self.d.mode
        {
            let next = play.from + play.wall.elapsed().as_secs_f64() * self.d.speed;
            let end = rec.end;
            if next >= end {
                *t = end;
                if let Mode::Replay { play, .. } = &mut self.d.mode {
                    *play = None;
                }
            }
            let next = next.min(end);
            self.seek(next, cx);
            window.request_animation_frame();
        }
        let lay = layout(window, self.page);
        let ink_now = palette(self.d.dark);
        let colors = parallax::widgets::ActiveTheme::theme(&**cx).colors;
        let this = cx.entity();
        let s = window.scale_factor();

        // Background: paper, fine and major grid aligned on the widget's origin.
        let grid_origin = lay.widget;
        let dark = self.d.dark;
        let background = canvas(
            |_, _, _| {},
            move |bounds, _, window, _| {
                let ink = palette(dark);
                window.paint_quad(parallax::gpui::fill(bounds, ink.paper));
                let one = px(1. / s);
                let (ox, oy) = (f32::from(grid_origin.x), f32::from(grid_origin.y));
                let (w, h) = (f32::from(bounds.size.width), f32::from(bounds.size.height));
                let first = |o: f32| o - (o / 10.).floor() * 10.;
                let mut x = first(ox);
                while x < w {
                    let major = ((x - ox) / 10.).round() as i32 % 10 == 0;
                    let c = if major { ink.major } else { ink.fine };
                    hair(
                        window,
                        Bounds::new(point(px(x), px(0.)), size(one, px(h))),
                        c,
                    );
                    x += 10.;
                }
                let mut y = first(oy);
                while y < h {
                    let major = ((y - oy) / 10.).round() as i32 % 10 == 0;
                    let c = if major { ink.major } else { ink.fine };
                    hair(
                        window,
                        Bounds::new(point(px(0.), px(y)), size(px(w), one)),
                        c,
                    );
                    y += 10.;
                }
            },
        )
        .absolute()
        .size_full();

        let stage = div()
            .absolute()
            .left(lay.stage.origin.x)
            .top(lay.stage.origin.y)
            .w(lay.stage.size.width)
            .h(lay.stage.size.height)
            .rounded(px(22.))
            .bg(colors.surface);

        let hook_target = this.downgrade();
        let hook = move |parts: &[Part], _: &mut Window, cx: &mut App| {
            let parts = parts.to_vec();
            let _ = hook_target.update(cx, |h, _| h.parts = parts);
        };
        // Page → its widget, with the harness's live tuning as an instance override (metrics come from the theme).
        let widget = match self.page {
            Page::Switch => ElasticSwitch::new(&self.switch)
                .label(SWITCH_LABEL)
                .width(WIDGET_W)
                .tuning(self.d.switch_tuning)
                .on_parts(hook)
                .into_any_element(),
            Page::Slider | Page::Glass => ElasticSlider::new(&self.slider)
                .width(WIDGET_W)
                .tuning(self.d.tuning)
                .on_parts(hook)
                .into_any_element(),
        };
        let slider = div()
            .absolute()
            .left(lay.widget.x)
            .top(lay.widget.y)
            .child(widget);

        // Overlay: onion skin, centre lines, guides, bounds, marks, measure crosshair; records frame times.
        let overlay_target = this.clone();
        let data = self.d.clone();
        let onion: Vec<Vec<Part>> = match (&self.d.mode, self.d.show.onion) {
            (Mode::Replay { rec, t, .. }, true) => {
                let period = rec.period();
                let times: Vec<f64> = (1..=6)
                    .rev()
                    .map(|k| *t - k as f64 * period)
                    .filter(|x| *x >= rec.t0())
                    .collect();
                rec.models_at(&times)
                    .iter()
                    .map(|m| self.parts_of(m, window, cx))
                    .collect()
            }
            _ => Vec::new(),
        };
        let overlay = canvas(
            |_, _, _| {},
            move |bounds, _, window, cx| {
                let ink = palette(data.dark);
                let one = px(1. / s);
                let o = lay.widget;
                let recording = matches!(data.mode, Mode::Recording { .. });
                let parts = overlay_target.update(cx, |h, cx| {
                    let now = h.live_clock(cx).now();
                    if let Mode::Recording { frames, .. } = &mut h.d.mode {
                        frames.push(now);
                    }
                    h.parts.clone()
                });
                if recording {
                    window.request_animation_frame();
                }
                // Onion skin: earlier frames' thumb and bubble outlines, older fainter.
                let n = onion.len();
                for (i, parts) in onion.iter().enumerate() {
                    let alpha = 0.15 + 0.5 * (i + 1) as f32 / n.max(1) as f32;
                    for part in parts
                        .iter()
                        .filter(|p| matches!(p.name, "thumb" | "bubble" | "knob"))
                    {
                        if part.opacity <= 0. {
                            continue;
                        }
                        let b = Bounds::new(
                            point(px(part.bounds.origin.x / s), px(part.bounds.origin.y / s)),
                            size(
                                px(part.bounds.size.width / s),
                                px(part.bounds.size.height / s),
                            ),
                        );
                        window.paint_quad(
                            parallax::gpui::outline(
                                b,
                                ink.guide.opacity(alpha),
                                Default::default(),
                            )
                            .corner_radii(px(part
                                .bounds
                                .size
                                .height
                                .min(part.bounds.size.width)
                                / 2.
                                / s)),
                        );
                    }
                }
                if data.show.centre {
                    let c = lay.canvas.center();
                    let snap = |v: Pixels| px((f32::from(v) * s).round() / s);
                    hair(
                        window,
                        Bounds::new(
                            point(snap(c.x), lay.canvas.origin.y),
                            size(one, lay.canvas.size.height),
                        ),
                        ink.centre.opacity(0.5),
                    );
                    hair(
                        window,
                        Bounds::new(
                            point(lay.canvas.origin.x, snap(c.y)),
                            size(lay.canvas.size.width, one),
                        ),
                        ink.centre.opacity(0.5),
                    );
                    // The track's centre line, across the canvas.
                    if let Some(rail) = parts.iter().find(|p| matches!(p.name, "rail" | "track")) {
                        let cy = (rail.bounds.origin.y + rail.bounds.size.height / 2.) / s;
                        hair(
                            window,
                            Bounds::new(
                                point(lay.canvas.origin.x, px(cy)),
                                size(lay.canvas.size.width, one),
                            ),
                            ink.guide.opacity(0.35),
                        );
                    }
                    if let Some(thumb) = parts.iter().find(|p| matches!(p.name, "thumb" | "knob")) {
                        let cx_ = (thumb.bounds.origin.x + thumb.bounds.size.width / 2.) / s;
                        hair(
                            window,
                            Bounds::new(
                                point(px(cx_), lay.stage.origin.y),
                                size(one, lay.stage.size.height),
                            ),
                            ink.guide.opacity(0.35),
                        );
                    }
                }
                for g in &data.canvas.guides {
                    match g {
                        Guide::Vertical(x) => {
                            hair(
                                window,
                                Bounds::new(
                                    point(o.x + px(*x), px(0.)),
                                    size(one, bounds.size.height),
                                ),
                                ink.guide,
                            );
                            text(
                                window,
                                cx,
                                point(o.x + px(*x + 3.), px(RULER + 2.)),
                                &format!("{}", (x * s).round()),
                                10.,
                                ink.guide,
                            );
                        }
                        Guide::Horizontal(y) => {
                            hair(
                                window,
                                Bounds::new(
                                    point(px(0.), o.y + px(*y)),
                                    size(bounds.size.width, one),
                                ),
                                ink.guide,
                            );
                            text(
                                window,
                                cx,
                                point(px(RULER + 2.), o.y + px(*y + 2.)),
                                &format!("{}", (y * s).round()),
                                10.,
                                ink.guide,
                            );
                        }
                    }
                }
                if data.show.bounds {
                    let issues = timeline::check(&parts);
                    for part in parts.iter().filter(|p| p.opacity > 0.) {
                        let bad = issues.iter().any(|i| i.starts_with(part.name));
                        let b = Bounds::new(
                            point(px(part.bounds.origin.x / s), px(part.bounds.origin.y / s)),
                            size(
                                px(part.bounds.size.width / s),
                                px(part.bounds.size.height / s),
                            ),
                        );
                        let c = if bad { ink.bad } else { ink.ok };
                        // One device pixel outside the part, so its own edge pixels stay visible.
                        let b = b.dilate(one);
                        window.paint_quad(parallax::gpui::outline(
                            b,
                            c.opacity(0.9),
                            Default::default(),
                        ));
                    }
                }
                for mark in &data.canvas.marks {
                    paint_mark(window, cx, o, mark, &ink);
                }
                if let Drag::Mark(mark) = &data.drag {
                    paint_mark(window, cx, o, mark, &ink);
                }
                if let Some((at, typed)) = &data.typing {
                    paint_mark(
                        window,
                        cx,
                        o,
                        &Mark::Text {
                            at: *at,
                            text: format!("{typed}|"),
                        },
                        &ink,
                    );
                }
                if let (Tool::Measure, Some(p)) = (data.tool, data.cursor)
                    && lay.canvas.contains(&p)
                {
                    let snap = |v: Pixels| px((f32::from(v) * s).floor() / s);
                    let (x, y) = (snap(p.x), snap(p.y));
                    hair(
                        window,
                        Bounds::new(
                            point(x, lay.canvas.origin.y),
                            size(one, lay.canvas.size.height),
                        ),
                        ink.tick.opacity(0.6),
                    );
                    hair(
                        window,
                        Bounds::new(
                            point(lay.canvas.origin.x, y),
                            size(lay.canvas.size.width, one),
                        ),
                        ink.tick.opacity(0.6),
                    );
                    let rel = (f32::from(x - o.x) * s, f32::from(y - o.y) * s);
                    text(
                        window,
                        cx,
                        point(x + px(8.), y + px(6.)),
                        &format!("{:.0}, {:.0} dp", rel.0, rel.1),
                        11.,
                        ink.text,
                    );
                }
            },
        )
        .absolute()
        .size_full();

        // Catches the pointer over the canvas when a drawing or measuring tool is on.
        let catcher = (self.d.tool != Tool::Interact).then(|| {
            div()
                .id("catcher")
                .absolute()
                .left(lay.canvas.origin.x)
                .top(lay.canvas.origin.y)
                .w(lay.canvas.size.width)
                .h(lay.canvas.size.height)
                .occlude()
                .on_mouse_down(MouseButton::Left, cx.listener(Self::canvas_down))
        });

        if self.d.show.loupe
            && matches!(self.pixels, Some((_, true)) | None)
            && self.twin.is_some()
            && !self.live_model(cx).moving()
        {
            self.refresh_pixels(window, cx);
        }
        let rulers = self.rulers(lay, &ink_now, cx);
        let side = self.side_panel(&ink_now, window.scale_factor(), cx);
        let bottom = self.timeline_panel(&ink_now, window, cx);
        let loupe = self.loupe(&ink_now);

        div()
            .id("harness")
            .track_focus(&self.focus)
            .size_full()
            .relative()
            .on_key_down(cx.listener(Self::key))
            .on_mouse_move(cx.listener(Self::mouse_move))
            .on_mouse_up(MouseButton::Left, cx.listener(Self::mouse_up))
            .child(background)
            .child(stage)
            .child(slider)
            .child(overlay)
            .children(catcher)
            .children(rulers)
            .child(side)
            .child(bottom)
            .children(loupe)
            .into_any_element()
    }
}

impl Harness {
    fn rulers(
        &self,
        lay: Layout,
        ink: &Ink,
        cx: &mut Context<Self>,
    ) -> [parallax::gpui::AnyElement; 3] {
        let dark = self.d.dark;
        let cursor = self.d.cursor;
        let ruler = move |vertical: bool| {
            canvas(
                |_, _, _| {},
                move |bounds, _, window, cx| {
                    let ink = palette(dark);
                    let s = window.scale_factor();
                    window.paint_quad(parallax::gpui::fill(bounds, ink.ruler));
                    let one = px(1. / s);
                    let origin = if vertical { lay.widget.y } else { lay.widget.x };
                    let (start, len) = if vertical {
                        (f32::from(bounds.origin.y), f32::from(bounds.size.height))
                    } else {
                        (f32::from(bounds.origin.x), f32::from(bounds.size.width))
                    };
                    let o = f32::from(origin);
                    let mut v = o - ((o - start) / 10.).floor() * 10.;
                    while v < start + len {
                        let n = ((v - o) / 10.).round() as i32;
                        let tick = if n % 10 == 0 {
                            14.
                        } else if n % 5 == 0 {
                            9.
                        } else {
                            5.
                        };
                        let b = if vertical {
                            Bounds::new(point(px(RULER - tick), px(v)), size(px(tick), one))
                        } else {
                            Bounds::new(point(px(v), px(RULER - tick)), size(one, px(tick)))
                        };
                        hair(window, b, ink.tick);
                        if n % 10 == 0 {
                            let label = format!("{}", ((v - o) * s).round());
                            let at = if vertical {
                                point(px(1.), px(v + 2.))
                            } else {
                                point(px(v + 3.), px(0.))
                            };
                            text(window, cx, at, &label, 9., ink.text);
                        }
                        v += 10.;
                    }
                    if let Some(p) = cursor {
                        let b = if vertical {
                            Bounds::new(point(px(0.), p.y), size(px(RULER), one))
                        } else {
                            Bounds::new(point(p.x, px(0.)), size(one, px(RULER)))
                        };
                        hair(window, b, ink.mark);
                    }
                },
            )
            .size_full()
        };
        let top = div()
            .id("ruler-top")
            .absolute()
            .left(px(RULER))
            .top(px(0.))
            .w(lay.canvas.size.width + px(SIDE))
            .h(px(RULER))
            .child(ruler(false))
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|h, e, w, cx| h.ruler_down(false, e, w, cx)),
            )
            .into_any_element();
        let left = div()
            .id("ruler-left")
            .absolute()
            .left(px(0.))
            .top(px(RULER))
            .w(px(RULER))
            .h(lay.canvas.size.height + px(BOTTOM))
            .child(ruler(true))
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|h, e, w, cx| h.ruler_down(true, e, w, cx)),
            )
            .into_any_element();
        let corner = div()
            .id("ruler-corner")
            .absolute()
            .left(px(0.))
            .top(px(0.))
            .size(px(RULER))
            .bg(ink.ruler)
            .into_any_element();
        [top, left, corner]
    }

    fn side_panel(
        &self,
        ink: &Ink,
        scale: f32,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let small = |s: String| div().text_size(px(12.)).text_color(ink.text).child(s);
        let heading = |s: &str| {
            div()
                .mt(px(10.))
                .text_size(px(11.))
                .text_color(ink.tick)
                .child(s.to_uppercase())
        };
        let button = |id: SharedString, label: String, active: bool| {
            div()
                .id(id)
                .px(px(6.))
                .py(px(2.))
                .rounded(px(4.))
                .text_size(px(12.))
                .text_color(ink.text)
                .border_1()
                .border_color(if active { ink.guide } else { ink.edge })
                .child(label)
        };
        let tools = TOOLS.iter().map(|(tool, key, name)| {
            let tool = *tool;
            button(
                format!("tool-{key}").into(),
                format!("{name} ({})", key.to_uppercase()),
                self.d.tool == tool,
            )
            .on_click(cx.listener(move |h, _: &ClickEvent, _, cx| {
                h.d.tool = tool;
                cx.notify();
            }))
        });
        let toggles = [
            ("Bounds (B)", self.d.show.bounds, "b"),
            ("Centre lines (C)", self.d.show.centre, "c"),
            ("Loupe (Z)", self.d.show.loupe, "z"),
            ("Onion skin (K)", self.d.show.onion, "k"),
            ("Justify all (J)", self.d.show.justify, "j"),
            ("Dark (D)", self.d.dark, "d"),
            ("Disabled (X)", self.switch.read(cx).disabled, "x"),
        ]
        .map(|(label, on, key)| {
            button(format!("toggle-{key}").into(), label.into(), on).on_click(cx.listener(
                move |h, _: &ClickEvent, window, cx| {
                    match key {
                        "b" => h.d.show.bounds = !h.d.show.bounds,
                        "c" => h.d.show.centre = !h.d.show.centre,
                        "k" => h.d.show.onion = !h.d.show.onion,
                        "j" => h.d.show.justify = !h.d.show.justify,
                        "x" => h.toggle_disabled(cx),
                        "z" => {
                            h.d.show.loupe = !h.d.show.loupe;
                            if h.d.show.loupe {
                                h.refresh_pixels(window, cx);
                            }
                        }
                        _ => h.set_dark(!h.d.dark, cx),
                    }
                    cx.notify();
                },
            ))
        });
        let tuning = tuning_rows(self.page)
            .iter()
            .enumerate()
            .map(|(row, (name, get, ..))| {
                div()
                    .flex()
                    .items_center()
                    .gap(px(4.))
                    .child(
                        div()
                            .w(px(120.))
                            .text_size(px(12.))
                            .text_color(ink.text)
                            .child(*name),
                    )
                    .child(
                        div()
                            .w(px(60.))
                            .text_size(px(12.))
                            .text_color(ink.text)
                            .child(format!("{}", get(&self.d))),
                    )
                    .child(
                        button(format!("tune-{row}-").into(), "−".into(), false).on_click(
                            cx.listener(move |h, _: &ClickEvent, w, cx| h.tune(row, false, w, cx)),
                        ),
                    )
                    .child(
                        button(format!("tune-{row}+").into(), "+".into(), false).on_click(
                            cx.listener(move |h, _: &ClickEvent, w, cx| h.tune(row, true, w, cx)),
                        ),
                    )
            });
        let parts = self.parts.iter().filter(|p| p.opacity > 0.).map(|p| {
            let b = p.bounds;
            small(format!(
                "{:<12} x {:>6.1} y {:>6.1} w {:>5.1} h {:>5.1}",
                p.name, b.origin.x, b.origin.y, b.size.width, b.size.height
            ))
            .font_family("monospace")
        });
        let model = self.live_model(cx);
        let (rules, derived_rules) = self.rules(cx);
        let mut live_issues = timeline::check(&self.parts);
        live_issues.extend(timeline::derived(&rules, &self.parts, &model, scale));
        // Justify: the hovered part's geometry rows (all rows with J), each beside its live measured value; a row
        // that holds now and measures off its derived value is red.
        let hovered = self.d.cursor.and_then(|c| {
            let (x, y) = (f32::from(c.x) * scale, f32::from(c.y) * scale);
            self.parts
                .iter()
                .filter(|p| p.opacity > 0.)
                .filter(|p| {
                    let b = p.bounds;
                    x >= b.origin.x
                        && x <= b.origin.x + b.size.width
                        && y >= b.origin.y
                        && y <= b.origin.y + b.size.height
                })
                .min_by(|a, b| {
                    let area = |p: &&Part| p.bounds.size.width * p.bounds.size.height;
                    area(a).total_cmp(&area(b))
                })
                .map(|p| p.name)
        });
        let justify = rules
            .iter()
            .zip(derived_rules.iter())
            .filter(|(r, _)| self.d.show.justify || Some(r.part) == hovered)
            .map(|(r, derived)| {
                let got = measure(r, &self.parts, scale);
                let holds = model.applies(r);
                let off = holds && got.is_some_and(|g| (g - r.value).abs() > r.tolerance);
                // A value set away from its derived default is an override, shown as such (not an error); the
                // alignment rules still check it.
                let overridden = (r.value - derived.value).abs() > 1e-4;
                let measured = match (got, holds) {
                    (Some(g), true) => format!("measured {g:.2}"),
                    (Some(g), false) => format!("measured {g:.2} (not in force now)"),
                    (None, _) => "a number of the feel".into(),
                };
                div()
                    .py(px(3.))
                    .border_b_1()
                    .border_color(ink.edge)
                    .text_size(px(11.))
                    .text_color(if off {
                        hsla(0., 0.8, 0.55, 1.)
                    } else {
                        ink.text
                    })
                    .child(format!("{} · {}: {}", r.part, r.name, r.value))
                    .children(overridden.then(|| {
                        div()
                            .text_color(ink.guide)
                            .child(format!("override (derived: {})", derived.value))
                    }))
                    .child(div().child(r.formula))
                    .child(
                        div()
                            .text_color(if off {
                                hsla(0., 0.8, 0.55, 1.)
                            } else {
                                ink.tick
                            })
                            .child(r.reason),
                    )
                    .child(div().child(measured))
            })
            .collect::<Vec<_>>();
        let justify_title = match (self.d.show.justify, hovered) {
            (true, _) => "Geometry, every row (J)".to_string(),
            (false, Some(part)) => format!("Geometry: {part}"),
            (false, None) => "Geometry: hover a part, or J for all".to_string(),
        };
        let report = self.d.report.clone();
        let issues = report.iter().flat_map(|r| {
            r.issues
                .iter()
                .take(60)
                .enumerate()
                .map(|(i, issue)| {
                    let t = issue.t;
                    button(
                        format!("issue-{i}").into(),
                        format!("f {:.2}: {}", issue.frame, issue.text),
                        false,
                    )
                    .on_click(cx.listener(move |h, _: &ClickEvent, _, cx| h.seek(t, cx)))
                })
                .collect::<Vec<_>>()
        });
        div()
            .id("side")
            .absolute()
            .right(px(0.))
            .top(px(RULER))
            .w(px(SIDE))
            .bottom(px(0.))
            .bg(ink.panel)
            .border_l_1()
            .border_color(ink.edge)
            .p(px(12.))
            .flex()
            .flex_col()
            .gap(px(4.))
            .overflow_y_scroll()
            .child(
                div()
                    .text_size(px(14.))
                    .text_color(ink.text)
                    .child(format!("Widget: {} (elastic, neutral)", self.page.row().1)),
            )
            .child(heading("Widget (G cycles)"))
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .gap(px(4.))
                    .children(PAGES.map(|(page, name, ..)| {
                        button(
                            format!("page-{name}").into(),
                            name.into(),
                            self.page == page,
                        )
                        .on_click(cx.listener(
                            move |h, _: &ClickEvent, window, cx| h.set_page(page, window, cx),
                        ))
                    })),
            )
            .child(heading(&justify_title))
            .children(justify)
            .child(heading("Tools"))
            .child(div().flex().flex_wrap().gap(px(4.)).children(tools))
            .child(heading("Show"))
            .child(div().flex().flex_wrap().gap(px(4.)).children(toggles))
            .child(heading("Notes"))
            .child(
                div()
                    .flex()
                    .gap(px(4.))
                    .child(
                        button("send".into(), "Send (Ctrl+Enter)".into(), true)
                            .on_click(cx.listener(|h, _: &ClickEvent, w, cx| h.send(w, cx))),
                    )
                    .child(
                        button("undo".into(), "Undo (Del)".into(), false).on_click(cx.listener(
                            |h, _: &ClickEvent, _, cx| {
                                h.d.canvas.marks.pop();
                                h.save_canvas();
                                cx.notify();
                            },
                        )),
                    )
                    .child(
                        button("clear".into(), "Clear (Shift+Del)".into(), false).on_click(
                            cx.listener(|h, _: &ClickEvent, _, cx| {
                                h.d.canvas = Canvas::default();
                                h.save_canvas();
                                cx.notify();
                            }),
                        ),
                    ),
            )
            .child(small(self.d.status.clone()))
            .child(heading("Tuning (calm feel; a change shows as an override)"))
            .children(tuning)
            .child(heading("Parts, device px"))
            .children(parts)
            .child(small(if live_issues.is_empty() {
                "This frame: aligned".into()
            } else {
                format!("This frame: {}", live_issues.join("; "))
            }))
            .child(heading("Alignment report"))
            .children(self.d.reports.iter().map(|r| small(r.summary())))
            .child(small(report.as_ref().map_or(
                "Record (Space) or run a script (1-6, E all)".into(),
                |r| r.summary(),
            )))
            .children(issues)
    }

    fn timeline_panel(
        &self,
        ink: &Ink,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let view = window.viewport_size();
        let (status, rec) = match &self.d.mode {
            Mode::Live => ("LIVE".to_string(), None),
            Mode::Recording { frames, .. } => (format!("● REC  {} frames", frames.len()), None),
            Mode::Replay { rec, t, play } => (
                format!(
                    "{}  {}  frame {:.2} / {:.0}   t = {:.4} s   {:.1} ms/frame   speed {}×",
                    rec.name,
                    if play.is_some() { "▶" } else { "❚❚" },
                    rec.frame_of(*t),
                    rec.frame_count(),
                    *t - rec.t0(),
                    rec.period() * 1000.,
                    self.d.speed
                ),
                Some((rec.clone(), *t)),
            ),
        };
        let button = |id: &'static str, label: &str| {
            div()
                .id(id)
                .px(px(8.))
                .py(px(3.))
                .rounded(px(4.))
                .text_size(px(12.))
                .text_color(ink.text)
                .border_1()
                .border_color(ink.edge)
                .child(label.to_string())
        };
        let samples = self.d.samples.clone();
        // Page → graph series names: (body x, w, h, velocity), detail x.
        let names = match self.page {
            Page::Switch => (("knob x", "knob w", "knob h", "knob"), "colour x"),
            Page::Slider | Page::Glass => (("thumb x", "thumb w", "thumb h", "thumb"), "bubble x"),
        };
        let dark = self.d.dark;
        let bar = scrub_bar(window);
        let boxes = graphs(window);
        let draw = canvas(
            |_, _, _| {},
            move |_, _, window, cx| {
                let ink = palette(dark);
                let Some((rec, t)) = &rec else {
                    return;
                };
                let s = window.scale_factor();
                let one = px(1. / s);
                window.paint_quad(parallax::gpui::outline(bar, ink.edge, Default::default()));
                let frames = rec.frame_count().max(1.);
                let x_of = |f: f64| bar.origin.x + bar.size.width * (f / frames) as f32;
                // Ticks no closer than 4 px: quarter frames, frames, or every 10th, 100th, 1000th frame.
                let per_frame = f32::from(bar.size.width) / frames as f32;
                let step = [0.25f64, 1., 10., 100., 1000., 10000.]
                    .into_iter()
                    .find(|q| per_frame * *q as f32 >= 4.)
                    .unwrap_or(10000.);
                for i in 0..=(frames / step) as usize {
                    let f = i as f64 * step;
                    let h = if f.fract() == 0. { 10. } else { 4. };
                    hair(
                        window,
                        Bounds::new(
                            point(x_of(f), bar.origin.y + bar.size.height - px(h)),
                            size(one, px(h)),
                        ),
                        ink.tick.opacity(0.6),
                    );
                }
                let cur = x_of(rec.frame_of(*t));
                window.paint_quad(parallax::gpui::fill(
                    Bounds::new(
                        point(cur - px(1.), bar.origin.y),
                        size(px(2.), bar.size.height),
                    ),
                    ink.mark,
                ));
                // Graphs: (title, series (label, value of sample, colour)). Add a series as a row.
                type Series = (&'static str, fn(&Sample) -> f32);
                let (body, detail) = names;
                let rows: [(&str, Vec<Series>); 3] = [
                    (
                        "position (dp)",
                        vec![(body.0, |s| s.thumb_x), (detail, |s| s.bubble_x)],
                    ),
                    (
                        "size (dp)",
                        vec![(body.1, |s| s.thumb_w), (body.2, |s| s.thumb_h)],
                    ),
                    ("velocity (dp/s)", vec![(body.3, |s| s.velocity)]),
                ];
                let colours = [ink.guide, ink.mark];
                for (b, (title, series)) in boxes.iter().zip(rows.iter()) {
                    window.paint_quad(parallax::gpui::outline(*b, ink.edge, Default::default()));
                    text(
                        window,
                        cx,
                        point(b.origin.x + px(4.), b.origin.y + px(2.)),
                        title,
                        10.,
                        ink.text,
                    );
                    let all: Vec<f32> = series
                        .iter()
                        .flat_map(|(_, f)| samples.iter().map(f))
                        .collect();
                    let (lo, hi) = all
                        .iter()
                        .fold((f32::MAX, f32::MIN), |(lo, hi), v| (lo.min(*v), hi.max(*v)));
                    let span = (hi - lo).max(1e-3);
                    for (i, (label, f)) in series.iter().enumerate() {
                        // One column per pixel, its min and max: a long recording costs the graph's width.
                        let columns = (f32::from(b.size.width) as usize).max(1);
                        let mut cols: Vec<Option<(f32, f32)>> = vec![None; columns];
                        for smp in samples.iter() {
                            let k = ((rec.frame_of(smp.t) / frames) * columns as f64) as usize;
                            let v = f(smp);
                            let c = &mut cols[k.min(columns - 1)];
                            *c = Some(c.map_or((v, v), |(a, z)| (a.min(v), z.max(v))));
                        }
                        let y_of = |v: f32| {
                            b.origin.y
                                + px(16.)
                                + (b.size.height - px(22.)) * (1. - (v - lo) / span)
                        };
                        let points: Vec<_> = cols
                            .iter()
                            .enumerate()
                            .filter_map(|(k, c)| c.map(|c| (k, c)))
                            .flat_map(|(k, (a, z))| {
                                let x = b.origin.x + px(k as f32);
                                [point(x, y_of(a)), point(x, y_of(z))]
                            })
                            .collect();
                        polyline(window, &points, 1.5, colours[i % 2]);
                        text(
                            window,
                            cx,
                            point(
                                b.origin.x + px(4.) + px(70. * i as f32),
                                b.origin.y + b.size.height - px(14.),
                            ),
                            label,
                            10.,
                            colours[i % 2],
                        );
                    }
                    text(
                        window,
                        cx,
                        point(b.right() - px(70.), b.origin.y + px(2.)),
                        &format!("{lo:.1}…{hi:.1}"),
                        10.,
                        ink.text,
                    );
                    hair(
                        window,
                        Bounds::new(
                            point(
                                b.origin.x + b.size.width * (rec.frame_of(*t) / frames) as f32,
                                b.origin.y,
                            ),
                            size(one, b.size.height),
                        ),
                        ink.mark,
                    );
                }
            },
        )
        .absolute()
        .size_full();
        div()
            .id("timeline")
            .absolute()
            .left(px(RULER))
            .bottom(px(0.))
            .w(view.width - px(SIDE + RULER))
            .h(px(BOTTOM))
            .bg(ink.panel)
            .border_t_1()
            .border_color(ink.edge)
            .child(draw)
            .child(
                div()
                    .absolute()
                    .left(px(-RULER + 16.))
                    .top(px(8.))
                    .flex()
                    .items_center()
                    .gap(px(6.))
                    .child(
                        button("rec", "● Rec (Space)").on_click(
                            cx.listener(|h, _: &ClickEvent, w, cx| h.toggle_record(w, cx)),
                        ),
                    )
                    .child(
                        button("play", "▶ Play (P)")
                            .on_click(cx.listener(|h, _: &ClickEvent, _, cx| h.toggle_play(cx))),
                    )
                    .child(
                        button("prev", "◀ frame (,)").on_click(
                            cx.listener(|h, _: &ClickEvent, _, cx| h.step_frames(-1., cx)),
                        ),
                    )
                    .child(
                        button("next", "frame ▶ (.)").on_click(
                            cx.listener(|h, _: &ClickEvent, _, cx| h.step_frames(1., cx)),
                        ),
                    )
                    .child(
                        button("q", "¼ ▶ (>)").on_click(
                            cx.listener(|h, _: &ClickEvent, _, cx| h.step_frames(0.25, cx)),
                        ),
                    )
                    .child(button("slow", "Slow (S)").on_click(cx.listener(
                        |h, _: &ClickEvent, _, cx| {
                            const SPEEDS: [f64; 4] = [1., 0.25, 0.1, 0.05];
                            let at = SPEEDS.iter().position(|s| *s == h.d.speed).unwrap_or(0);
                            h.d.speed = SPEEDS[(at + 1) % SPEEDS.len()];
                            cx.notify();
                        },
                    )))
                    .children(
                        self.page
                            .scripts()
                            .iter()
                            .enumerate()
                            .map(|(i, (name, label))| {
                                let name: &'static str = name;
                                button(
                                    SCRIPT_IDS[i % SCRIPT_IDS.len()],
                                    &format!("{label} ({})", i + 1),
                                )
                                .on_click(cx.listener(
                                    move |h, _: &ClickEvent, w, cx| h.run_script(name, w, cx),
                                ))
                            }),
                    )
                    .child(
                        button("all", "Report all (E)")
                            .on_click(cx.listener(|h, _: &ClickEvent, w, cx| h.run_all(w, cx))),
                    )
                    .child(
                        button("live", "Live (Esc)")
                            .on_click(cx.listener(|h, _: &ClickEvent, _, cx| h.go_live(cx))),
                    )
                    .child(div().text_size(px(12.)).text_color(ink.text).child(status)),
            )
            .child(
                div()
                    .id("scrub")
                    .absolute()
                    .left(bar.origin.x - px(RULER))
                    .top(px(44.))
                    .w(bar.size.width)
                    .h(bar.size.height)
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(|h, e: &MouseDownEvent, w, cx| {
                            h.d.drag = Drag::Scrub;
                            h.scrub_to(e.position, w, cx);
                        }),
                    ),
            )
            .children(boxes.map(|b| {
                div()
                    .absolute()
                    .left(b.origin.x - px(RULER))
                    .top(b.origin.y - (view.height - px(BOTTOM)))
                    .w(b.size.width)
                    .h(b.size.height)
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(move |h, e: &MouseDownEvent, w, cx| {
                            h.d.drag = Drag::Scrub;
                            let mut p = e.position;
                            // A graph spans the scrub bar's frames over its own width.
                            let bar = scrub_bar(w);
                            let k = (p.x - b.origin.x) / b.size.width;
                            p.x = bar.origin.x + bar.size.width * k;
                            h.scrub_to(p, w, cx);
                        }),
                    )
            }))
    }

    fn loupe(&self, ink: &Ink) -> Option<impl IntoElement + use<>> {
        if !self.d.show.loupe {
            return None;
        }
        let p = self.d.cursor?;
        let (image, stale) = self.pixels.as_ref()?;
        const N: i32 = 11;
        const Z: f32 = 12.;
        let (cx0, cy0) = (f32::from(p.x).floor() as i32, f32::from(p.y).floor() as i32);
        let pixel = |x: i32, y: i32| -> Hsla {
            if x < 0 || y < 0 || x as u32 >= image.width() || y as u32 >= image.height() {
                return hsla(0., 0., 0., 1.);
            }
            let [r, g, b, _] = image.get_pixel(x as u32, y as u32).0;
            rgb(((r as u32) << 16) | ((g as u32) << 8) | b as u32).into()
        };
        let hex = {
            let [r, g, b, _] = if cx0 >= 0
                && cy0 >= 0
                && (cx0 as u32) < image.width()
                && (cy0 as u32) < image.height()
            {
                image.get_pixel(cx0 as u32, cy0 as u32).0
            } else {
                [0, 0, 0, 0]
            };
            format!(
                "#{r:02x}{g:02x}{b:02x}  ({cx0}, {cy0}){}",
                if *stale { "  stale" } else { "" }
            )
        };
        let grid = (0..N).map(|row| {
            div().flex().children((0..N).map(move |col| {
                let (x, y) = (cx0 + col - N / 2, cy0 + row - N / 2);
                let centre = col == N / 2 && row == N / 2;
                div()
                    .w(px(Z))
                    .h(px(Z))
                    .bg(pixel(x, y))
                    .border_1()
                    .border_color(if centre {
                        hsla(0., 1., 0.6, 1.)
                    } else {
                        hsla(0., 0., 0.5, 0.25)
                    })
            }))
        });
        let side = N as f32 * Z;
        let (lx, ly) = (p.x + px(24.), p.y + px(24.));
        Some(
            div()
                .absolute()
                .left(lx)
                .top(ly)
                .w(px(side + 8.))
                .bg(ink.panel)
                .border_1()
                .border_color(ink.guide)
                .p(px(4.))
                .flex()
                .flex_col()
                .children(grid)
                .child(
                    div()
                        .mt(px(4.))
                        .text_size(px(11.))
                        .text_color(ink.text)
                        .child(hex),
                ),
        )
    }
}
