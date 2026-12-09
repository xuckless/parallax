//! The icon set on the harness: every icon with its name (the whole Lucide set, searchable by name or alias), controls for size, stroke and colour, the keyline overlay
//! (24 grid, padding 2, keyshapes), and a scrubber and scripted motion for each morph pair. The "motion" here is the
//! morph value: Play retargets from where it is (an interruption never jumps).

use parallax::gpui::{
    AnyElement, App, AppContext as _, Context, Div, Entity, Hsla, InteractiveElement as _, IntoElement as _,
    MouseButton, ParentElement as _, Pixels, Point, Render, StatefulInteractiveElement as _, Styled as _, Window,
    div, px,
};
use parallax::icons::{self, ALIASES, ICONS, IconColor, IconOverride, IconStyle, LUCIDE_TAG, MORPHS, SIZE_LARGE};
use parallax::widgets::ActiveTheme as _;
use parallax::widgets::text_field::TextField;
use parallax::widgets::slider::elastic::{Clock, Measure, Part, Rule, Timed, When};

use crate::subject::{DynSubject, Path, PartsHook, Registered, Subject};

/// The stage, logical px.
const STAGE: (f32, f32) = (900., 640.);
/// Morph duration, s: Material medium 300 ms (the owner's calmer scale); going back is 20% faster (Encouraged #1).
const MORPH_TIME: f64 = 0.3;
const MORPH_BACK: f64 = 0.24;
/// Size steps: the three icon sizes, then two larger for inspection (4u steps).
const SIZES: [f32; 5] = [16., 20., 24., 32., 48.];
/// Stroke steps at the 24 grid: Lucide's 2 and the usual lighter and heavier ones.
const STROKES: [f32; 4] = [1., 1.5, 2., 2.5];

/// The morph value: which pair, where from, where to, since when. Plain data stepped by the clock.
#[derive(Clone, Debug, PartialEq)]
pub struct IconsModel {
    pub time: f64,
    pub pair: usize,
    pub from: f32,
    pub to: f32,
    pub since: f64,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum IconsInput {
    /// Go to the other end of pair `n` (from where it is now).
    Play(usize),
    /// Hold pair `n` at `t`.
    Scrub(usize, f32),
}

impl IconsModel {
    fn duration(&self) -> f64 {
        if self.to < self.from { MORPH_BACK } else { MORPH_TIME }
    }

    /// The morph value now: ease-out cubic (Encouraged #1) from `from` to `to`.
    pub fn value(&self) -> f32 {
        let k = ((self.time - self.since) / self.duration()).clamp(0., 1.) as f32;
        self.from + (self.to - self.from) * (1. - (1. - k).powi(3))
    }

    pub fn moving(&self) -> bool {
        self.time - self.since < self.duration()
    }

    pub fn advance_to(&mut self, t: f64) {
        self.time = t;
    }

