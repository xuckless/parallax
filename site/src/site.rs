//! Parallax's homepage, built with Parallax itself, after the owner's design: one stack of planes the visitor moves
//! through (heavy virtual scroll), things that strike like tubes, and movement that leaves ghosts.
//!
//! Frames: the page asks for an animation frame only while something moves ([`SiteView::busy`]); at rest it sleeps
//! on one timer until the next scheduled change (the hero's idle event or hold, the code tabs' auto-cycle, an idle
//! twitch), so an idle page costs no CPU.

use std::cell::Cell;
use std::rc::Rc;
use std::time::Duration;

use web_time::Instant;

use parallax::gpui::{
    AnyElement, Bounds, ContentMask, Context, Div, FocusHandle, FontWeight, KeyDownEvent,
    MouseButton, MouseDownEvent, MouseMoveEvent, Pixels, Role, ScrollEvent, Task, Toggled,
    TouchEvent, TouchPhase, Window, bounds, canvas, div, fill, point, prelude::*, px, size,
};
use parallax::motion::Curve;

use crate::brand::{mark_element, paint_sheared_bar, paint_wordmark, sheared_bar_element};
use crate::flicker::{Rng, TubeState, tempo_for};
use crate::fx::{
    AFTERIMAGE_MS, Band, EASE_ENTER, EASE_MOVE, ECHO_LAG_MS, FLIGHT_MS, Tear, afterimage_level,
    approach, echo_brightness, flight_at,
};
use crate::hero::{HeroLayout, HeroMode, HeroState, paint_z_labels};
use crate::logos::logo_element;
use crate::scroll::VirtualScroll;
use crate::tokens::{
    ASH, BLACK, CARBON, CHANGELOG_URL, CRATES_URL, DOCS_PAGE, DOCS_URL, FONT_MONO, FONT_SANS,
    GETTING_STARTED_URL, GITHUB_URL, GRAPHITE, LICENSE_URL, NARROW_WIDTH, NAV_HEIGHT, PRESETS_PAGE,
    SKILL_LINE, SKILL_PAGE, SPONSORS_URL, STEEL, TICKER_HEIGHT, WHITE, colour, colour_alpha,
};
use crate::ui::{
    HeadingFx, StackView, echo_heading, outlined_text, paint_label, px_btn, viewpoints_stack_canvas,
};

/// The page's planes, top to bottom. To add a section: a variant here, a row in [`SECTIONS`], a render arm.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Sec {
    Hero,
    Platforms,
    Viewpoints,
    Code,
    Features,
    Motion,
    Start,
    Foot,
}

/// Every section in page order with its nav label (empty: not in the nav). To add one: a row.
const SECTIONS: [(Sec, &str); 8] = [
    (Sec::Hero, ""),
    (Sec::Platforms, "Platforms"),
    (Sec::Viewpoints, "How it works"),
    (Sec::Code, "Code"),
    (Sec::Features, "Features"),
    (Sec::Motion, "Motion"),
    (Sec::Start, ""),
    (Sec::Foot, ""),
];
const N: usize = SECTIONS.len();

/// Nav tubes: the brand, the section links, Docs and GitHub.
const NAV_TUBES: usize = NAV_LINKS.len() + 3;

/// The nav's links: its sections, then Docs and GitHub.
const NAV_LINKS: [Sec; 5] = [
    Sec::Platforms,
    Sec::Viewpoints,
    Sec::Code,
    Sec::Features,
    Sec::Motion,
];

const TICKER: [&str; 8] = [
    "Desktop",
    "iOS",
    "Android",
    "Web",
    "Touch",
    "Apache 2.0",
    "Rust",
    "GPUI",
];

/// Platform rows: (name, subtitle, text). Platform logos show in the hero only (owner decision).
const PLATFORMS: [(&str, &str, &str); 5] = [
    (
        "Desktop",
        "macOS, Windows, Linux",
        "GPUI's home ground, upstream as it ships, plus touch and pen input.",
    ),
    (
        "iOS",
        "iPhone, iPad · iOS 17+",
        "Upstream's Metal renderer, gpui_apple, with an AccessKit adapter.",
    ),
    (
        "Android",
        "Phones, tablets · Android 9+",
        "A new backend on gpui_wgpu: Vulkan, with a GL fallback.",
    ),
    (
        "Web",
        "WebAssembly",
        "gpui_web on WebGPU, with a WebGL2 fallback and a semantics DOM for screen readers.",
    ),
    (
        "Touch",
        "Touchscreen laptops",
        "Desktop touch, added as small, gated patches and always compiled in.",
    ),
];

const LAYERS: [(&str, &str); 4] = [
    (
        "Your app",
        "Plain GPUI views and elements on one crate, parallax. No platform code.",
    ),
    (
        "GPUI",
        "Upstream wherever it already works: desktop, iOS, gestures, the web.",
    ),
    (
        "Parallax",
        "Add-on crates for the gaps: Android, desktop touch, accessibility adapters, widgets, motion, looks and build tooling.",
    ),
    (
        "Renderers",
        "Upstream only. Metal, Vulkan and WebGPU, with GL and WebGL2 to fall back on.",
    ),
];

/// Device tabs: (tab, where it runs, frame width, frame height).
const DEVICES: [(&str, &str, f32, f32); 3] = [
    ("Phone", "iOS, Android", 150.0, 296.0),
    ("Laptop", "macOS, Windows, Linux, touch", 420.0, 262.0),
    ("Browser", "Web, WebAssembly", 330.0, 236.0),
];
const TAB_W: f32 = 86.0;
const TAB_GAP: f32 = 28.0;

const CODE: &str = r#"use parallax::prelude::*;

struct Hello;

impl Render for Hello {
    fn render(
        &mut self,
        _: &mut Window,
        _: &mut Context<Self>,
    ) -> impl IntoElement {
        div()
            .size_full()
            .flex()
            .items_center()
            .justify_center()
            .child("Hello, World!")
    }
}

pub fn launch(cx: &mut App) {
    cx.activate(true);
}

pub fn open_window(cx: &mut App) {
    let _ = cx.open_window(WindowOptions::default(), |_, cx| {
        cx.new(|_| Hello)
    });
}

parallax::android_main!(launch, open_window);"#;

/// Feature blocks: (label, title, text). Claims follow docs/ (presets, material, hdr, native-ui, widgets, motion).
const FEATURES: [(&str, &str, &str); 8] = [
    (
        "parallax-presets",
        "Five looks",
        "Liquid27, Laptop Liquid27, Doors11, Matter and Donux: glass for phones and laptops, a layered acrylic desktop, a tonal Material-style look and a flat GNOME-style desktop, each a theme given as data over the same widgets. Change the look, keep the app.",
    ),
    (
        "Backdrop materials",
        "Glass",
        "Glass and frost drawn from what is behind, one shader with a row of parameters per look. Presses glow, popovers grow from their trigger, groups melt into one. It steps down to blur or a solid tint on weaker GPUs, slow frames and reduced transparency.",
    ),
    (
        "Brighter than white",
        "HDR",
        "Opt a window into a float surface and fills can pass SDR white: EDR on Apple, extended sRGB on Vulkan and WebGPU, scRGB on Direct3D 11. HDR images are tone mapped to the display. GL and WebGL2 stay SDR.",
    ),
    (
        "parallax-native-ui",
        "Native UI",
        "The OS's own alerts, action sheets, menus, date pickers and share sheets: one call each, the same on every OS.",
    ),
    (
        "parallax-widgets",
        "Widgets",
        "Buttons, toggles, sliders, fields, selects, menus, tabs, lists, dialogs, sheets and toasts. No fixed look: every part is stylable and the theme is data.",
    ),
    (
        "parallax-motion",
        "Motion",
        "Retargetable springs and curves, chains, hero flights and a page stack with each platform's transitions and back.",
    ),
    (
        "AccessKit",
        "Accessibility",
        "A live accessibility tree on every target, and a semantics DOM on the web: the headings and links on this page are real to a screen reader.",
    ),
    (
        "cargo-parallax",
        "One CLI",
        "parallax.toml in; Xcode and Gradle projects, packages and a static web build out. cargo parallax run android, ios, web or your desktop.",
    ),
];

const GHOST_WORDS: [&str; 5] = ["Desktop", "iOS", "Android", "Web", "Touch"];
const ECHO_CHOICES: [usize; 3] = [2, 4, 6];

const FINE_PRINT: &str = "Apple, Android, Windows, Linux and WebAssembly marks belong to their owners; shown to name the platforms Parallax runs on; no affiliation or endorsement.";

/// Footer links: (label, url). To add one: a row.
const FOOT_LINKS: [(&str, &str); 6] = [
    ("Docs", DOCS_URL),
    ("Getting started", GETTING_STARTED_URL),
    ("crates.io", CRATES_URL),
    ("Changelog", CHANGELOG_URL),
    ("Licence", LICENSE_URL),
    ("Sponsor", SPONSORS_URL),
];

/// The code tabs cycle on their own every 3.4 s until a visitor picks one.
const DEV_AUTO_MS: f32 = 3400.0;
/// Device frames resize in 420 ms; their two echoes start 60 and 120 ms later.
const DEV_MOVE_MS: f32 = 420.0;
/// Tab bar underline slides; echoes 55 and 110 ms later.
const SLIDE_MS: f32 = 260.0;

/// What an idle twitch can land on: a lit, on-screen tube.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Twitchable {
    Nav(usize),
    HeroLine(usize),
    Heading(Sec),
    Platform(usize),
    FootWord,
}

/// Section heights, measured as each lays out (estimates until then).
type Heights = Rc<[Cell<f32>; N]>;

/// A measured box in window coordinates: (left, top, width, height).
type Measured = Rc<Cell<[f32; 4]>>;

/// The code section's device frames resizing: from, to, when, and which tab the underline leaves.
#[derive(Clone, Copy)]
struct DevMove {
    from: (f32, f32),
    to: (f32, f32),
    from_tab: usize,
    start_ms: f32,
}

/// A replaced line still glowing as phosphor.
#[derive(Clone, Copy)]
struct Afterimage {
    text: &'static str,
    start_ms: f32,
}

/// The Ghosting demo's state.
struct Ghost {
    /// Which side the bar rests on (0 left, 1 right) and its flight: (from, to as 0..1 of the room, start).
    side: usize,
    flight: Option<(f32, f32, f32)>,
    echoes: usize,
    menu_open: bool,
    word: usize,
    afterimage: Option<Afterimage>,
    tear: Option<Tear>,
}

/// The Flicker demo's state: one tube per wordmark letter.
struct FlickerDemo {
    letters: [TubeState; 8],
    tear: Option<Tear>,
    colour: bool,
    toggled_ms: f32,
}

/// The Parallax demo's depth slider: value, where its knobs slide from, and drag state.
struct Depth {
    value: f32,
    from: (f32, f32),
    dragging: bool,
    track: Measured,
    focus: FocusHandle,
}

/// Main Parallax product homepage view.
pub struct SiteView {
    tube: u32,
    started_at: Instant,
    last_frame: Instant,
    now_ms: f32,
    /// Time that passed while something moved: drives the ticker, which stands still at rest.
    active_ms: f32,
    was_busy: bool,
    wake: Option<(f32, Task<()>)>,
    seeds: u32,