    pub fn apply(&mut self, timed: Timed<IconsInput>) {
        self.time = timed.t;
        match timed.input {
            IconsInput::Play(pair) => {
                let now = if pair == self.pair { self.value() } else { 0. };
                self.pair = pair;
                self.from = now;
                self.to = if now >= 0.5 { 0. } else { 1. };
                self.since = timed.t;
            }
            IconsInput::Scrub(pair, t) => {
                *self = IconsModel { time: timed.t, pair, from: t, to: t, since: timed.t };
            }
        }
    }
}

struct IconsPage {
    model: IconsModel,
    clock: Clock,
    size: f32,
    stroke: f32,
    /// 0: the text colour, 1: primary, 2: danger.
    color: usize,
    overlay: bool,
    /// Filters the grid by name (Lucide names, Lucide aliases, Parallax's own names).
    search: Entity<TextField>,
}

impl IconsPage {
    fn over(&self, cx: &App) -> IconOverride {
        let c = &cx.theme().colors;
        IconOverride {
            size: Some(px(self.size)),
            stroke: Some(self.stroke),
            color: Some(match self.color {
                0 => IconColor::Fixed(c.foreground),
                1 => IconColor::Fixed(c.primary),
                _ => IconColor::Fixed(c.danger),
            }),
            ..Default::default()
        }
    }
}

/// A button-like label: selected is the primary colour (solid role, no opacity: Avoid #7).
fn chip(label: String, on: bool, cx: &App) -> Div {
    let c = &cx.theme().colors;
    div()
        .px(px(8.))
        .h(px(28.))
        .flex()
        .items_center()
        .rounded(px(6.))
        .text_size(px(12.))
        .bg(if on { c.primary } else { c.secondary })
        .text_color(if on { c.primary_foreground } else { c.secondary_foreground })
        .child(label)
}

/// The keylines over a `size` square: padding box (2 units in), the keyshapes (circle 20, square 18, tall 16 x 20,
/// wide 20 x 16: Lucide's), and the centre cross. Drawn as thin outlines for inspection only.
fn overlay(size: f32, line: Hsla) -> Div {
    let k = size / icons::GRID;
    let boxed = |w: f32, h: f32, round: bool| {
        let mut d = div()
            .absolute()
            .left(px((24. - w) / 2. * k))
            .top(px((24. - h) / 2. * k))
            .w(px(w * k))
            .h(px(h * k))
            .border_1()
            .border_color(line);
        if round {
            d = d.rounded_full();
        }
        d
    };
    div()
        .absolute()
        .size_full()
        .child(boxed(20., 20., false))
        .child(boxed(20., 20., true))
        .child(boxed(18., 18., false))
        .child(boxed(16., 20., false))
        .child(boxed(20., 16., false))
        .child(boxed(24., 0., false))
        .child(boxed(0., 24., false))
}

impl Render for IconsPage {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl parallax::gpui::IntoElement {
        if let Clock::Live(_) = self.clock {
                let now = self.clock.now();
                self.model.advance_to(now);
        }
        if self.model.moving() && matches!(self.clock, Clock::Live(_)) {
            window.request_animation_frame();
        }
        let colors = cx.theme().colors;
        let over = self.over(cx);
        let line = Hsla { a: 1., ..colors.danger };
        let size = self.size;

        let mut controls = div().flex().flex_wrap().gap(px(8.)).items_center();
        controls = controls.child(div().text_size(px(12.)).text_color(colors.foreground).child("size"));
        for s in SIZES {
            controls = controls.child(
                chip(format!("{s}"), self.size == s, cx)
                    .id(("size", s as usize))
                    .on_click(cx.listener(move |p, _, _, cx| {
                        p.size = s;
                        cx.notify();
                    })),
            );
        }
        controls = controls.child(div().text_size(px(12.)).text_color(colors.foreground).child("stroke"));
        for (i, s) in STROKES.into_iter().enumerate() {
            controls = controls.child(
                chip(format!("{s}"), self.stroke == s, cx).id(("stroke", i)).on_click(cx.listener(
                    move |p, _, _, cx| {
                        p.stroke = s;
                        cx.notify();
                    },
                )),
            );
        }
        controls = controls.child(div().text_size(px(12.)).text_color(colors.foreground).child("colour"));
        for (i, name) in ["text", "primary", "danger"].into_iter().enumerate() {
            controls = controls.child(chip(name.into(), self.color == i, cx).id(("color", i)).on_click(
                cx.listener(move |p, _, _, cx| {
                    p.color = i;
                    cx.notify();
                }),
            ));
        }
        controls = controls.child(chip("keylines".into(), self.overlay, cx).id("overlay").on_click(cx.listener(
            |p, _, _, cx| {
                p.overlay = !p.overlay;
                cx.notify();
            },
        )));

        // The morph row: a preview, a button per pair and a scrubber for the chosen one.
        let pair = MORPHS.get(self.model.pair).copied().unwrap_or(MORPHS[0]);
        let t = self.model.value();
        let mut row = div().flex().items_center().gap(px(12.));
        row = row.child(
            div()
                .relative()
                .size(px(96.))
                .flex()
                .items_center()
                .justify_center()
                .child(icons::Icon::morph(pair.a, pair.b, t).style(IconOverride { size: Some(px(96.)), ..over }))
                .when_overlay(self.overlay, || overlay(96., line)),
        );
        for (i, p) in MORPHS.iter().enumerate() {
            row = row.child(
                chip(format!("{} / {}", p.a, p.b), i == self.model.pair, cx).id(("pair", i)).on_click(cx.listener(
                    move |page, _, _, cx| {
                        let t = page.clock.now();
                        page.model.apply(Timed { t, input: IconsInput::Play(i) });
                        cx.notify();
                    },
                )),
            );
        }
        // The scrubber: 21 stops of 12 px (t = 0, 0.05 … 1); a press or a drag over a stop holds the pair there.
        let mut scrub = div().id("scrub").flex().h(px(28.)).items_center();
        for stop in 0..=20u32 {
            let v = stop as f32 / 20.;
            let set = move |page: &mut IconsPage, cx: &mut Context<IconsPage>| {
                let at = page.clock.now();
                let pair = page.model.pair;
                page.model.apply(Timed { t: at, input: IconsInput::Scrub(pair, v) });
                cx.notify();
            };
            scrub = scrub.child(
                div()
                    .id(("stop", stop as usize))
                    .w(px(12.))
                    .h(px(28.))
                    .flex()
                    .items_center()
                    .on_mouse_down(MouseButton::Left, cx.listener(move |p, _, _, cx| set(p, cx)))
                    .on_mouse_move(cx.listener(move |p, e: &parallax::gpui::MouseMoveEvent, _, cx| {
                        if e.pressed_button == Some(MouseButton::Left) {
                            set(p, cx);
                        }
                    }))
                    .child(div().w_full().h(px(if v <= t + 0.025 { 6. } else { 2. })).bg(if v <= t + 0.025 {
                        colors.primary
                    } else {
                        colors.secondary
                    })),
            );
        }
        row = row.child(scrub);

        // Every Lucide icon once under its own name; a search matches any name, aliases included.
        let query = self.search.read(cx).text().trim().to_lowercase();
        let names: Vec<&'static str> = ICONS
            .iter()
            .map(|row| row.name)
            .filter(|name| {
                if query.is_empty() {
                    ALIASES.binary_search_by(|(a, _)| a.cmp(name)).is_err()
                } else {
                    name.contains(query.as_str())
                }
            })
            .collect();
        let count = format!("{} icons, Lucide {LUCIDE_TAG}", names.len());
        let mut grid = div().flex().flex_wrap().gap(px(8.));
        for name in names {
            grid = grid.child(
                div()
                    .w(px(96.))
                    .flex()
                    .flex_col()
                    .items_center()
                    .gap(px(4.))
                    .child(
                        div()
                            .relative()
                            .size(px(size.max(SIZE_LARGE)))
                            .flex()
                            .items_center()
                            .justify_center()
                            .child(icons::icon(name).style(over))
                            .when_overlay(self.overlay, move || overlay(size.max(SIZE_LARGE), line)),
                    )
                    .child(div().text_size(px(10.)).text_color(colors.foreground).child(name)),
            );
        }
        div()
            .size_full()
            .p(px(12.))
            .flex()
            .flex_col()
            .gap(px(12.))
            .bg(colors.background)
            .text_color(colors.foreground)
            .child(controls)
            .child(row)
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(12.))
                    .child(div().w(px(300.)).child(self.search.clone()))
                    .child(div().text_size(px(12.)).child(count)),
            )
            .child(div().id("grid").flex_1().overflow_y_scroll().child(grid))
    }
}

trait WhenOverlay: Sized {
    fn when_overlay(self, on: bool, f: impl FnOnce() -> Div) -> Self;
}

impl WhenOverlay for Div {
    fn when_overlay(self, on: bool, f: impl FnOnce() -> Div) -> Self {
        if on { self.child(f()) } else { self }
    }
}

pub struct IconsSubject {
    page: Entity<IconsPage>,
}