    vscroll: VirtualScroll,
    touch_last_y: Option<f32>,
    ptr_raw: [f32; 2],
    ptr_soft: [f32; 2],
    heights: Heights,
    ticker_w: Measured,

    nav_tubes: [TubeState; NAV_TUBES],
    menu_open: bool,

    hero: HeroState,
    hero_lit: bool,
    hero_tubes: [TubeState; 5],
    /// One strike per section (heading, lede, body); `None` until it first scrolls into view.
    section_tubes: [Option<[TubeState; 3]>; N],
    tears: [Option<Tear>; N],
    idle: Option<(Twitchable, TubeState)>,
    next_idle_ms: f32,
    idle_rng: Rng,

    hovered_plat: Option<(usize, TubeState)>,
    hot_layer: (usize, TubeState),

    dev: usize,
    dev_auto: bool,
    dev_switch_ms: f32,
    dev_move: DevMove,
    runs_after: Option<Afterimage>,
    runs_blink: TubeState,

    flicker: FlickerDemo,
    demo_hero: HeroState,
    depth: Depth,
    demo_stage: Measured,
    demo_ptr: [f32; 2],
    ghost: Ghost,
}

impl SiteView {
    pub fn new(tube: u32, reduced: bool, cx: &mut Context<Self>) -> Self {
        let now = Instant::now();
        let nav_tubes = std::array::from_fn(|i| {
            TubeState::strike(
                &format!("nav{i}"),
                0.0,
                150.0 + i as f32 * 90.0,
                1.0,
                true,
                reduced,
            )
        });
        let rest = (DEVICES[1].2, DEVICES[1].3);
        Self {
            tube,
            started_at: now,
            last_frame: now,
            now_ms: 0.0,
            active_ms: 0.0,
            was_busy: true,
            wake: None,
            seeds: 0,
            vscroll: VirtualScroll::default(),
            touch_last_y: None,
            ptr_raw: [0.0, 0.0],
            ptr_soft: [0.0, 0.0],
            heights: Rc::new(std::array::from_fn(|_| Cell::new(900.0))),
            ticker_w: Rc::new(Cell::new([0.0; 4])),
            nav_tubes,
            menu_open: false,
            hero: HeroState::new(HeroMode::Intro, tube, 14_000.0, reduced),
            hero_lit: reduced,
            hero_tubes: std::array::from_fn(|_| match reduced {
                true => TubeState::lit(),
                false => TubeState::dark(),
            }),
            section_tubes: std::array::from_fn(|_| None),
            tears: std::array::from_fn(|_| None),
            idle: None,
            next_idle_ms: 6000.0,
            idle_rng: Rng::seeded("idle"),
            hovered_plat: None,
            hot_layer: (0, TubeState::lit()),
            dev: 1,
            dev_auto: true,
            dev_switch_ms: 0.0,
            dev_move: DevMove {
                from: rest,
                to: rest,
                from_tab: 1,
                start_ms: -1e6,
            },
            runs_after: None,
            runs_blink: TubeState::lit(),
            flicker: FlickerDemo {
                letters: std::array::from_fn(|_| TubeState::lit()),
                tear: None,
                colour: true,
                toggled_ms: -1e6,
            },
            demo_hero: HeroState::new(HeroMode::Locked, tube, 0.0, reduced),
            depth: Depth {
                value: 160.0,
                from: (160.0, -1e6),
                dragging: false,
                track: Rc::new(Cell::new([0.0; 4])),
                focus: cx.focus_handle(),
            },
            demo_stage: Rc::new(Cell::new([0.0; 4])),
            demo_ptr: [0.0, 0.0],
            ghost: Ghost {
                side: 0,
                flight: None,
                echoes: 2,
                menu_open: false,
                word: 0,
                afterimage: None,
                tear: None,
            },
        }
    }

    fn seed(&mut self, prefix: &str) -> String {
        self.seeds += 1;
        format!("{prefix}{}", self.seeds)
    }

    /// Section tops in page px, from the measured heights.
    fn tops(&self) -> [f32; N] {
        let mut y = 0.0;
        std::array::from_fn(|i| {
            let top = y;
            y += self.heights[i].get();
            top
        })
    }

    fn total_h(&self) -> f32 {
        self.heights.iter().map(Cell::get).sum()
    }

    fn visible(&self, sec: Sec, vh: f32) -> bool {
        let i = sec as usize;
        let top = self.tops()[i];
        self.vscroll
            .is_visible(top, top + self.heights[i].get(), vh, 0.0)
    }

    fn scroll_to(&mut self, sec: Sec, reduced: bool) {
        let y = match sec {
            Sec::Hero => 0.0,
            _ => self.tops()[sec as usize] - 40.0,
        };
        self.vscroll.scroll_to(y, self.now_ms, 1400.0, reduced);
    }

    fn light_hero(&mut self, reduced: bool) {
        if self.hero_lit {
            return;
        }
        self.hero_lit = true;
        let mut r = Rng::seeded("hero");
        for (i, tube) in self.hero_tubes.iter_mut().enumerate() {
            let delay = i as f32 * 90.0 + r.next_f32() * 220.0;
            *tube = TubeState::strike(&format!("hero{i}"), self.now_ms, delay, 1.0, true, reduced);
        }
        if !reduced {
            self.tears[0] = Some(Tear::new("h1", self.now_ms + 60.0, 2));
        }
    }

    fn switch_dev(&mut self, next: usize, reduced: bool) {
        if next == self.dev {
            return;
        }
        let now = self.now_ms;
        if !reduced {
            self.runs_after = Some(Afterimage {
                text: DEVICES[self.dev].1,
                start_ms: now,
            });
        }
        self.dev_move = DevMove {
            from: self.dev_size(0, now),
            to: (DEVICES[next].2, DEVICES[next].3),
            from_tab: self.dev,
            start_ms: now,
        };
        self.dev = next;
        self.dev_switch_ms = now;
        self.runs_blink = TubeState::blink(now, 0.0, reduced);
    }

    /// Device frame `echo` (0 the frame, 1 and 2 its echoes) at `now`.
    fn dev_size(&self, echo: usize, now: f32) -> (f32, f32) {
        let m = self.dev_move;
        let p = EASE_MOVE
            .transform(((now - m.start_ms - echo as f32 * 60.0) / DEV_MOVE_MS).clamp(0.0, 1.0));
        (
            m.from.0 + (m.to.0 - m.from.0) * p,
            m.from.1 + (m.to.1 - m.from.1) * p,
        )
    }

    fn set_depth(&mut self, value: f32) {
        let v = ((value / 4.0).round() * 4.0).clamp(0.0, 320.0);
        if v != self.depth.value {
            self.depth.from = (self.depth.value, self.now_ms);
            self.depth.value = v;
        }
    }

    fn drag_depth(&mut self, x: f32) {
        let [l, _, w, _] = self.depth.track.get();
        if w > 0.0 {
            self.set_depth((x - l) / w * 320.0);
        }
    }

    /// The depth knob (echo 0) and its two echoes as 0..1: they catch up 220 and 360 ms late; a held knob follows
    /// the pointer exactly.
    fn depth_knob(&self, echo: usize) -> f32 {
        let ms = [120.0, 220.0, 360.0][echo];
        let p = EASE_ENTER.transform(((self.now_ms - self.depth.from.1) / ms).clamp(0.0, 1.0));
        let p = if self.depth.dragging && echo == 0 {
            1.0
        } else {
            p
        };
        (self.depth.from.0 + (self.depth.value - self.depth.from.0) * p) / 320.0
    }

    /// Strike the demo wordmark letter by letter in a seeded shuffle.
    fn strike_word(&mut self, reduced: bool) {
        let seed = self.seed("s");
        let mut r = Rng::seeded(&seed);
        let mut order: [usize; 8] = std::array::from_fn(|i| i);
        for i in (1..8).rev() {
            order.swap(i, (r.next_f32() * (i + 1) as f32) as usize % (i + 1));
        }
        for (k, li) in order.into_iter().enumerate() {
            let delay = k as f32 * 90.0 + r.next_f32() * 80.0;
            self.flicker.letters[li] = TubeState::strike(
                &format!("{seed}{li}"),
                self.now_ms,
                delay,
                1.0,
                self.flicker.colour,
                reduced,
            );
        }
    }

    /// Whether anything on the page moves now (then it asks for the next frame).
    fn busy(&self, vh: f32, reduced: bool) -> bool {
        let now = self.now_ms;
        let tubes = self
            .nav_tubes
            .iter()
            .chain(self.hero_tubes.iter())
            .chain(self.section_tubes.iter().flatten().flatten())
            .chain(self.flicker.letters.iter())
            .chain([&self.runs_blink, &self.hot_layer.1])
            .chain(self.hovered_plat.iter().map(|(_, t)| t))
            .chain(self.idle.iter().map(|(_, t)| t))
            .any(|t| t.is_running(now));
        let tears = self
            .tears
            .iter()
            .chain([&self.flicker.tear, &self.ghost.tear])
            .flatten()
            .any(|t| t.is_running(now));
        let ghost =
            self.ghost.flight.is_some_and(|(.., s)| {
                now - s < FLIGHT_MS + ECHO_LAG_MS * self.ghost.echoes as f32
            }) || self
                .ghost
                .afterimage
                .is_some_and(|a| now - a.start_ms < 700.0);
        let code = now - self.dev_move.start_ms < DEV_MOVE_MS + 120.0
            || self
                .runs_after
                .is_some_and(|a| now - a.start_ms < AFTERIMAGE_MS);
        let controls = now - self.depth.from.1 < 360.0 || now - self.flicker.toggled_ms < 400.0;
        let pointer = (self.ptr_raw[0] - self.ptr_soft[0]).abs()
            + (self.ptr_raw[1] - self.ptr_soft[1]).abs()
            > 1e-3;
        let hero = self.visible(Sec::Hero, vh) && !self.hero.settled();
        let demo = self.visible(Sec::Motion, vh) && !self.demo_hero.settled();
        tubes
            || tears
            || ghost
            || code
            || controls
            || (pointer && !reduced)
            || hero
            || demo
            || !self.vscroll.at_rest()
    }

    /// Advance every clock to now.
    fn tick(&mut self, vw: f32, vh: f32, reduced: bool) {
        let now = Instant::now();
        let real_dt = now.duration_since(self.last_frame).as_secs_f32() * 1000.0;
        // A page that slept on a timer catches its clocks up in one step; a moving one moves at most 50 ms a frame.
        let dt = match self.was_busy {
            true => real_dt.clamp(1.0, 50.0),
            false => real_dt.clamp(1.0, 60_000.0),
        };
        self.last_frame = now;
        self.now_ms = now.duration_since(self.started_at).as_secs_f32() * 1000.0;
        if self.was_busy {
            self.active_ms += dt;
        }
        let step = dt.min(50.0);

        self.vscroll.set_bounds(self.total_h(), vh);
        self.vscroll.tick(step, self.now_ms, reduced);
        if self.vscroll.current > 30.0 && self.hero.skip() {
            self.light_hero(reduced);
        }
        for k in 0..2 {
            self.ptr_soft[k] = approach(self.ptr_soft[k], self.ptr_raw[k], 0.08, step);
        }

        if self.visible(Sec::Hero, vh) {
            let sp = self.vscroll.current / vh.max(1.0);
            if self.hero.tick(dt, self.ptr_soft, sp, vw, reduced) {
                self.light_hero(reduced);
            }
        }
        if self.visible(Sec::Motion, vh) {
            let p = self.demo_ptr;
            self.demo_hero
                .tick(step, [p[0] * 2.2, p[1] * 2.0], 0.0, vw * 0.45, reduced);
        }

        // Sections stay dark until they first scroll into view; fast scrollers get shorter strikes.
        let tops = self.tops();
        let tempo = tempo_for(self.vscroll.velocity.abs());
        for i in 1..N {
            let threshold = tops[i] + (self.heights[i].get() * 0.12).min(120.0);
            if self.section_tubes[i].is_none() && self.vscroll.current + vh >= threshold {
                let mut r = Rng::seeded(&format!("sec{i}"));
                let now = self.now_ms;
                self.section_tubes[i] = Some(std::array::from_fn(|k| {
                    let delay = (k as f32 * 60.0 + r.next_f32() * 220.0) * tempo;
                    TubeState::strike(&format!("sec{i}{k}"), now, delay, tempo, true, reduced)
                }));
                if tempo > 0.5 && !reduced {
                    self.tears[i] = Some(Tear::new(format!("h2{i}"), now + 650.0, 2));
                }
            }
        }

        if self.dev_auto
            && self.visible(Sec::Code, vh)
            && self.now_ms - self.dev_switch_ms >= DEV_AUTO_MS
        {
            self.switch_dev((self.dev + 1) % DEVICES.len(), reduced);
        }

        // Idle twitches: every 4–9 s one lit, on-screen tube flickers.
        if !reduced && self.now_ms >= self.next_idle_ms {
            self.next_idle_ms = self.now_ms + 4000.0 + self.idle_rng.next_f32() * 5000.0;
            let pool = self.twitchable(vh);
            if !pool.is_empty() {
                let pick =
                    pool[(self.idle_rng.next_f32() * pool.len() as f32) as usize % pool.len()];
                let seed = self.seed("tw");
                self.idle = Some((pick, TubeState::twitch(&seed, self.now_ms, reduced)));
            }
        }
    }

    /// The lit tubes on screen an idle twitch may pick.
    fn twitchable(&self, vh: f32) -> Vec<Twitchable> {
        let mut pool: Vec<Twitchable> = (0..NAV_TUBES).map(Twitchable::Nav).collect();
        if self.hero_lit && self.visible(Sec::Hero, vh) {
            pool.extend([Twitchable::HeroLine(0), Twitchable::HeroLine(1)]);
        }
        for (sec, _) in SECTIONS.iter().skip(1) {
            if self.section_tubes[*sec as usize].is_some() && self.visible(*sec, vh) {
                pool.push(match sec {
                    Sec::Foot => Twitchable::FootWord,
                    _ => Twitchable::Heading(*sec),
                });
                if *sec == Sec::Platforms {
                    pool.extend((0..PLATFORMS.len()).map(Twitchable::Platform));
                }
            }
        }
        pool
    }

    fn idle_level(&self, target: Twitchable) -> f32 {
        match &self.idle {
            Some((t, tube)) if *t == target => tube.eval(self.now_ms).0,
            _ => 1.0,
        }
    }

    /// When the page next has to wake, in ms from now (none: only input wakes it).
    fn next_wake(&self, vh: f32, reduced: bool) -> Option<f32> {
        let mut wakes: Vec<f32> = Vec::new();
        if self.visible(Sec::Hero, vh) {
            wakes.extend(self.hero.wake_in(reduced));
        }
        if self.dev_auto && self.visible(Sec::Code, vh) {
            wakes.push(self.dev_switch_ms + DEV_AUTO_MS - self.now_ms);
        }
        if !reduced {
            wakes.push(self.next_idle_ms - self.now_ms);
        }
        wakes.into_iter().map(|w| w.max(1.0)).reduce(f32::min)
    }

    fn schedule_wake(&mut self, ms: f32, cx: &mut Context<Self>) {
        let at = self.now_ms + ms;
        if self
            .wake
            .as_ref()
            .is_some_and(|(when, _)| (when - at).abs() < 5.0)
        {
            return;
        }
        let task = cx.spawn(async move |this, cx| {
            cx.background_executor()
                .timer(Duration::from_millis(ms as u64))
                .await;
            let _ = this.update(cx, |_, cx| cx.notify());
        });
        self.wake = Some((at, task));
    }

    fn section_level(&self, sec: Sec, k: usize) -> (f32, Option<u32>) {
        match &self.section_tubes[sec as usize] {
            None => (0.0, None),
            Some(tubes) => {
                let (a, tint) = tubes[k].eval(self.now_ms);
                (a, tint.then_some(self.tube))
            }
        }
    }

    fn tear_bands(&self, i: usize) -> Vec<Band> {
        self.tears[i]
            .as_ref()
            .map(|t| t.bands_at(self.now_ms))
            .unwrap_or_default()
    }

    fn heading(&self, sec: Sec, lines: &[&'static str], vw: f32, vy: f32) -> AnyElement {
        let (alpha, tint) = self.section_level(sec, 0);
        let alpha = alpha * self.idle_level(Twitchable::Heading(sec));
        let bands = self.tear_bands(sec as usize);
        echo_heading(
            ("h2", sec as usize),
            lines,
            (vw * 0.084).clamp(34.0, 124.0),
            2,
            HeadingFx {
                motion: (self.ptr_soft[0], vy),
                alpha,
                tint,
                tear: &bands,
                tube: self.tube,
            },
        )
    }

    fn lede(&self, sec: Sec, text: &'static str, vw: f32) -> Div {
        let (alpha, tint) = self.section_level(sec, 1);
        let size = (vw * 0.017).clamp(18.0, 24.0);
        div()
            .mt(px(28.0))
            .max_w(px(640.0))
            .font_family(FONT_SANS)
            .text_size(px(size))
            .line_height(px(size * 1.25))
            .text_color(colour_alpha(tint.unwrap_or(ASH), alpha))
            .child(text)
    }

    /// A section's plane: at most 1440 px wide, with the design's top padding.
    fn plane(&self, sec: Sec, vw: f32, pad: f32) -> Div {
        div()
            .w_full()
            .max_w(px(1440.0))
            .mx_auto()
            .pt(px((vw * 0.13).clamp(96.0, 190.0)))
            .px(px(pad))
            .flex()
            .flex_col()
            .when(sec == Sec::Foot, |d| d.pb(px(40.0)))
    }

    fn render_hero(
        &self,
        vw: f32,
        hero_h: f32,
        pad: f32,
        reduced: bool,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let narrow = vw < NARROW_WIDTH;
        let free = hero_h - NAV_HEIGHT - TICKER_HEIGHT;
        let layout = match narrow {
            true => HeroLayout {
                cx: vw * 0.46,
                cy: NAV_HEIGHT + free * 0.29,
                size: (vw * 0.6).min(free * 0.36),
                top: NAV_HEIGHT,
                bottom: TICKER_HEIGHT,
            },
            false => HeroLayout {
                cx: vw * 0.71,
                cy: NAV_HEIGHT + free * 0.47,
                size: (free * 0.6).min(vw * 0.33),
                top: NAV_HEIGHT,
                bottom: TICKER_HEIGHT,
            },
        };
        let sp = self.vscroll.current / hero_h.max(1.0);
        let floating = self.hero.floating_logos(vw, hero_h, layout, sp, reduced);
        let view = cx.entity().clone();
        let stage = div()
            .id("hero-stage")
            .absolute()
            .inset_0()
            .aria_hidden(true)
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|this, _, _, cx| {
                    this.hero.trigger_flyaway();
                    cx.notify();
                }),
            )
            .child(
                canvas(
                    |_, _, _| (),
                    move |b, _, window, cx| {
                        let labels = view
                            .read(cx)
                            .hero
                            .paint(window, b, layout, sp, 160.0, reduced);
                        paint_z_labels(window, cx, &labels);
                    },
                )
                .size_full(),
            )
            .children(floating.into_iter().map(|fl| {
                let half = fl.size * 0.5;
                div()
                    .absolute()
                    .left(px(fl.cx - half))
                    .top(px(fl.cy - half))
                    .size(px(fl.size))
                    .child(logo_element(fl.id, fl.size, fl.hex, fl.alpha))
                    .children(fl.slices.iter().map(|s| {
                        div()
                            .absolute()
                            .left(px(-fl.size))
                            .w(px(fl.size * 3.0))
                            .top(px(half + s.y))
                            .h(px(s.h))
                            .overflow_hidden()
                            .bg(colour(BLACK))
                            .child(
                                div()
                                    .absolute()
                                    .left(px(fl.size + s.dx))
                                    .top(px(-half - s.y))
                                    .child(logo_element(fl.id, fl.size, s.hex, 1.0)),
                            )
                    }))
            }));

        let h1_size = match narrow {
            true => (vw * 0.086).clamp(28.0, 56.0),
            false => (vw * 0.052).clamp(34.0, 76.0),
        };
        let lede_size = (vw * 0.021).clamp(19.0, 30.0);
        let level = |i: usize| -> (f32, bool) {
            let (a, t) = self.hero_tubes[i].eval(self.now_ms);
            let twitch = match i {
                0 | 1 => self.idle_level(Twitchable::HeroLine(i)),
                _ => 1.0,
            };
            (a * twitch, t)
        };
        let (a0, t0) = level(0);
        let (a1, t1) = level(1);
        let (a2, t2) = level(2);
        let (a3, _) = level(3);
        let (a_tick, _) = level(4);
        let bands = self.tear_bands(0);
        let dx = if narrow { 0.0 } else { self.ptr_soft[0] * -6.0 };
        let dy = self.vscroll.current * 0.18 + if narrow { 0.0 } else { self.ptr_soft[1] * -4.0 };

        let display = |hex: u32, a: f32| {
            div()
                .font_family(FONT_SANS)
                .font_weight(FontWeight::EXTRA_BOLD)
                .text_size(px(h1_size))
                .line_height(px(h1_size * 0.94))
                .whitespace_nowrap()
                .text_color(colour_alpha(hex, a))
        };
        let h1_h = h1_size * 0.94 * 2.0;
        let h1 = div()
            .id("hero-h1")
            .relative()
            .role(Role::Heading)
            .aria_level(1)
            .aria_label("One GPUI app. Every platform.")
            .flex()
            .flex_col()
            .child(display(if t0 { self.tube } else { WHITE }, a0).child("ONE GPUI APP."))
            .child(outlined_text(
                "Every platform.",
                h1_size,
                false,
                self.tube,
                a1,
                t1.then_some(self.tube),
            ))
            .children(bands.iter().map(|b| {
                div()
                    .absolute()
                    .left_0()
                    .right(px(-60.0))
                    .top(px(b.top * h1_h))
                    .h(px(b.height * h1_h))
                    .overflow_hidden()
                    .child(
                        display(if b.tube { self.tube } else { WHITE }, 1.0)
                            .absolute()
                            .left(px(b.dx))
                            .top(px(-b.top * h1_h))
                            .child(div().child("ONE GPUI APP."))
                            .child(div().child("EVERY PLATFORM.")),
                    )
            }));