pub fn new(_window: &mut Window, cx: &mut App) -> Box<dyn DynSubject> {
    parallax::widgets::text_field::bind_keys(cx);
    let search = cx.new(|cx| TextField::new("icon-search", cx).placeholder("Search icons by name"));
    Registered::boxed(IconsSubject {
        page: cx.new(|cx| {
            cx.observe(&search, |_, _, cx| cx.notify()).detach();
            IconsPage {
                model: IconsModel { time: 0., pair: 0, from: 0., to: 0., since: 0. },
                clock: Clock::Live(web_time::Instant::now()),
                size: SIZE_LARGE,
                stroke: icons::STROKE_AT_GRID,
                color: 0,
                overlay: false,
                search,
            }
        }),
    })
}

impl Subject for IconsSubject {
    type Model = IconsModel;
    type Input = IconsInput;

    fn name(&self) -> &'static str {
        "Icons"
    }
    fn size(&self) -> (f32, f32) {
        STAGE
    }
    fn scripts(&self) -> &'static [(&'static str, &'static str)] {
        &[
            ("plus-x", "Plus / x"),
            ("menu-x", "Menu / x"),
            ("chevron-down-chevron-up", "Chevron down / up"),
            ("arrow-right-check", "Arrow / check"),
            ("play-pause", "Play / pause"),
        ]
    }
    fn element(&self, _hook: PartsHook, _cx: &mut App) -> AnyElement {
        self.page.clone().into_any_element()
    }
    fn live(&self, cx: &App) -> IconsModel {
        self.page.read(cx).model.clone()
    }
    fn set_live(&self, model: IconsModel, clock: Clock, cx: &mut App) {
        self.page.update(cx, |p, cx| {
            p.model = model;
            p.clock = clock;
            cx.notify();
        });
    }
    fn clock(&self, cx: &App) -> Clock {
        self.page.read(cx).clock
    }
    fn journal(&self, _start: bool, _cx: &mut App) -> Vec<Timed<IconsInput>> {
        Vec::new()
    }
    fn time(m: &IconsModel) -> f64 {
        m.time
    }
    fn set_time(m: &mut IconsModel, t: f64) {
        m.time = t;
    }
    fn advance_to(m: &mut IconsModel, t: f64) {
        m.advance_to(t);
    }
    fn apply(m: &mut IconsModel, timed: Timed<IconsInput>) {
        m.apply(timed);
    }
    fn moving(m: &IconsModel) -> bool {
        m.moving()
    }
    fn applies(_rule: &Rule, _m: &IconsModel) -> bool {
        false
    }
    fn parts(&self, _m: &IconsModel, origin: Point<Pixels>, window: &Window, _cx: &App) -> Vec<Part> {
        let s = window.scale_factor();
        vec![Part {
            name: "stage",
            bounds: parallax::gpui::Bounds {
                origin: parallax::gpui::point(f32::from(origin.x) * s, f32::from(origin.y) * s),
                size: parallax::gpui::size(STAGE.0 * s, STAGE.1 * s),
            },
            opacity: 1.,
        }]
    }
    fn rules(&self, cx: &App) -> (Vec<Rule>, Vec<Rule>) {
        let dpr = 1.;
        let row = |r: icons::IconRule| Rule {
            part: "icon",
            name: r.name,
            value: r.value,
            tolerance: 0.01,
            formula: r.formula,
            reason: r.reason,
            when: When::Spec,
            measure: Measure::None,
        };
        let page = self.page.read(cx);
        let set = IconStyle {
            size: px(page.size),
            stroke: page.stroke,
            ..Default::default()
        };
        (
            icons::geometry(&set, dpr).into_iter().map(row).collect(),
            icons::geometry(&IconStyle::default(), dpr).into_iter().map(row).collect(),
        )
    }
    fn script(&self, name: &str, live: &IconsModel) -> (IconsModel, Path<IconsInput>) {
        // At rest at the pair's first drawing; Play at 0.1 s, back at 0.6 s (so the return speed shows).
        let pair = MORPHS.iter().position(|p| format!("{}-{}", p.a, p.b) == name).unwrap_or(live.pair);
        (
            IconsModel { time: 0., pair, from: 0., to: 0., since: 0. },
            vec![(0.1, IconsInput::Play(pair)), (0.6, IconsInput::Play(pair))],
        )
    }
    fn value(&self, cx: &App) -> String {
        format!("{:.2}", self.page.read(cx).model.value())
    }
}