        let copy = div()
            .absolute()
            .left(px(pad + dx))
            .flex()
            .flex_col()
            .gap(px(if narrow { 18.0 } else { 28.0 }))
            .when(narrow, |d| {
                d.right(px(pad))
                    .bottom(px(TICKER_HEIGHT + 28.0 - dy))
            })
            .when(!narrow, |d| {
                d.top(px(NAV_HEIGHT + dy))
                    .bottom(px(TICKER_HEIGHT - dy))
                    .w(px((vw * 0.56).min(800.0)))
                    .justify_center()
            })
            .child(skill_line(self.tube))
            .child(h1)
            .child(
                div()
                    .max_w(px(560.0))
                    .font_family(FONT_SANS)
                    .text_size(px(lede_size))
                    .line_height(px(lede_size * 1.15))
                    .text_color(colour_alpha(if t2 { self.tube } else { ASH }, a2))
                    .child("Write it once in Rust. Ship it to desktop, iOS, Android, touchscreen laptops and the web."),
            )
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .gap(px(16.0))
                    .child(
                        px_btn("hero-start", "Get started →", (true, narrow, true), self.tube, a3)
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.scroll_to(Sec::Code, cx.reduce_motion());
                                cx.notify();
                            })),
                    )
                    .child(
                        px_btn("hero-star", "Star on GitHub", (false, narrow, true), self.tube, a3)
                            .on_click(|_, _, cx| cx.open_url(GITHUB_URL)),
                    ),
            );

        // The ticker runs on the page's own clock, so it stands still when nothing else moves.
        let copy_w = self.ticker_w.get()[2];
        let shift = match (reduced, copy_w > 1.0) {
            (false, true) => -((self.active_ms / 28_000.0 * copy_w) % copy_w),
            _ => 0.0,
        };
        let items = |measure: Option<Measured>| {
            div()
                .relative()
                .flex()
                .flex_none()
                .items_center()
                .children(TICKER.iter().map(|label| {
                    div()
                        .flex()
                        .items_center()
                        .gap(px(28.0))
                        .pr(px(28.0))
                        .font_family(FONT_SANS)
                        .font_weight(FontWeight::EXTRA_BOLD)
                        .text_size(px(18.0))
                        .whitespace_nowrap()
                        .text_color(colour_alpha(BLACK, a_tick))
                        .child(*label)
                        .child(div().size(px(10.0)).bg(colour_alpha(BLACK, a_tick)))
                }))
                .children(measure.map(measure_box))
        };
        let ticker = div()
            .id("ticker")
            .absolute()
            .left_0()
            .right_0()
            .bottom_0()
            .h(px(TICKER_HEIGHT))
            .overflow_hidden()
            .aria_hidden(true)
            .bg(colour_alpha(WHITE, a_tick))
            .flex()
            .items_center()
            .child(
                div()
                    .flex()
                    .flex_none()
                    .ml(px(shift))
                    .child(items(Some(self.ticker_w.clone())))
                    .child(items(None))
                    .child(items(None)),
            );

        div()
            .id("top")
            .relative()
            .w_full()
            .h(px(hero_h))
            .overflow_hidden()
            .child(stage)
            .child(copy)
            .child(ticker)
            .into_any_element()
    }

    fn render_platforms(
        &self,
        vw: f32,
        vh: f32,
        pad: f32,
        vy: f32,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let narrow = vw < NARROW_WIDTH;
        let (alpha, tint) = self.section_level(Sec::Platforms, 2);
        let name_size = (vw * 0.09).clamp(44.0, 132.0);
        let top = self.tops()[Sec::Platforms as usize];
        let h = self.heights[Sec::Platforms as usize].get();
        let rows = PLATFORMS.iter().enumerate().map(|(i, &(name, sub, text))| {
            let hovered = self.hovered_plat.as_ref().filter(|(p, _)| *p == i);
            let blink = hovered.map_or(1.0, |(_, t)| t.eval(self.now_ms).0);
            let a = alpha * blink * self.idle_level(Twitchable::Platform(i));
            // Depth: alternate rows sit at z ±0.6 and slide against the scroll.
            let mid = top + h * (0.35 + 0.13 * i as f32);
            let off = mid - self.vscroll.current - vh / 2.0;
            let z = if i % 2 == 1 { -0.6 } else { 0.6 };
            let k = if narrow { 0.35 } else { 1.0 };
            let shift = if off.abs() < vh {
                off * z * -0.12 * k
            } else {
                0.0
            };
            div()
                .id(("plat", i))
                .flex()
                .gap(px(if narrow { 10.0 } else { 32.0 }))
                .when(narrow, |d| d.flex_col())
                .when(!narrow, |d| d.flex_row().items_center())
                .on_hover(cx.listener(move |this, on: &bool, _, cx| {
                    this.hovered_plat = match *on {
                        true => Some((i, TubeState::blink(this.now_ms, 0.0, cx.reduce_motion()))),
                        false => this.hovered_plat.take().filter(|(p, _)| *p != i),
                    };
                    cx.notify();
                }))
                .child(
                    div()
                        .when(!narrow, |d| d.w(px(vw.min(1440.0) * 0.42)))
                        .ml(px(shift))
                        .child(outlined_text(
                            name,
                            name_size,
                            hovered.is_some(),
                            self.tube,
                            a,
                            tint,
                        )),
                )
                .child(
                    div()
                        .max_w(px(360.0))
                        .font_family(FONT_SANS)
                        .text_size(px(17.0))
                        .line_height(px(17.0 * 1.45))
                        .child(
                            div()
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(colour_alpha(WHITE, alpha))
                                .child(sub),
                        )
                        .child(div().text_color(colour_alpha(ASH, alpha)).child(text)),
                )
        });
        self.plane(Sec::Platforms, vw, pad)
            .child(self.heading(Sec::Platforms, &["Every platform"], vw, vy))
            .child(self.lede(
                Sec::Platforms,
                "Five places to run the same app. Parallax only builds what upstream GPUI doesn't already have.",
                vw,
            ))
            .child(
                div()
                    .mt(px((vw * 0.06).clamp(48.0, 96.0)))
                    .flex()
                    .flex_col()
                    .gap(px((vw * 0.034).clamp(28.0, 52.0)))
                    .children(rows),
            )
            .into_any_element()
    }

    fn render_viewpoints(
        &self,
        vw: f32,
        vh: f32,
        pad: f32,
        vy: f32,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let narrow = vw < NARROW_WIDTH;
        let (alpha, _) = self.section_level(Sec::Viewpoints, 2);
        let hot = self.hot_layer.0;
        let pick = |i: usize| {
            move |this: &mut Self, reduced: bool| {
                if this.hot_layer.0 != i {
                    this.hot_layer = (i, TubeState::blink(this.now_ms, 0.0, reduced));
                }
            }
        };
        let list =
            div()
                .flex_1()
                .flex()
                .flex_col()
                .gap(px(6.0))
                .children(LAYERS.iter().enumerate().map(|(i, &(name, text))| {
                    let is_hot = i == hot;
                    let fg = if is_hot { WHITE } else { STEEL };
                    let (on_hover, on_click) = (pick(i), pick(i));
                    div()
                        .id(("layer", i))
                        .cursor_pointer()
                        .flex()
                        .gap(px(14.0))
                        .py(px(14.0))
                        .pl(px(if is_hot { 8.0 } else { 0.0 }))
                        .on_hover(cx.listener(move |this, on: &bool, _, cx| {
                            if *on {
                                on_hover(this, cx.reduce_motion());
                                cx.notify();
                            }
                        }))
                        .on_click(cx.listener(move |this, _, _, cx| {
                            on_click(this, cx.reduce_motion());
                            cx.notify();
                        }))
                        .child(div().pt(px(4.0)).child(sheared_bar_element(
                            12.0,
                            22.0,
                            if is_hot { self.tube } else { fg },
                        )))
                        .child(
                            div()
                                .flex_1()
                                .min_w_0()
                                .flex()
                                .flex_col()
                                .gap(px(6.0))
                                .child(
                                    div()
                                        .id(("layer-h3", i))
                                        .role(Role::Heading)
                                        .aria_level(3)
                                        .aria_label(name)
                                        .font_family(FONT_SANS)
                                        .font_weight(FontWeight::EXTRA_BOLD)
                                        .text_size(px(26.0))
                                        .line_height(px(28.0))
                                        .text_color(colour_alpha(fg, alpha))
                                        .child(name.to_uppercase()),
                                )
                                .child(
                                    div()
                                        .max_w(px(440.0))
                                        .font_family(FONT_SANS)
                                        .text_size(px(17.0))
                                        .line_height(px(24.0))
                                        .text_color(colour_alpha(fg, alpha))
                                        .child(text),
                                ),
                        )
                }));
        // The planes spread as the stack nears the middle of the screen.
        let top = self.tops()[Sec::Viewpoints as usize];
        let mid = top + self.heights[Sec::Viewpoints as usize].get() * 0.6;
        let py = ((mid - self.vscroll.current - vh / 2.0) * -0.12).abs();
        let gap = match narrow {
            true => (150.0 - py * 1.4).max(40.0),
            false => (250.0 - py * 2.6).max(60.0),
        };
        let stack =
            div()
                .id("stack")
                .flex_1()
                .w_full()
                .aria_hidden(true)
                .child(viewpoints_stack_canvas(
                    StackView {
                        hot,
                        pointer: (self.ptr_soft[0], self.ptr_soft[1]),
                        gap,
                        tube: self.tube,
                        alpha,
                        hot_level: self.hot_layer.1.eval(self.now_ms).0,
                    },
                    LAYERS.map(|(n, _)| n),
                    (vw * 0.38).clamp(300.0, 480.0),
                ));
        let row = div()
            .mt(px((vw * 0.06).clamp(48.0, 96.0)))
            .flex()
            .gap(px(48.0));
        let row = match narrow {
            true => row.flex_col().child(stack).child(list),
            false => row.items_center().child(list).child(stack),
        };
        self.plane(Sec::Viewpoints, vw, pad)
            .child(self.heading(Sec::Viewpoints, &["One scene,", "many viewpoints"], vw, vy))
            .child(self.lede(
                Sec::Viewpoints,
                "That's the name. Your app is the scene, and each platform is another place to stand and look at it.",
                vw,
            ))
            .child(row)
            .into_any_element()
    }

    fn render_code(&self, vw: f32, pad: f32, vy: f32, cx: &mut Context<Self>) -> AnyElement {
        let narrow = vw < NARROW_WIDTH;
        let (alpha, _) = self.section_level(Sec::Code, 2);
        let now = self.now_ms;
        let code = div()
            .id("code-sample")
            .role(Role::Code)
            .aria_label("A Parallax app in Rust")
            .flex_1()
            .min_w_0()
            .overflow_hidden()
            .font_family(FONT_MONO)
            .text_size(px(if narrow { 12.0 } else { 14.0 }))
            .line_height(px(if narrow { 20.0 } else { 24.0 }))
            .text_color(colour_alpha(ASH, alpha))
            .children(CODE.lines().map(|l| {
                div()
                    .whitespace_nowrap()
                    .child(if l.is_empty() { " " } else { l })
            }));

        // The underline slides; its two echoes arrive 55 and 110 ms late.
        let bar = |echo: usize, hex: u32| {
            let p = EASE_MOVE.transform(
                ((now - self.dev_switch_ms - echo as f32 * 55.0) / SLIDE_MS).clamp(0.0, 1.0),
            );
            let from = self.dev_move.from_tab as f32;
            let x = (from + (self.dev as f32 - from) * p) * (TAB_W + TAB_GAP);
            div()
                .absolute()
                .bottom_0()
                .left(px(x))
                .w(px(TAB_W))
                .h(px(2.0))
                .bg(colour_alpha(hex, alpha))
        };
        let tabs = div()
            .id("dev-tabs")
            .relative()
            .role(Role::TabList)
            .aria_label("Devices")
            .flex()
            .gap(px(TAB_GAP))
            .children(DEVICES.iter().enumerate().map(|(i, &(tab, ..))| {
                let on = i == self.dev;
                div()
                    .id(("dev-tab", i))
                    .role(Role::Tab)
                    .aria_label(tab)
                    .aria_selected(on)
                    .cursor_pointer()
                    .w(px(TAB_W))
                    .min_h(px(44.0))
                    .flex()
                    .items_center()
                    .font_family(FONT_SANS)
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_size(px(15.0))
                    .text_color(colour_alpha(if on { WHITE } else { STEEL }, alpha))
                    .hover(|s| s.text_color(colour(self.tube)))
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.dev_auto = false;
                        this.switch_dev(i, cx.reduce_motion());
                        cx.notify();
                    }))
                    .child(tab)
            }))
            .child(bar(2, GRAPHITE))
            .child(bar(1, STEEL))
            .child(bar(0, WHITE));

        let max_w = match narrow {
            true => (vw - pad * 2.0 - 18.0).max(200.0),
            false => 420.0,
        };
        let frame = |echo: usize, hex: u32| {
            let (w, h) = self.dev_size(echo, now);
            let off = [0.0, 8.0, 16.0][echo];
            div()
                .absolute()
                .left(px(off))
                .top(px(off))
                .w(px(w.min(max_w)))
                .h(px(h))
                .border_2()
                .border_color(colour_alpha(hex, alpha))
        };
        let w0 = self.dev_size(0, now).0.min(max_w);
        let line = || div().absolute().h(px(2.0)).bg(colour_alpha(WHITE, alpha));
        let chrome = match self.dev {
            0 => line().top(px(12.0)).left(px(w0 * 0.5 - 20.0)).w(px(40.0)),
            1 => line().left(px(-28.0)).right(px(-28.0)).bottom(px(-14.0)),
            _ => div()
                .absolute()
                .top_0()
                .left_0()
                .right_0()
                .h(px(28.0))
                .border_b_2()
                .border_color(colour_alpha(WHITE, alpha)),
        };
        let device = div()
            .id("device")
            .relative()
            .w_full()
            .h(px(320.0))
            .aria_hidden(true)
            .child(frame(2, GRAPHITE))
            .child(frame(1, STEEL))
            .child(
                frame(0, WHITE)
                    .bg(colour_alpha(BLACK, alpha))
                    .flex()
                    .items_center()
                    .justify_center()
                    .font_family(FONT_SANS)
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_size(px(15.0))
                    .text_color(colour_alpha(WHITE, alpha))
                    .child(chrome)
                    .child("Hello, World!"),
            );
        let after = self.runs_after.map(|a| {
            div()
                .absolute()
                .top_0()
                .left_0()
                .text_color(colour_alpha(
                    STEEL,
                    afterimage_level(now - a.start_ms, AFTERIMAGE_MS),
                ))
                .child(a.text)
        });
        let runs = div()
            .relative()
            .font_family(FONT_SANS)
            .font_weight(FontWeight::MEDIUM)
            .text_size(px(13.0))
            .children(after)
            .child(
                div()
                    .relative()
                    .text_color(colour_alpha(STEEL, alpha * self.runs_blink.eval(now).0))
                    .child(DEVICES[self.dev].1),
            );
        let devs = div()
            .flex_1()
            .min_w_0()
            .flex()
            .flex_col()
            .gap(px(28.0))
            .child(tabs)
            .child(device)
            .child(runs);
        let row = div()
            .mt(px((vw * 0.06).clamp(48.0, 96.0)))
            .flex()
            .gap(px(48.0));
        let row = match narrow {
            true => row.flex_col().child(code).child(devs),
            false => row.items_start().child(code).child(devs),
        };
        self.plane(Sec::Code, vw, pad)
            .child(self.heading(Sec::Code, &["Write it once"], vw, vy))
            .child(self.lede(
                Sec::Code,
                "This is plain GPUI through one crate. Nothing in the view names a platform.",
                vw,
            ))
            .child(row)
            .into_any_element()
    }

    fn render_features(&self, vw: f32, pad: f32, vy: f32) -> AnyElement {
        let narrow = vw < NARROW_WIDTH;
        let (alpha, _) = self.section_level(Sec::Features, 2);
        let blocks = FEATURES
            .iter()
            .enumerate()
            .map(|(i, &(label, title, text))| {
                div()
                    .flex()
                    .gap(px(18.0))
                    .w(parallax::gpui::relative(if narrow { 1.0 } else { 0.46 }))
                    .child(div().pt(px(24.0)).child(sheared_bar_element(
                        12.0,
                        22.0,
                        if i < 3 { self.tube } else { STEEL },
                    )))
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .flex()
                            .flex_col()
                            .gap(px(8.0))
                            .child(
                                div()
                                    .font_family(FONT_SANS)
                                    .font_weight(FontWeight::MEDIUM)
                                    .text_size(px(13.0))
                                    .text_color(colour_alpha(STEEL, alpha))
                                    .child(label),
                            )
                            .child(
                                div()
                                    .id(("feature-h3", i))
                                    .role(Role::Heading)
                                    .aria_level(3)
                                    .aria_label(title)
                                    .font_family(FONT_SANS)
                                    .font_weight(FontWeight::EXTRA_BOLD)
                                    .text_size(px(30.0))
                                    .line_height(px(30.0))
                                    .text_color(colour_alpha(WHITE, alpha))
                                    .child(title.to_uppercase()),
                            )
                            .child(
                                div()
                                    .max_w(px(520.0))
                                    .font_family(FONT_SANS)
                                    .text_size(px(17.0))
                                    .line_height(px(24.0))
                                    .text_color(colour_alpha(ASH, alpha))
                                    .child(text),
                            ),
                    )
            });
        self.plane(Sec::Features, vw, pad)
            .child(self.heading(Sec::Features, &["What's in", "the box"], vw, vy))
            .child(self.lede(
                Sec::Features,
                "The 0.6 line brings five looks over one set of widgets, glass and HDR.",
                vw,
            ))
            .child(
                div()
                    .mt(px((vw * 0.06).clamp(48.0, 96.0)))
                    .flex()
                    .flex_wrap()
                    .justify_between()
                    .gap_y(px(56.0))
                    .children(blocks),
            )
            .child(
                div().mt(px(64.0)).flex().child(
                    px_btn(
                        "presets-link",
                        "Meet the presets →",
                        (true, narrow, true),
                        self.tube,
                        alpha,
                    )
                    .on_click(|_, _, cx| cx.open_url(PRESETS_PAGE)),
                ),
            )
            .into_any_element()
    }

    fn quirk(
        &self,
        (title, text): (&'static str, &'static str),
        narrow: bool,
        controls: Div,
        demo: AnyElement,
        alpha: f32,
    ) -> Div {
        let copy = div()
            .flex_1()
            .flex()
            .flex_col()
            .items_start()
            .gap(px(22.0))
            .child(
                div()
                    .id(SharedId::from(title))
                    .role(Role::Heading)
                    .aria_level(3)
                    .aria_label(title)
                    .font_family(FONT_SANS)
                    .font_weight(FontWeight::EXTRA_BOLD)
                    .text_size(px(if narrow { 34.0 } else { 56.0 }))
                    .line_height(px(if narrow { 34.0 } else { 54.0 }))
                    .text_color(colour_alpha(WHITE, alpha))
                    .child(title.to_uppercase()),
            )
            .child(
                div()
                    .max_w(px(460.0))
                    .font_family(FONT_SANS)
                    .text_size(px(17.0))
                    .line_height(px(24.0))
                    .text_color(colour_alpha(ASH, alpha))
                    .child(text),
            )
            .child(controls);
        let row = div()
            .mt(px(if narrow { 64.0 } else { 120.0 }))
            .flex()
            .gap(px(48.0));
        match narrow {
            true => row.flex_col().child(copy).child(demo),
            false => row
                .items_center()
                .child(copy)
                .child(div().flex_1().child(demo)),
        }
    }

    fn render_motion(
        &self,
        vw: f32,
        pad: f32,
        vy: f32,
        reduced: bool,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let narrow = vw < NARROW_WIDTH;
        let (alpha, _) = self.section_level(Sec::Motion, 2);
        let now = self.now_ms;
        let tube = self.tube;
        let small = |id: &'static str, label: &'static str| {
            px_btn(id, label, (false, true, false), tube, alpha)
        };
        let demo_h = (vw * 0.30).clamp(200.0, 400.0);

        // Flicker: the wordmark, one tube per letter.
        let letters: [(f32, u32); 8] = std::array::from_fn(|i| {
            let (a, tint) = self.flicker.letters[i].eval(now);
            (a * alpha, if tint { tube } else { WHITE })
        });
        let word_bands = self
            .flicker
            .tear
            .as_ref()
            .map(|t| t.bands_at(now))
            .unwrap_or_default();
        let word = canvas(
            |_, _, _| (),
            move |b, _, window, _| {
                let w = f32::from(b.size.width) * 0.88;
                let h = w / 6.88;
                let wb = bounds(
                    point(
                        b.origin.x + (b.size.width - px(w)) / 2.0,
                        b.origin.y + (b.size.height - px(h)) / 2.0,
                    ),
                    size(px(w), px(h)),
                );
                paint_wordmark(window, wb, (0.0, 0.0), letters);
                for band in &word_bands {
                    let y = f32::from(wb.origin.y) + band.top * h;
                    let clip = bounds(
                        point(b.origin.x, px(y)),
                        size(b.size.width, px(band.height * h)),
                    );
                    let hex = if band.tube { tube } else { WHITE };
                    window.with_content_mask(Some(ContentMask { bounds: clip }), |window| {
                        paint_wordmark(window, wb, (band.dx, 0.0), letters.map(|(a, _)| (a, hex)));
                    });
                }
            },
        )
        .w_full()
        .h(px(demo_h))
        .into_any_element();
        let flicker_controls = div()
            .flex()
            .flex_col()
            .items_start()
            .gap(px(18.0))
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .gap(px(12.0))
                    .child(
                        small("q-strike", "Strike").on_click(cx.listener(|this, _, _, cx| {
                            this.strike_word(cx.reduce_motion());
                            cx.notify();
                        })),
                    )
                    .child(
                        small("q-twitch", "Twitch").on_click(cx.listener(|this, _, _, cx| {
                            let reduced = cx.reduce_motion();
                            for _ in 0..2 {
                                let i = (this.idle_rng.next_f32() * 8.0) as usize % 8;
                                let seed = this.seed("t");
                                this.flicker.letters[i] =
                                    TubeState::twitch(&seed, this.now_ms, reduced);
                            }
                            cx.notify();
                        })),
                    )
                    .child(
                        small("q-cut", "Cut").on_click(cx.listener(|this, _, _, cx| {
                            let (now, reduced) = (this.now_ms, cx.reduce_motion());
                            this.flicker.letters =
                                std::array::from_fn(|_| TubeState::cut(now, reduced));
                            cx.notify();
                        })),
                    )
                    .child(small("q-restrike", "Restrike").on_click(cx.listener(
                        |this, _, _, cx| {
                            let (now, reduced) = (this.now_ms, cx.reduce_motion());
                            this.flicker.letters =
                                std::array::from_fn(|_| TubeState::restrike(now, reduced));
                            if !reduced {
                                let seed = this.seed("r");
                                this.flicker.tear = Some(Tear::new(seed, now, 2));
                            }
                            cx.notify();
                        },
                    ))),
            )
            .child(self.switch(alpha, cx));

        // Parallax: the locked mark, the pointer as the camera, the depth between its copies on a slider.
        let view = cx.entity().clone();
        let depth = self.depth.value;
        let stage_box = self.demo_stage.clone();
        let parallax_demo = div()
            .id("q-stage")
            .relative()
            .w_full()
            .h(px((vw * 0.34).clamp(260.0, 460.0)))
            .cursor_crosshair()
            .aria_hidden(true)
            .on_mouse_move(cx.listener(|this, e: &MouseMoveEvent, _, cx| {
                let [l, t, w, h] = this.demo_stage.get();
                if w > 0.0 && h > 0.0 {
                    this.demo_ptr = [
                        ((f32::from(e.position.x) - l) / w * 2.0 - 1.0).clamp(-1.0, 1.0),
                        ((f32::from(e.position.y) - t) / h * 2.0 - 1.0).clamp(-1.0, 1.0),
                    ];
                    cx.notify();
                }
            }))
            .on_hover(cx.listener(|this, on: &bool, _, cx| {
                if !*on {
                    this.demo_ptr = [0.0, 0.0];
                    cx.notify();
                }
            }))
            .child(
                canvas(
                    move |b, _, _| stage_box.set(box_of(b)),
                    move |b, _, window, cx| {
                        let w = f32::from(b.size.width);
                        let h = f32::from(b.size.height);
                        let layout = HeroLayout {
                            cx: w * 0.36,
                            cy: h * 0.48,
                            size: (h * 0.74).min(w * 0.44),
                            top: 0.0,
                            bottom: 0.0,
                        };
                        let labels = view
                            .read(cx)
                            .demo_hero
                            .paint(window, b, layout, 0.0, depth, reduced);
                        paint_z_labels(window, cx, &labels);
                    },
                )
                .size_full(),
            );

        // Ghosting: a bar that flies with echoes, a word that leaves an afterimage, a stage that tears.
        let ghost = &self.ghost;
        let (flight, echoes, side, after) =
            (ghost.flight, ghost.echoes, ghost.side, ghost.afterimage);
        let word_now = GHOST_WORDS[ghost.word % GHOST_WORDS.len()];
        let ghost_bands = ghost
            .tear
            .as_ref()
            .map(|t| t.bands_at(now))
            .unwrap_or_default();
        let ghost_stage = canvas(
            |_, _, _| (),
            move |b, _, window, cx| {
                let (w, h) = (f32::from(b.size.width), f32::from(b.size.height));
                let (ox, oy) = (f32::from(b.origin.x), f32::from(b.origin.y));
                let (bw, bh) = (72.0, 150.0);
                let left = w * 0.06;
                let room = (w - bw - left * 2.0).max(0.0);
                let at = |lag: f32| match flight {
                    Some((from, to, start)) => flight_at(now - start - lag, from * room, to * room),
                    None => (side as f32 * room, 0.0),
                };
                let font = (w * 0.09).clamp(30.0, 60.0);
                let bar_at = |x: f32, y: f32, dx: f32| {
                    bounds(
                        point(px(ox + left + x + dx), px(oy + h / 2.0 - bh / 2.0 + y)),
                        size(px(bw), px(bh)),
                    )
                };
                let word_at = |text: &str, dx: f32| {
                    point(
                        px(ox + w * 0.94 - font * text.len() as f32 * 0.66 + dx),
                        px(oy + h * 0.92 - font),
                    )
                };
                let paint = |window: &mut Window,
                             cx: &mut parallax::gpui::App,
                             dx: f32,
                             hex: Option<u32>| {
                    let (x0, y0) = at(0.0);
                    for i in (1..=echoes).rev() {
                        let (x, y) = at(i as f32 * ECHO_LAG_MS);
                        if (x - x0).abs() + (y - y0).abs() < 0.5 {
                            continue;
                        }
                        let grey = parallax::gpui::hsla(0.0, 0.0, echo_brightness(i), 1.0);
                        paint_sheared_bar(window, bar_at(x, y, dx), hex.map_or(grey, colour));
                    }
                    let fg = hex.unwrap_or(WHITE);
                    paint_sheared_bar(window, bar_at(x0, y0, dx), colour(fg));
                    if let Some(a) = after {
                        let level = afterimage_level(now - a.start_ms, 700.0);
                        if level > 0.0 {
                            let text = a.text.to_uppercase();
                            let at2 = word_at(&text, dx);
                            paint_label(
                                window,
                                cx,
                                at2,
                                text.into(),
                                (font, FontWeight::EXTRA_BOLD),
                                fg,
                                level,
                            );
                        }
                    }
                    let text = word_now.to_uppercase();
                    let at1 = word_at(&text, dx);
                    paint_label(
                        window,
                        cx,
                        at1,
                        text.into(),
                        (font, FontWeight::EXTRA_BOLD),
                        fg,
                        alpha,
                    );
                };
                paint(window, cx, 0.0, None);
                for band in &ghost_bands {
                    let clip = bounds(
                        point(b.origin.x, px(oy + band.top * h)),
                        size(b.size.width, px(band.height * h)),
                    );
                    window.with_content_mask(Some(ContentMask { bounds: clip }), |window| {
                        window.paint_quad(fill(clip, colour(BLACK)));
                        paint(
                            window,
                            cx,
                            band.dx,
                            Some(if band.tube { tube } else { WHITE }),
                        );
                    });
                }
            },
        )
        .w_full()
        .h(px(demo_h))
        .into_any_element();
        let ghost_controls = div()
            .flex()
            .flex_col()
            .items_start()
            .gap(px(18.0))
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .gap(px(12.0))
                    .child(
                        small("q-echo", "Echo").on_click(cx.listener(|this, _, _, cx| {
                            let (from, to) = match this.ghost.side {
                                0 => (0.0, 1.0),
                                _ => (1.0, 0.0),
                            };
                            this.ghost.side ^= 1;
                            this.ghost.flight = Some((from, to, this.now_ms));
                            cx.notify();
                        })),
                    )
                    .child(small("q-after", "Afterimage").on_click(cx.listener(
                        |this, _, _, cx| {
                            if !cx.reduce_motion() {
                                this.ghost.afterimage = Some(Afterimage {
                                    text: GHOST_WORDS[this.ghost.word % GHOST_WORDS.len()],
                                    start_ms: this.now_ms,
                                });
                            }
                            this.ghost.word += 1;
                            cx.notify();
                        },
                    )))
                    .child(
                        small("q-slice", "Slice").on_click(cx.listener(|this, _, _, cx| {
                            if !cx.reduce_motion() {
                                let seed = this.seed("g");
                                this.ghost.tear = Some(Tear::new(seed, this.now_ms, 3));
                            }
                            cx.notify();
                        })),
                    ),
            )
            .child(self.echo_menu(alpha, cx));

        self.plane(Sec::Motion, vw, pad)
            .child(self.heading(Sec::Motion, &["Three quirks"], vw, vy))
            .child(self.lede(
                Sec::Motion,
                "Everything on this page moves with the same three habits. Try each one.",
                vw,
            ))
            .child(self.quirk(
                ("Flicker", "Nothing fades in. A tube strikes: off, a blink, a dim warm-up, then on. It strikes in colour and locks to its own value."),
                narrow,
                flicker_controls,
                word,
                alpha,
            ))
            .child(self.quirk(
                ("Parallax", "The pointer and the scroll are the camera. Near things move more than far things, and far things are darker. Move over the mark."),
                narrow,
                self.depth_slider(alpha, cx),
                parallax_demo.into_any_element(),
                alpha,
            ))
            .child(self.quirk(
                ("Ghosting", "Movement leaves evidence. Moving things drag darker copies that catch up late, replaced content lingers as phosphor, and impacts tear a few bands sideways."),
                narrow,
                ghost_controls,
                ghost_stage,
                alpha,
            ))
            .into_any_element()
    }

    /// "Strike in colour": a square switch whose knob slides with two echoes behind it.
    fn switch(&self, alpha: f32, cx: &mut Context<Self>) -> AnyElement {
        let on = self.flicker.colour;
        let knob = |echo: usize, hex: u32| {
            let p = EASE_MOVE.transform(
                ((self.now_ms - self.flicker.toggled_ms - echo as f32 * 55.0) / 200.0)
                    .clamp(0.0, 1.0),
            );
            let p = if on { p } else { 1.0 - p };
            div()
                .absolute()
                .left(px(3.0 + 26.0 * p))
                .top(px(3.0))
                .size(px(20.0))
                .bg(colour_alpha(hex, alpha))
        };
        div()
            .id("q-colour")
            .role(Role::Switch)
            .aria_label("Strike in colour")
            .aria_toggled(if on { Toggled::True } else { Toggled::False })
            .cursor_pointer()
            .min_h(px(44.0))
            .flex()
            .items_center()
            .gap(px(14.0))
            .on_click(cx.listener(|this, _, _, cx| {
                this.flicker.colour = !this.flicker.colour;
                this.flicker.toggled_ms = this.now_ms;
                cx.notify();
            }))
            .child(
                div()
                    .relative()
                    .w(px(56.0))
                    .h(px(30.0))
                    .border_2()
                    .border_color(colour_alpha(WHITE, alpha))
                    .child(knob(2, GRAPHITE))
                    .child(knob(1, if on { STEEL } else { GRAPHITE }))
                    .child(knob(0, if on { WHITE } else { STEEL })),
            )
            .child(
                div()
                    .font_family(FONT_SANS)
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_size(px(15.0))
                    .text_color(colour_alpha(WHITE, alpha))
                    .child("Strike in colour"),
            )
            .into_any_element()
    }

    /// "Depth between copies": a square knob with two echoes; arrows step it by 4 (Shift: 40).
    fn depth_slider(&self, alpha: f32, cx: &mut Context<Self>) -> Div {
        let track = self.depth.track.clone();
        let knob = |echo: usize, hex: u32| {
            div()
                .absolute()
                .top(px(12.0))
                .left(parallax::gpui::relative(self.depth_knob(echo)))
                .ml(px(-10.0))
                .size(px(20.0))
                .bg(colour_alpha(hex, alpha))
        };
        div()
            .w(px(320.0))
            .max_w_full()
            .child(
                div()
                    .flex()
                    .justify_between()
                    .font_family(FONT_SANS)
                    .font_weight(FontWeight::MEDIUM)
                    .text_size(px(13.0))
                    .text_color(colour_alpha(STEEL, alpha))
                    .child("Depth between copies")
                    .child(format!("{}", self.depth.value as i32)),
            )
            .child(
                div()
                    .id("q-depth")
                    .role(Role::Slider)
                    .aria_label("Depth between copies")
                    .aria_numeric_value(f64::from(self.depth.value))
                    .aria_min_numeric_value(0.0)
                    .aria_max_numeric_value(320.0)
                    .aria_numeric_value_step(4.0)
                    .track_focus(&self.depth.focus)
                    .relative()
                    .h(px(44.0))
                    .mx(px(10.0))
                    .cursor_pointer()
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(|this, e: &MouseDownEvent, window, cx| {
                            window.focus(&this.depth.focus, cx);
                            this.depth.dragging = true;
                            this.drag_depth(f32::from(e.position.x));
                            cx.notify();
                        }),
                    )
                    .on_key_down(cx.listener(|this, e: &KeyDownEvent, _, cx| {
                        let step = if e.keystroke.modifiers.shift {
                            40.0
                        } else {
                            4.0
                        };
                        let d = match e.keystroke.key.as_str() {
                            "right" | "up" => step,
                            "left" | "down" => -step,
                            _ => return,
                        };
                        cx.stop_propagation();
                        this.set_depth(this.depth.value + d);
                        cx.notify();
                    }))
                    .child(measure_box(track))
                    .child(
                        div()
                            .absolute()
                            .left(px(-10.0))
                            .right(px(-10.0))
                            .top(px(21.0))
                            .h(px(2.0))
                            .bg(colour_alpha(WHITE, alpha)),
                    )
                    .child(knob(2, GRAPHITE))
                    .child(knob(1, STEEL))
                    .child(knob(0, WHITE)),
            )
    }

    /// "Echoes: 2": a dropdown of 2, 4 or 6.
    fn echo_menu(&self, alpha: f32, cx: &mut Context<Self>) -> AnyElement {
        let open = self.ghost.menu_open;
        let tube = self.tube;
        div()
            .relative()
            .child(
                div()
                    .id("q-echoes")
                    .role(Role::ComboBox)
                    .aria_label(format!("Echoes: {}", self.ghost.echoes))
                    .aria_expanded(open)
                    .cursor_pointer()
                    .min_h(px(44.0))
                    .px(px(16.0))
                    .flex()
                    .items_center()
                    .gap(px(10.0))
                    .border_2()
                    .border_color(colour_alpha(WHITE, alpha))
                    .font_family(FONT_SANS)
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_size(px(15.0))
                    .text_color(colour_alpha(WHITE, alpha))
                    .hover(move |s| s.text_color(colour(tube)).border_color(colour(tube)))
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.ghost.menu_open = !this.ghost.menu_open;
                        cx.notify();
                    }))
                    .child(format!("Echoes: {}", self.ghost.echoes))
                    .child(if open { "▴" } else { "▾" }),
            )
            .when(open, |d| {
                d.child(
                    div()
                        .id("q-echoes-menu")
                        .role(Role::Menu)
                        .absolute()
                        .top(px(52.0))
                        .left_0()
                        .min_w(px(140.0))
                        .border_2()
                        .border_color(colour(WHITE))
                        .bg(colour(BLACK))
                        .on_mouse_down_out(cx.listener(|this, _, _, cx| {
                            this.ghost.menu_open = false;
                            cx.notify();
                        }))
                        .children(ECHO_CHOICES.iter().map(|&n| {
                            let on = n == self.ghost.echoes;
                            div()
                                .id(("echo-opt", n))
                                .role(Role::MenuItemRadio)
                                .aria_label(format!("{n} echoes"))
                                .aria_toggled(if on { Toggled::True } else { Toggled::False })
                                .cursor_pointer()
                                .min_h(px(44.0))
                                .px(px(18.0))
                                .flex()
                                .items_center()
                                .font_family(FONT_SANS)
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_size(px(15.0))
                                .bg(colour(if on { WHITE } else { BLACK }))
                                .text_color(colour(if on { BLACK } else { WHITE }))
                                .hover(|s| s.bg(colour(WHITE)).text_color(colour(BLACK)))
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    this.ghost.echoes = n;
                                    this.ghost.menu_open = false;
                                    cx.notify();
                                }))
                                .child(format!("{n}"))
                        })),
                )
            })
            .into_any_element()
    }

    fn render_start(&self, vw: f32, pad: f32, vy: f32, cx: &mut Context<Self>) -> AnyElement {
        let narrow = vw < NARROW_WIDTH;
        let (alpha, _) = self.section_level(Sec::Start, 2);
        self.plane(Sec::Start, vw, pad)
            .child(self.heading(Sec::Start, &["Ship it", "everywhere"], vw, vy))
            .child(self.lede(
                Sec::Start,
                "Parallax is open source under Apache 2.0. It adds to GPUI as crates and keeps upstream's renderers.",
                vw,
            ))
            .child(
                div()
                    .id("install")
                    .role(Role::Code)
                    .aria_label("cargo install cargo-parallax, then cargo parallax run android")
                    .mt(px(36.0))
                    .font_family(FONT_MONO)
                    .text_size(px(if narrow { 13.0 } else { 15.0 }))
                    .line_height(px(26.0))
                    .text_color(colour_alpha(ASH, alpha))
                    .child(div().child("cargo install cargo-parallax"))
                    .child(div().child("cargo parallax run android")),
            )
            .child(
                div()
                    .mt(px(36.0))
                    .flex()
                    .flex_wrap()
                    .gap(px(16.0))
                    .child(
                        px_btn("start-star", "Star on GitHub", (true, narrow, true), self.tube, alpha)
                            .on_click(|_, _, cx| cx.open_url(GITHUB_URL)),
                    )
                    .child(
                        px_btn("start-docs", "Read the docs", (false, narrow, true), self.tube, alpha)
                            .on_click(|_, _, cx| cx.open_url(GETTING_STARTED_URL)),
                    )
                    .child(
                        px_btn("start-top", "Back to top", (false, narrow, true), self.tube, alpha)
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.scroll_to(Sec::Hero, cx.reduce_motion());
                                cx.notify();
                            })),
                    ),
            )
            .into_any_element()
    }

    fn render_footer(&self, vw: f32, pad: f32, vy: f32) -> AnyElement {
        let (alpha, tint) = self.section_level(Sec::Foot, 0);
        let (body, _) = self.section_level(Sec::Foot, 2);
        let alpha = alpha * self.idle_level(Twitchable::FootWord);
        let word_w = (vw.min(1440.0) - pad * 2.0).max(240.0);
        let cq = vw * 0.011;
        let mx = self.ptr_soft[0];
        let g1 = (cq - mx * 8.0, cq + vy);
        let g2 = (cq * 2.0 - mx * 16.0, cq * 2.0 + vy * 2.0);
        let front = tint.unwrap_or(WHITE);
        let word = canvas(
            |_, _, _| (),
            move |b, _, window, _| {
                paint_wordmark(window, b, g2, [(alpha, GRAPHITE); 8]);
                paint_wordmark(window, b, g1, [(alpha, STEEL); 8]);
                paint_wordmark(window, b, (0.0, 0.0), [(alpha, front); 8]);
            },
        )
        .w_full()
        .h(px(word_w / 6.88));
        let tube = self.tube;
        let link = |id: (&'static str, usize), label: &'static str, url: &'static str| {
            div()
                .id(id)
                .role(Role::Link)
                .aria_label(label)
                .cursor_pointer()
                .min_h(px(44.0))
                .flex()
                .items_center()
                .text_color(colour_alpha(WHITE, body))
                .hover(move |s| s.text_color(colour(tube)))
                .on_click(move |_, _, cx| cx.open_url(url))
                .child(label)
        };
        self.plane(Sec::Foot, vw, pad)
            .child(
                div()
                    .id("foot-word")
                    .role(Role::Image)
                    .aria_label("Parallax")
                    .child(word),
            )
            .child(
                div()
                    .mt(px(36.0 + cq * 2.0))
                    .flex()
                    .flex_wrap()
                    .justify_between()
                    .gap(px(12.0))
                    .font_family(FONT_SANS)
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_size(px(15.0))
                    .child(
                        div()
                            .id("foot-nav")
                            .role(Role::Navigation)
                            .aria_label("Footer")
                            .flex()
                            .flex_wrap()
                            .gap_x(px(28.0))
                            .children(
                                FOOT_LINKS
                                    .iter()
                                    .enumerate()
                                    .map(|(i, &(label, url))| link(("foot", i), label, url)),
                            ),
                    )
                    .child(link(
                        ("foot-gh", 0),
                        "github.com/xuckless/parallax",
                        GITHUB_URL,
                    )),
            )
            .child(
                div()
                    .mt(px(28.0))
                    .max_w(px(900.0))
                    .font_family(FONT_SANS)
                    .text_size(px(12.0))
                    .line_height(px(18.0))
                    .text_color(colour_alpha(STEEL, body))
                    .child(FINE_PRINT),
            )
            .into_any_element()
    }

    fn render_nav(&self, pad: f32, narrow: bool, cx: &mut Context<Self>) -> AnyElement {
        let level = |i: usize| {
            let (a, tint) = self.nav_tubes[i].eval(self.now_ms);
            (
                a * self.idle_level(Twitchable::Nav(i)),
                if tint { self.tube } else { WHITE },
            )
        };
        let (a_brand, brand_hex) = level(0);
        let brand = div()
            .id("nav-brand")
            .role(Role::Link)
            .aria_label("Parallax home")
            .cursor_pointer()
            .min_h(px(44.0))
            .flex()
            .items_center()
            .gap(px(14.0))
            .on_click(cx.listener(|this, _, _, cx| {
                this.scroll_to(Sec::Hero, cx.reduce_motion());
                cx.notify();
            }))
            .child(mark_element(
                30.0,
                a_brand,
                (brand_hex != WHITE).then_some(brand_hex),
            ))
            .child(crate::brand::wordmark_element(17.0, brand_hex, a_brand));
        let tube = self.tube;
        let link = |i: usize, label: &'static str| {
            let (a, hex) = level(i + 1);
            div()
                .id(("nav", i))
                .role(Role::Link)
                .aria_label(label)
                .cursor_pointer()
                .min_h(px(44.0))
                .flex()
                .items_center()
                .font_family(FONT_SANS)
                .font_weight(FontWeight::SEMIBOLD)
                .text_size(px(15.0))
                .text_color(colour_alpha(hex, a))
                .hover(move |s| s.text_color(colour(tube)))
                .child(label)
        };
        let label_of = |sec: Sec| SECTIONS[sec as usize].1;
        let desktop = div()
            .id("nav-main")
            .role(Role::Navigation)
            .aria_label("Main")
            .flex()
            .items_center()
            .gap(px(40.0))
            .children(NAV_LINKS.iter().enumerate().map(|(i, &sec)| {
                link(i, label_of(sec)).on_click(cx.listener(move |this, _, _, cx| {
                    this.scroll_to(sec, cx.reduce_motion());
                    cx.notify();
                }))
            }))
            .child(link(NAV_LINKS.len(), "Docs").on_click(|_, _, cx| cx.open_url(DOCS_PAGE)))
            .child(
                link(NAV_LINKS.len() + 1, "GitHub").on_click(|_, _, cx| cx.open_url(GITHUB_URL)),
            );
        let mobile = div()
            .relative()
            .child(
                div()
                    .id("nav-menu")
                    .role(Role::Button)
                    .aria_label("Menu")
                    .aria_expanded(self.menu_open)
                    .cursor_pointer()
                    .min_h(px(44.0))
                    .px(px(16.0))
                    .border_2()
                    .border_color(colour(WHITE))
                    .flex()
                    .items_center()
                    .gap(px(10.0))
                    .font_family(FONT_SANS)
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_size(px(15.0))
                    .text_color(colour(WHITE))
                    .hover(move |s| s.text_color(colour(tube)).border_color(colour(tube)))
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.menu_open = !this.menu_open;
                        cx.notify();
                    }))
                    .child("Menu")
                    .child(if self.menu_open { "▴" } else { "▾" }),
            )
            .when(self.menu_open, |d| {
                d.child(
                    div()
                        .id("nav-menu-list")
                        .role(Role::Menu)
                        .absolute()
                        .right_0()
                        .top(px(52.0))
                        .min_w(px(200.0))
                        .bg(colour(BLACK))
                        .border_2()
                        .border_color(colour(WHITE))
                        .on_mouse_down_out(cx.listener(|this, _, _, cx| {
                            this.menu_open = false;
                            cx.notify();
                        }))
                        .children(NAV_LINKS.iter().enumerate().map(|(i, &sec)| {
                            div()
                                .id(("menu", i))
                                .role(Role::MenuItem)
                                .aria_label(label_of(sec))
                                .cursor_pointer()
                                .min_h(px(44.0))
                                .px(px(18.0))
                                .flex()
                                .items_center()
                                .font_family(FONT_SANS)
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_size(px(15.0))
                                .text_color(colour(WHITE))
                                .hover(|s| s.bg(colour(WHITE)).text_color(colour(BLACK)))
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    this.menu_open = false;
                                    this.scroll_to(sec, cx.reduce_motion());
                                    cx.notify();
                                }))
                                .child(label_of(sec))
                        }))
                        .child(
                            div()
                                .id("menu-docs")
                                .role(Role::MenuItem)
                                .aria_label("Docs")
                                .cursor_pointer()
                                .min_h(px(44.0))
                                .px(px(18.0))
                                .flex()
                                .items_center()
                                .font_family(FONT_SANS)
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_size(px(15.0))
                                .text_color(colour(WHITE))
                                .hover(|s| s.bg(colour(WHITE)).text_color(colour(BLACK)))
                                .on_click(|_, _, cx| cx.open_url(DOCS_PAGE))
                                .child("Docs"),
                        ),
                )
            });
        div()
            .absolute()
            .top_0()
            .left_0()
            .right_0()
            .h(px(NAV_HEIGHT))
            .px(px(pad))
            .bg(colour(BLACK))
            .border_b_2()
            .border_color(colour(WHITE))
            .flex()
            .items_center()
            .justify_between()
            .child(brand)
            .child(match narrow {
                true => mobile.into_any_element(),
                false => desktop.into_any_element(),
            })
            .into_any_element()
    }
}

type SharedId = parallax::gpui::SharedString;

/// The line that points AI agents at SKILL.md: always lit, in the tube colour, a link.
pub fn skill_line(tube: u32) -> impl IntoElement {
    div()
        .id("skill-line")
        .role(Role::Link)
        .aria_label(SKILL_LINE)
        .cursor_pointer()
        .min_h(px(32.0))
        .py(px(6.0))
        .font_family(FONT_MONO)
        .text_size(px(13.0))
        .text_color(colour(tube))
        .hover(|s| s.text_color(colour(WHITE)))
        .on_click(|_, _, cx| cx.open_url(SKILL_PAGE))
        .child(SKILL_LINE)
}

/// A box in window coordinates.
fn box_of(b: Bounds<Pixels>) -> [f32; 4] {
    [
        f32::from(b.origin.x),
        f32::from(b.origin.y),
        f32::from(b.size.width),
        f32::from(b.size.height),
    ]
}

/// An invisible layer over its parent that records the parent's box as it lays out.
fn measure_box(cell: Measured) -> impl IntoElement {
    canvas(move |b, _, _| cell.set(box_of(b)), |_, _, _, _| {})
        .absolute()
        .inset_0()
}

impl Render for SiteView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let vp = window.viewport_size();
        let vw = f32::from(vp.width).max(320.0);
        let vh = f32::from(vp.height).max(480.0);
        let narrow = vw < NARROW_WIDTH;
        let pad = (vw * 0.044).clamp(20.0, 64.0);
        let reduced = cx.reduce_motion();
        let hero_h = vh.max(560.0);
        self.heights[0].set(hero_h);

        self.tick(vw, vh, reduced);
        let busy = self.busy(vh, reduced);
        self.was_busy = busy;
        match busy {
            true => {
                self.wake = None;
                window.request_animation_frame();
            }
            false => {
                if let Some(ms) = self.next_wake(vh, reduced) {
                    self.schedule_wake(ms, cx);
                }
            }
        }

        let vy = match reduced {
            true => 0.0,
            false => (self.vscroll.velocity * 14.0).clamp(-26.0, 26.0),
        };
        let rule_offset = -(self.vscroll.current * 0.15) % 24.0;
        // The farthest plane: 1px carbon rules every 24px, sliding at 0.15 of the scroll.
        let ruled = canvas(
            |_, _, _| (),
            move |b, _, window, _| {
                let (w, h) = (f32::from(b.size.width), f32::from(b.size.height));
                let (ox, oy) = (f32::from(b.origin.x), f32::from(b.origin.y));
                let mut y = rule_offset;
                while y < h {
                    if y >= 0.0 {
                        window.paint_quad(fill(
                            bounds(point(px(ox), px(oy + y)), size(px(w), px(1.0))),
                            colour(CARBON),
                        ));
                    }
                    y += 24.0;
                }
            },
        )
        .absolute()
        .inset_0();

        let heights = self.heights.clone();
        let measured = move |i: usize, el: AnyElement| {
            let cell = heights.clone();
            div().relative().w_full().child(el).child(
                canvas(
                    move |b, window, _| {
                        let h = f32::from(b.size.height);
                        if (cell[i].get() - h).abs() > 0.5 {
                            cell[i].set(h);
                            window.request_animation_frame();
                        }
                    },
                    |_, _, _, _| {},
                )
                .absolute()
                .inset_0(),
            )
        };
        let sections = [
            self.render_hero(vw, hero_h, pad, reduced, cx),
            self.render_platforms(vw, vh, pad, vy, cx),
            self.render_viewpoints(vw, vh, pad, vy, cx),
            self.render_code(vw, pad, vy, cx),
            self.render_features(vw, pad, vy),
            self.render_motion(vw, pad, vy, reduced, cx),
            self.render_start(vw, pad, vy, cx),
            self.render_footer(vw, pad, vy),
        ];
        let content = div()
            .w_full()
            .mt(self.vscroll.offset_px())
            .flex()
            .flex_col()
            .children(
                sections
                    .into_iter()
                    .enumerate()
                    .map(|(i, s)| measured(i, s)),
            );

        div()
            .id("px-root")
            .relative()
            .size_full()
            .bg(colour(BLACK))
            .text_color(colour(WHITE))
            .overflow_hidden()
            .on_scroll(cx.listener(|this, e: &ScrollEvent, _, cx| {
                this.vscroll.on_wheel(e.delta, cx.reduce_motion());
                cx.notify();
            }))
            .on_touch(cx.listener(|this, e: &TouchEvent, _, cx| {
                let y = f32::from(e.position.y);
                match e.phase {
                    TouchPhase::Started => this.touch_last_y = Some(y),
                    TouchPhase::Moved => {
                        if let Some(prev) = this.touch_last_y {
                            this.vscroll.scroll_by(prev - y, true);
                        }
                        this.touch_last_y = Some(y);
                        cx.notify();
                    }
                    TouchPhase::Ended | TouchPhase::Cancelled => this.touch_last_y = None,
                }
            }))
            .on_key_down(cx.listener(|this, e: &KeyDownEvent, window, cx| {
                let vh = f32::from(window.viewport_size().height);
                let reduced = cx.reduce_motion();
                match e.keystroke.key.as_str() {
                    "down" => this.vscroll.scroll_by(120.0, reduced),
                    "up" => this.vscroll.scroll_by(-120.0, reduced),
                    "pagedown" | "space" => this.vscroll.scroll_by(vh * 0.8, reduced),
                    "pageup" => this.vscroll.scroll_by(-vh * 0.8, reduced),
                    "home" => this.vscroll.scroll_to(0.0, this.now_ms, 600.0, reduced),
                    "end" => {
                        let end = this.vscroll.max_scroll;
                        this.vscroll.scroll_to(end, this.now_ms, 600.0, reduced)
                    }
                    _ => return,
                }
                cx.notify();
            }))
            .on_mouse_move(cx.listener(|this, e: &MouseMoveEvent, window, cx| {
                let vp = window.viewport_size();
                this.ptr_raw = [
                    ((f32::from(e.position.x) / f32::from(vp.width).max(1.0)) * 2.0 - 1.0)
                        .clamp(-1.0, 1.0),
                    ((f32::from(e.position.y) / f32::from(vp.height).max(1.0)) * 2.0 - 1.0)
                        .clamp(-1.0, 1.0),
                ];
                if this.depth.dragging {
                    this.drag_depth(f32::from(e.position.x));
                }
                if !cx.reduce_motion() || this.depth.dragging {
                    cx.notify();
                }
            }))
            .on_mouse_up(
                MouseButton::Left,
                cx.listener(|this, _, _, cx| {
                    this.depth.dragging = false;
                    cx.notify();
                }),
            )
            .child(ruled)
            .child(div().absolute().inset_0().overflow_hidden().child(content))
            .child(self.render_nav(pad, narrow, cx))
    }
}
