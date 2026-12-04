//! Parallax product homepage, built with Parallax itself.
//! Visual system inspired by `xuckless/the-wallpaper-project/src/parallax`,
//! powered by virtual heavy-inertia scrolling (`crate::scroll::VirtualScroll`).

use web_time::Instant;

use parallax::gpui::{
    AnyElement, Context, FontWeight, KeyDownEvent, MouseButton, MouseDownEvent, MouseMoveEvent,
    Role, ScrollEvent, TouchEvent, TouchPhase, Window, bounds, canvas, div, fill, point,
    prelude::*, px, size,
};

use crate::brand::{mark_element, paint_wordmark, sheared_bar_element, wordmark_element};
use crate::flicker::{TubeState, tempo_for};
use crate::hero::{HeroLayout, HeroMode, HeroState, paint_z_labels};
use crate::logos::{heart_icon, logo_element, star_icon};
use crate::scroll::VirtualScroll;
use crate::tokens::{
    API_STABILITY_URL, ASH, BLACK, CARBON, CHANGELOG_URL, CRATES_CLI_URL, CRATES_MOTION_URL,
    CRATES_NATIVE_UI_URL, CRATES_URL, CRATES_WIDGETS_URL, CREDITS_URL, DISCUSSIONS_URL, DOCS_URL,
    FONT_MONO, FONT_SANS, GETTING_STARTED_URL, GITHUB_URL, GRAPHITE, ISSUES_URL, LICENSE_URL,
    NARROW_WIDTH, NATIVE_VIEWS_URL, NAV_HEIGHT, NEW_APP_URL, NOTICE_URL, PLATFORM_FEEL_URL,
    PLUGINS_URL, ROADMAP_URL, SPONSORS_URL, STEEL, TICKER_HEIGHT, TOUCH_DOCS_URL, VERSION_BADGE,
    WHITE, colour, colour_alpha,
};
use crate::ui::{echo_heading, outlined_text, px_btn, viewpoints_stack_canvas};

const NAV_ITEMS: &[(&str, &str)] = &[
    ("platforms", "Platforms"),
    ("architecture", "Architecture"),
    ("code", "Code"),
    ("capabilities", "Capabilities"),
    ("start", "Start"),
];

const TICKER_ITEMS: &[&str] = &[
    "Desktop",
    "iOS 17+",
    "Android 9+",
    "WebAssembly",
    "Touch",
    "parallax-widgets",
    "parallax-motion",
    "AccessKit",
    "cargo-parallax",
    "Apache 2.0",
];

struct PlatformRow {
    name: &'static str,
    logos: &'static [&'static str],
    sub: &'static str,
    cmd: &'static str,
    text: &'static str,
}

const PLATFORMS: &[PlatformRow] = &[
    PlatformRow {
        name: "Desktop",
        logos: &["apple", "windows", "linux"],
        sub: "macOS 12+, Windows 10+, Linux",
        cmd: "cargo parallax run macos | windows | linux",
        text: "Upstream GPUI renderers plus gated touch and pen input (Wayland, X11, WM_POINTER, Sidecar).",
    },
    PlatformRow {
        name: "iOS",
        logos: &["apple"],
        sub: "iOS 17+ · iPhone, iPad",
        cmd: "cargo parallax run ios",
        text: "Upstream Metal renderer (gpui_apple), CoreText, UITextInteraction and parallax-ios AccessKit.",
    },
    PlatformRow {
        name: "Android",
        logos: &["android"],
        sub: "Android 9+ · API 28–35",
        cmd: "cargo parallax run android",
        text: "Full backend on gpui_wgpu (Vulkan with GL fallback), Flutter's ported IME/touch and native colour emoji.",
    },
    PlatformRow {
        name: "Web",
        logos: &["wasm"],
        sub: "WebAssembly · Chromium & Firefox",
        cmd: "cargo parallax run web",
        text: "gpui_web on WebGPU with WebGL2 fallback, plus parallax-web's AccessKit semantics DOM.",
    },
    PlatformRow {
        name: "Touch",
        logos: &["touch"],
        sub: "Touchscreen laptops & tablets",
        cmd: ".on_touch(...) opt-out · Flutter velocity parity",
        text: "First-class desktop touch always compiled in. Touch acts as a mouse by default; opt out per element.",
    },
];

const LAYERS: &[(&str, &str)] = &[
    (
        "Your app",
        "Depend on `parallax = \"0.4\"` only (`use parallax::prelude::*`). Plain GPUI views, zero platform conditionals.",
    ),
    (
        "Parallax crates",
        "Add-on crates for every gap: parallax-widgets, parallax-motion, parallax-android, parallax-ios, parallax-web, parallax-native-ui.",
    ),
    (
        "Patched GPUI",
        "Our published `parallax-gpui*` fork rebuilt from upstream snapshots: desktop touch, Flutter scroll/velocity maths, native views, AccessKit hooks.",
    ),
    (
        "Upstream renderers",
        "Zero hand-written GPU backends. Metal (gpui_apple), Vulkan/GL (gpui_wgpu), Direct3D 11 and WebGPU/WebGL2 (gpui_web).",
    ),
];

struct TargetTab {
    tab: &'static str,
    runs: &'static str,
    cmd: &'static str,
    detail: &'static str,
    w: f32,
    h: f32,
}

const TARGET_TABS: &[TargetTab] = &[
    TargetTab {
        tab: "Android",
        runs: "Android 9+ · Vulkan / GL",
        cmd: "cargo parallax run android",
        detail: "Generates Gradle project, packs .so + Flutter Java glue, deploys to emulator or device.",
        w: 156.0,
        h: 292.0,
    },
    TargetTab {
        tab: "iOS",
        runs: "iOS 17+ · Metal",
        cmd: "cargo parallax run ios",
        detail: "Generates Xcode project, builds arm64/sim binary, launches Simulator or signed device.",
        w: 156.0,
        h: 292.0,
    },
    TargetTab {
        tab: "Desktop",
        runs: "macOS, Windows, Linux + touch",
        cmd: "cargo parallax run",
        detail: "Runs natively with desktop touch, AccessKit, and real .app / native binary packaging.",
        w: 420.0,
        h: 256.0,
    },
    TargetTab {
        tab: "Web",
        runs: "WebAssembly · WebGPU / WebGL2",
        cmd: "cargo parallax run web --release",
        detail: "Compiles wasm32 cdylib, runs wasm-bindgen + wasm-opt, serves static dist with semantics DOM.",
        w: 336.0,
        h: 236.0,
    },
];

const REAL_CODE_SAMPLE: &str = r#"use parallax::prelude::*;

struct Counter { count: usize }

impl Render for Counter {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .size_full().flex().flex_col().items_center().justify_center().gap(px(16.))
            .child(format!("Count: {}", self.count))
            .child(
                Button::new("inc").label("Add one")
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.count += 1;
                        cx.notify();
                    })),
            )
    }
}

pub fn launch(cx: &mut App) {
    parallax::widgets::init(cx);
    cx.activate(true);
}

pub fn open_window(cx: &mut App) {
    let _ = cx.open_window(WindowOptions::default(), |_, cx| {
        cx.new(|_| Counter { count: 0 })
    });
}

// One crate, every target:
parallax::android_main!(launch, open_window);
// main.rs: parallax::run(|cx| { launch(cx); open_window(cx); });"#;

struct Capability {
    num: &'static str,
    title: &'static str,
    crate_name: &'static str,
    summary: &'static str,
    bullets: &'static [&'static str],
}

const CAPABILITIES: &[Capability] = &[
    Capability {
        num: "01",
        title: "One CLI for every target",
        crate_name: "cargo-parallax + parallax.toml",
        summary: "Declarative app config in parallax.toml. Generates Xcode and Gradle projects, compiles wasm32 with wasm-opt, and streams device logs.",
        bullets: &[
            "cargo install cargo-parallax --version \"^0.4\"",
            "cargo parallax run [android | ios | web | macos | windows | linux]",
            "cargo parallax build --release  (signed .aab, .ipa, .app, or static web dist)",
            "cargo parallax new --plugin <name>  (scaffold Rust + Java/Swift plugins)",
        ],
    },
    Capability {
        num: "02",
        title: "Widgets & motion",
        crate_name: "parallax-widgets · parallax-motion",
        summary: "Behaviour-only everyday widgets with theme as data and OS look presets, paired with retargetable springs, chains, Navigator page stack, and hero flights.",
        bullets: &[
            "Theme as data: zero fixed Material/Cupertino lock-in; swap tokens or OS presets",
            "TextField with mobile IME, autofill hints, secure input, and selection handles",
            "Retargetable spring drivers, implicit & layout transitions, reduce-motion aware",
            "Per-platform Navigator page transitions and system Back key handling",
        ],
    },
    Capability {
        num: "03",
        title: "Native views & OS UI",
        crate_name: "NativeView · parallax-native-ui",
        summary: "Embed real OS views (WebView2, WKWebView, Android WebView, Wayland subsurfaces, HTML iframes) directly inside GPUI in paint order — plus native OS dialogs.",
        bullets: &[
            "Renderer-cut holes on Metal, DirectComposition, Vulkan/GL and Web",
            "Native alerts, action sheets, context menus, date/time/colour/file/photo pickers",
            "Share sheets on Android, iOS, macOS, Windows and Web",
            "Plugin architecture: new capabilities ship as crates on the `parallax` facade",
        ],
    },
    Capability {
        num: "04",
        title: "Accessibility & platform feel",
        crate_name: "AccessKit · parallax-platform",
        summary: "Every target exposes a live accessibility tree and applies Flutter's per-platform touch slop, scroll physics, overscroll, and haptics automatically.",
        bullets: &[
            "AccessKit on macOS, Windows, Linux, iOS (parallax-ios) and Android",
            "Web semantics DOM (parallax-web) — live on this very page right now",
            "Native text scale factor (Dynamic Type, Android font scale, GNOME, browser)",
            "Override gesture tuning anytime with parallax::set_gesture_tuning(cx, ...)",
        ],
    },
];

const QUICKSTART_TOML: &str = r#"[dependencies]
parallax = "0.4"

# parallax.toml
[app]
name = "My App"
id = "com.example.myapp"
icon = "icon.svg""#;

const QUICKSTART_SH: &str = r#"# 1. Install the CLI
cargo install cargo-parallax --version "^0.4"

# 2. Run on desktop, mobile, or the web
cargo parallax run
cargo parallax run android
cargo parallax run ios
cargo parallax run web --release"#;

/// Section Y-ranges (virtual layout bands) for scrolling, culling, and reveal triggers.
#[derive(Clone, Copy)]
struct SectionBands {
    hero_h: f32,
    platforms_y: f32,
    arch_y: f32,
    code_y: f32,
    caps_y: f32,
    start_y: f32,
    foot_y: f32,
    total_h: f32,
}

impl SectionBands {
    fn compute(vw: f32, vh: f32, narrow: bool) -> Self {
        let hero_h = vh.max(580.0);
        let top_pad = (vw * 0.11).clamp(80.0, 150.0);
        let platforms_h = if narrow { 1120.0 } else { 960.0 } + top_pad;
        let arch_h = if narrow { 1040.0 } else { 780.0 } + top_pad;
        let code_h = if narrow { 1180.0 } else { 820.0 } + top_pad;
        let caps_h = if narrow { 1120.0 } else { 880.0 } + top_pad;
        let start_h = if narrow { 720.0 } else { 580.0 } + top_pad;
        let foot_h = (vw.min(1440.0) / 6.88) + if narrow { 760.0 } else { 560.0 } + top_pad;

        let platforms_y = hero_h;
        let arch_y = platforms_y + platforms_h;
        let code_y = arch_y + arch_h;
        let caps_y = code_y + code_h;
        let start_y = caps_y + caps_h;
        let foot_y = start_y + start_h;
        let total_h = foot_y + foot_h;

        Self {
            hero_h,
            platforms_y,
            arch_y,
            code_y,
            caps_y,
            start_y,
            foot_y,
            total_h,
        }
    }
}

#[derive(Clone, Copy)]
struct AfterimageState {
    old_text: &'static str,
    start_ms: f32,
    dur_ms: f32,
}

/// Main Parallax product homepage view.
pub struct SiteView {
    tube: u32,
    started_at: Instant,
    last_frame: Instant,
    now_ms: f32,

    // Virtual heavy-inertia scrolling + touch drag state
    vscroll: VirtualScroll,
    touch_last_y: Option<f32>,
    ptr_raw: [f32; 2],
    ptr_soft: [f32; 2],

    // Nav & menu
    nav_tubes: [TubeState; 7],
    nav_menu_open: bool,

    // Hero
    hero: HeroState,
    hero_lit: bool,
    hero_tubes: [TubeState; 5],

    // Section reveal states (platforms, arch, code, caps, start, foot)
    section_lit: [bool; 6],
    section_tubes: [TubeState; 6],

    // Platforms hover
    hovered_plat: Option<usize>,

    // Architecture active layer
    hot_layer: usize,

    // Code target showcase
    target_idx: usize,
    target_auto: bool,
    target_last_switch_ms: f32,
    dev_w: [f32; 3],
    dev_h: [f32; 3],
    target_afterimage: Option<AfterimageState>,

    // Capabilities interactive pillar + live 3D depth preview
    active_cap: usize,
    preview_hero: HeroState,
    preview_depth: f32,
    preview_ptr: [f32; 2],
    slider_dragging: bool,
    slider_knob: [f32; 3],
}

impl SiteView {
    pub fn new(tube: u32, reduced_motion: bool) -> Self {
        let now = Instant::now();
        let nav_tubes = std::array::from_fn(|i| {
            TubeState::strike(&format!("nav{i}"), 0.0, 120.0 + i as f32 * 75.0, 1.0, true)
        });
        let hero_tubes = std::array::from_fn(|i| {
            TubeState::strike(&format!("hero{i}"), 1e9, i as f32 * 85.0, 1.0, true)
        });
        let section_tubes =
            std::array::from_fn(|i| TubeState::strike(&format!("sec{i}"), 1e9, 0.0, 1.0, true));
        let initial_tab = &TARGET_TABS[2];
        Self {
            tube,
            started_at: now,
            last_frame: now,
            now_ms: 0.0,
            vscroll: VirtualScroll::default(),
            touch_last_y: None,
            ptr_raw: [0.0, 0.0],
            ptr_soft: [0.0, 0.0],
            nav_tubes,
            nav_menu_open: false,
            hero: HeroState::new(HeroMode::Intro, tube, 6_500.0, reduced_motion),
            hero_lit: reduced_motion,
            hero_tubes,
            section_lit: [reduced_motion; 6],
            section_tubes,
            hovered_plat: None,
            hot_layer: 0,
            target_idx: 2,
            target_auto: true,
            target_last_switch_ms: 0.0,
            dev_w: [initial_tab.w; 3],
            dev_h: [initial_tab.h; 3],
            target_afterimage: None,
            active_cap: 0,
            preview_hero: HeroState::new(HeroMode::Locked, tube, 0.0, reduced_motion),
            preview_depth: 160.0,
            preview_ptr: [0.0, 0.0],
            slider_dragging: false,
            slider_knob: [0.5; 3],
        }
    }

    fn light_hero(&mut self) {
        if self.hero_lit {
            return;
        }
        self.hero_lit = true;
        for (i, tube) in self.hero_tubes.iter_mut().enumerate() {
            *tube = TubeState::strike(&format!("hero{i}"), self.now_ms, i as f32 * 85.0, 1.0, true);
        }
    }

    fn scroll_to_section(&mut self, id: &str, vw: f32, vh: f32, reduced_motion: bool) {
        let bands = SectionBands::compute(vw, vh, vw < NARROW_WIDTH);
        let target_y = match id {
            "top" => 0.0,
            "platforms" => bands.platforms_y - 36.0,
            "architecture" => bands.arch_y - 36.0,
            "code" => bands.code_y - 36.0,
            "capabilities" => bands.caps_y - 36.0,
            "start" => bands.start_y - 36.0,
            _ => 0.0,
        };
        self.vscroll
            .scroll_to(target_y, self.now_ms, 900.0, reduced_motion);
    }

    fn switch_target(&mut self, next: usize) {
        if next == self.target_idx || next >= TARGET_TABS.len() {
            return;
        }
        self.target_afterimage = Some(AfterimageState {
            old_text: TARGET_TABS[self.target_idx].runs,
            start_ms: self.now_ms,
            dur_ms: 520.0,
        });
        self.target_idx = next;
        self.target_last_switch_ms = self.now_ms;
    }

    fn tick(&mut self, vw: f32, vh: f32, bands: SectionBands, reduced_motion: bool) {
        let now = Instant::now();
        let dt_ms = (now.duration_since(self.last_frame).as_secs_f32() * 1000.0).clamp(1.0, 50.0);
        self.last_frame = now;
        self.now_ms = now.duration_since(self.started_at).as_secs_f32() * 1000.0;

        // Update virtual scroll bounds and advance damped scroll simulation
        self.vscroll.set_bounds(bands.total_h, vh);
        self.vscroll.tick(dt_ms, self.now_ms, reduced_motion);

        // Skip hero intro if visitor starts scrolling early
        if self.vscroll.current > 30.0 && self.hero.skip() {
            self.light_hero();
        }

        // Smooth pointer
        self.ptr_soft[0] += (self.ptr_raw[0] - self.ptr_soft[0]) * 0.08;
        self.ptr_soft[1] += (self.ptr_raw[1] - self.ptr_soft[1]) * 0.08;

        // Only tick heavy 3D canvases when their bands are near the viewport
        if self.vscroll.is_visible(0.0, bands.hero_h, vh, 240.0) {
            let scroll_prog = self.vscroll.current / vh.max(1.0);
            if self
                .hero
                .tick(dt_ms, self.ptr_soft, scroll_prog, vw, reduced_motion)
            {
                self.light_hero();
            }
        }
        if self
            .vscroll
            .is_visible(bands.caps_y, bands.start_y, vh, 240.0)
        {
            self.preview_hero.tick(
                dt_ms,
                [self.preview_ptr[0] * 2.2, self.preview_ptr[1] * 2.0],
                0.0,
                vw * 0.45,
                reduced_motion,
            );
        }

        // Reveal sections as visitor scrolls into them (fast scrollers get shorter strikes)
        let reveal_ys = [
            bands.platforms_y + 120.0,
            bands.arch_y + 120.0,
            bands.code_y + 120.0,
            bands.caps_y + 120.0,
            bands.start_y + 120.0,
            bands.foot_y + 80.0,
        ];
        let tempo = tempo_for(self.vscroll.velocity.abs());
        for (i, &ry) in reveal_ys.iter().enumerate() {
            if !self.section_lit[i] && self.vscroll.current + vh >= ry {
                self.section_lit[i] = true;
                self.section_tubes[i] =
                    TubeState::strike(&format!("sec{i}"), self.now_ms, 0.0, tempo, true);
            }
        }

        // Auto-cycle target frame every 3.8s until user clicks a tab
        if self.target_auto && self.now_ms - self.target_last_switch_ms >= 3800.0 {
            let next = (self.target_idx + 1) % TARGET_TABS.len();
            self.switch_target(next);
        }

        // Smooth device frame + 2 lagging echo frames
        let target = &TARGET_TABS[self.target_idx];
        let rates = [0.22_f32, 0.13, 0.08];
        for i in 0..3 {
            let k = if reduced_motion { 1.0 } else { rates[i] };
            self.dev_w[i] += (target.w - self.dev_w[i]) * k;
            self.dev_h[i] += (target.h - self.dev_h[i]) * k;
        }

        // Smooth depth slider knob + 2 lagging echoes
        let sl_target = (self.preview_depth / 320.0).clamp(0.0, 1.0);
        let sl_rates = [if self.slider_dragging { 1.0 } else { 0.30 }, 0.16, 0.09];
        for i in 0..3 {
            let k = if reduced_motion { 1.0 } else { sl_rates[i] };
            self.slider_knob[i] += (sl_target - self.slider_knob[i]) * k;
        }
    }

    fn section_alpha(&self, idx: usize) -> (f32, Option<u32>) {
        if !self.section_lit[idx] {
            return (0.0, None);
        }
        let (a, tint) = self.section_tubes[idx].eval(self.now_ms);
        (a, if tint { Some(self.tube) } else { None })
    }

    fn render_hero(
        &self,
        viewport: (f32, f32),
        hero_h: f32,
        pad: f32,
        narrow: bool,
        reduced_motion: bool,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let (vw, vh) = viewport;
        let free = hero_h - NAV_HEIGHT - TICKER_HEIGHT;
        let layout = if narrow {
            HeroLayout {
                cx: vw * 0.48,
                cy: NAV_HEIGHT + free * 0.27,
                size: (vw * 0.56).min(free * 0.34),
                top: NAV_HEIGHT,
                bottom: TICKER_HEIGHT,
            }
        } else {
            HeroLayout {
                cx: vw * 0.72,
                cy: NAV_HEIGHT + free * 0.47,
                size: (free * 0.58).min(vw * 0.32),
                top: NAV_HEIGHT,
                bottom: TICKER_HEIGHT,
            }
        };

        let scroll_prog = self.vscroll.current / vh.max(1.0);
        let floating = self
            .hero
            .floating_logos(vw, hero_h, layout, scroll_prog, reduced_motion);
        let view_entity = cx.entity().clone();
        let stage = div()
            .id("hero-stage")
            .absolute()
            .inset_0()
            .size_full()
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
                    move |stage_bounds, _, window, cx| {
                        let labels = view_entity.read(cx).hero.paint(
                            window,
                            stage_bounds,
                            layout,
                            scroll_prog,
                            160.0,
                            reduced_motion,
                        );
                        paint_z_labels(window, cx, &labels);
                    },
                )
                .size_full(),
            )
            .children(floating.into_iter().map(|fl| {
                div()
                    .absolute()
                    .left(px(fl.cx - fl.size * 0.5))
                    .top(px(fl.cy - fl.size * 0.5))
                    .child(logo_element(fl.id, fl.size, fl.hex, fl.alpha))
            }));

        let h1_size = if narrow {
            (vw * 0.084).clamp(28.0, 54.0)
        } else {
            (vw * 0.050).clamp(34.0, 74.0)
        };
        let lede_size = (vw * 0.019).clamp(17.0, 26.0);

        let eval = |idx: usize| -> (f32, bool) {
            if self.hero_lit {
                self.hero_tubes[idx].eval(self.now_ms)
            } else {
                (0.0, false)
            }
        };
        let (a0, t0) = eval(0);
        let (a1, t1) = eval(1);
        let (a2, t2) = eval(2);
        let (a3, _) = eval(3);
        let (a_tick, _) = eval(4);

        let copy_dx = if narrow { 0.0 } else { self.ptr_soft[0] * -6.0 };
        let copy_dy =
            self.vscroll.current * 0.16 + if narrow { 0.0 } else { self.ptr_soft[1] * -4.0 };

        let hero_copy = div()
            .absolute()
            .left(px(pad + copy_dx))
            .when(narrow, |d| d.bottom(px(82.0 - copy_dy)).right(px(pad)))
            .when(!narrow, |d| {
                d.top(px(NAV_HEIGHT + free * 0.5 - 175.0 + copy_dy))
                    .w(px((vw * 0.56).min(780.0)))
            })
            .flex()
            .flex_col()
            .gap(px(if narrow { 16.0 } else { 24.0 }))
            .child(
                div()
                    .flex()
                    .flex_row()
                    .items_center()
                    .gap(px(10.0))
                    .child(sheared_bar_element(
                        10.0,
                        16.0,
                        if t0 { WHITE } else { self.tube },
                    ))
                    .child(
                        div()
                            .font_family(FONT_MONO)
                            .text_size(px(13.0))
                            .text_color(colour_alpha(STEEL, a0))
                            .child(VERSION_BADGE),
                    ),
            )
            .child(
                div()
                    .id("hero-h1")
                    .role(Role::Heading)
                    .aria_level(1)
                    .aria_label("One GPUI app. Every platform.")
                    .flex()
                    .flex_col()
                    .child(
                        div()
                            .font_family(FONT_SANS)
                            .font_weight(FontWeight::EXTRA_BOLD)
                            .text_size(px(h1_size))
                            .line_height(px(h1_size * 0.94))
                            .whitespace_nowrap()
                            .text_color(colour_alpha(if t0 { self.tube } else { WHITE }, a0))
                            .child("ONE GPUI APP."),
                    )
                    .child(outlined_text(
                        "EVERY PLATFORM.",
                        h1_size,
                        false,
                        self.tube,
                        a1,
                        if t1 { Some(self.tube) } else { None },
                    )),
            )
            .child(
                div()
                    .max_w(px(580.0))
                    .font_family(FONT_SANS)
                    .font_weight(FontWeight::NORMAL)
                    .text_size(px(lede_size))
                    .line_height(px(lede_size * 1.24))
                    .text_color(colour_alpha(if t2 { self.tube } else { ASH }, a2))
                    .child("Write a GPUI app once in Rust. Ship it to Android, iOS, the web, macOS, Windows and Linux — with Flutter's touch, scroll and text-input feel."),
            )
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .items_center()
                    .gap(px(14.0))
                    .child(
                        px_btn("hero-get-started", "Get started →", true, narrow, self.tube, a3)
                            .on_click(cx.listener(move |this, _, window, cx| {
                                let vp = window.viewport_size();
                                this.scroll_to_section(
                                    "start",
                                    f32::from(vp.width),
                                    f32::from(vp.height),
                                    cx.reduce_motion(),
                                );
                                cx.notify();
                            })),
                    )
                    .child(
                        px_btn("hero-docs", "Documentation", false, narrow, self.tube, a3)
                            .on_click(|_, _, cx| cx.open_url(DOCS_URL)),
                    )
                    .child(
                        px_btn("hero-star", "GitHub", false, narrow, self.tube, a3)
                            .on_click(|_, _, cx| cx.open_url(GITHUB_URL)),
                    ),
            );

        let ticker_shift = if reduced_motion {
            0.0
        } else {
            -((self.now_ms * 0.045) % 1400.0)
        };
        let ticker = div()
            .absolute()
            .left_0()
            .right_0()
            .bottom_0()
            .h(px(TICKER_HEIGHT))
            .overflow_hidden()
            .bg(colour_alpha(WHITE, a_tick))
            .flex()
            .items_center()
            .child(
                div()
                    .flex()
                    .flex_row()
                    .items_center()
                    .ml(px(ticker_shift))
                    .children((0..3).flat_map(|_| {
                        TICKER_ITEMS.iter().map(move |&label| {
                            div()
                                .flex()
                                .flex_row()
                                .items_center()
                                .gap(px(28.0))
                                .pr(px(28.0))
                                .font_family(FONT_SANS)
                                .font_weight(FontWeight::EXTRA_BOLD)
                                .text_size(px(17.0))
                                .text_color(colour_alpha(BLACK, a_tick))
                                .whitespace_nowrap()
                                .child(label)
                                .child(
                                    div()
                                        .w(px(10.0))
                                        .h(px(10.0))
                                        .bg(colour_alpha(BLACK, a_tick)),
                                )
                        })
                    })),
            );

        div()
            .relative()
            .w_full()
            .h(px(hero_h))
            .overflow_hidden()
            .child(stage)
            .child(hero_copy)
            .child(ticker)
            .into_any_element()
    }

    fn render_platforms(
        &self,
        vw: f32,
        pad: f32,
        narrow: bool,
        vy: f32,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let (alpha, tint) = self.section_alpha(0);
        let h2_size = (vw * 0.080).clamp(34.0, 116.0);
        let lede_size = (vw * 0.017).clamp(18.0, 24.0);
        let plat_size = (vw * 0.082).clamp(40.0, 116.0);
        let top_pad = (vw * 0.11).clamp(80.0, 150.0);

        div()
            .w_full()
            .max_w(px(1440.0))
            .mx_auto()
            .pt(px(top_pad))
            .px(px(pad))
            .flex()
            .flex_col()
            .child(echo_heading(
                "sec-platforms-h2",
                &["Every platform"],
                h2_size,
                (self.ptr_soft[0], vy),
                alpha,
                tint,
                2,
            ))
            .child(
                div()
                    .mt(px(24.0))
                    .max_w(px(680.0))
                    .font_family(FONT_SANS)
                    .text_size(px(lede_size))
                    .line_height(px(lede_size * 1.28))
                    .text_color(colour_alpha(ASH, alpha))
                    .child("Six targets, one codebase, one CLI. Parallax fills only what upstream GPUI leaves out — and keeps every upstream renderer."),
            )
            .child(
                div()
                    .mt(px((vw * 0.05).clamp(40.0, 80.0)))
                    .flex()
                    .flex_col()
                    .gap(px((vw * 0.030).clamp(24.0, 44.0)))
                    .children(PLATFORMS.iter().enumerate().map(|(i, p)| {
                        let hovered = self.hovered_plat == Some(i);
                        let z_dir = if i % 2 == 1 { -1.0 } else { 1.0 };
                        let parallax_x =
                            ((self.vscroll.current - 900.0) * 0.025 * z_dir).clamp(-22.0, 22.0);
                        div()
                            .id(("plat-row", i))
                            .flex()
                            .when(narrow, |d| d.flex_col().gap(px(10.0)))
                            .when(!narrow, |d| d.flex_row().items_center().gap(px(28.0)))
                            .on_hover(cx.listener(move |this, is_hovered: &bool, _, cx| {
                                if *is_hovered {
                                    this.hovered_plat = Some(i);
                                } else if this.hovered_plat == Some(i) {
                                    this.hovered_plat = None;
                                }
                                cx.notify();
                            }))
                            .child(
                                div()
                                    .when(!narrow, |d| d.w(px(vw.min(1440.0) * 0.40)))
                                    .pl(px(parallax_x.max(0.0)))
                                    .child(outlined_text(
                                        p.name,
                                        plat_size,
                                        hovered,
                                        self.tube,
                                        alpha,
                                        tint,
                                    )),
                            )
                            .child(
                                div()
                                    .w(px(130.0))
                                    .flex()
                                    .flex_row()
                                    .items_center()
                                    .gap(px(14.0))
                                    .children(p.logos.iter().map(|&id| {
                                        logo_element(
                                            id,
                                            34.0,
                                            if hovered { self.tube } else { WHITE },
                                            alpha,
                                        )
                                    })),
                            )
                            .child(
                                div()
                                    .flex_1()
                                    .max_w(px(460.0))
                                    .flex()
                                    .flex_col()
                                    .gap(px(4.0))
                                    .font_family(FONT_SANS)
                                    .text_size(px(16.0))
                                    .line_height(px(23.0))
                                    .child(
                                        div()
                                            .font_weight(FontWeight::SEMIBOLD)
                                            .text_color(colour_alpha(WHITE, alpha))
                                            .child(p.sub),
                                    )
                                    .child(
                                        div()
                                            .text_color(colour_alpha(ASH, alpha))
                                            .child(p.text),
                                    )
                                    .child(
                                        div()
                                            .font_family(FONT_MONO)
                                            .text_size(px(12.0))
                                            .text_color(colour_alpha(
                                                if hovered { self.tube } else { STEEL },
                                                alpha,
                                            ))
                                            .child(p.cmd),
                                    ),
                            )
                    })),
            )
            .into_any_element()
    }

    fn render_architecture(
        &self,
        vw: f32,
        pad: f32,
        narrow: bool,
        vy: f32,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let (alpha, tint) = self.section_alpha(1);
        let h2_size = (vw * 0.080).clamp(34.0, 116.0);
        let lede_size = (vw * 0.017).clamp(18.0, 24.0);
        let top_pad = (vw * 0.11).clamp(80.0, 150.0);
        let stack_h = (vw * 0.36).clamp(300.0, 460.0);

        let list =
            div()
                .flex_1()
                .flex()
                .flex_col()
                .gap(px(6.0))
                .children(LAYERS.iter().enumerate().map(|(i, &(name, desc))| {
                    let hot = i == self.hot_layer;
                    div()
                        .id(("layer", i))
                        .cursor_pointer()
                        .flex()
                        .flex_row()
                        .items_start()
                        .gap(px(14.0))
                        .py(px(14.0))
                        .pl(px(if hot { 8.0 } else { 0.0 }))
                        .on_hover(cx.listener(move |this, is_hovered: &bool, _, cx| {
                            if *is_hovered && this.hot_layer != i {
                                this.hot_layer = i;
                                cx.notify();
                            }
                        }))
                        .on_click(cx.listener(move |this, _, _, cx| {
                            this.hot_layer = i;
                            cx.notify();
                        }))
                        .child(div().pt(px(4.0)).child(sheared_bar_element(
                            12.0,
                            22.0,
                            if hot { self.tube } else { STEEL },
                        )))
                        .child(
                            div()
                                .flex()
                                .flex_col()
                                .gap(px(6.0))
                                .child(
                                    div()
                                        .font_family(FONT_SANS)
                                        .font_weight(FontWeight::EXTRA_BOLD)
                                        .text_size(px(24.0))
                                        .line_height(px(26.0))
                                        .text_color(colour_alpha(
                                            if hot { WHITE } else { STEEL },
                                            alpha,
                                        ))
                                        .child(name.to_uppercase()),
                                )
                                .child(
                                    div()
                                        .max_w(px(460.0))
                                        .font_family(FONT_SANS)
                                        .text_size(px(16.0))
                                        .line_height(px(23.0))
                                        .text_color(colour_alpha(
                                            if hot { WHITE } else { STEEL },
                                            alpha,
                                        ))
                                        .child(desc),
                                ),
                        )
                }));

        let stack = div().flex_1().child(viewpoints_stack_canvas(
            self.hot_layer,
            self.ptr_soft[0],
            self.ptr_soft[1],
            self.tube,
            alpha,
            stack_h,
        ));

        div()
            .w_full()
            .max_w(px(1440.0))
            .mx_auto()
            .pt(px(top_pad))
            .px(px(pad))
            .flex()
            .flex_col()
            .child(echo_heading(
                "sec-arch-h2",
                &["One scene,", "many viewpoints"],
                h2_size,
                (self.ptr_soft[0], vy),
                alpha,
                tint,
                2,
            ))
            .child(
                div()
                    .mt(px(24.0))
                    .max_w(px(660.0))
                    .font_family(FONT_SANS)
                    .text_size(px(lede_size))
                    .line_height(px(lede_size * 1.28))
                    .text_color(colour_alpha(ASH, alpha))
                    .child("Port before write. Parallax builds on upstream GPUI and ports battle-tested touch, IME, and scroll physics from Flutter."),
            )
            .child({
                let row = div().mt(px((vw * 0.05).clamp(40.0, 80.0))).flex();
                if narrow {
                    row.flex_col().gap(px(32.0)).child(stack).child(list)
                } else {
                    row.flex_row()
                        .items_center()
                        .gap(px(48.0))
                        .child(list)
                        .child(stack)
                }
            })
            .into_any_element()
    }

    fn render_code(
        &self,
        vw: f32,
        pad: f32,
        narrow: bool,
        vy: f32,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let (alpha, tint) = self.section_alpha(2);
        let h2_size = (vw * 0.080).clamp(34.0, 116.0);
        let lede_size = (vw * 0.017).clamp(18.0, 24.0);
        let top_pad = (vw * 0.11).clamp(80.0, 150.0);

        let code_block = div()
            .flex_1()
            .min_w_0()
            .overflow_hidden()
            .p(px(20.0))
            .border_2()
            .border_color(colour_alpha(GRAPHITE, alpha))
            .bg(colour_alpha(BLACK, alpha))
            .font_family(FONT_MONO)
            .text_size(px(13.0))
            .line_height(px(22.0))
            .text_color(colour_alpha(ASH, alpha))
            .children(REAL_CODE_SAMPLE.lines().map(|line| {
                div()
                    .overflow_hidden()
                    .child(if line.is_empty() { " " } else { line })
            }));

        let tabs = div().flex().flex_row().flex_wrap().gap(px(24.0)).children(
            TARGET_TABS.iter().enumerate().map(|(i, t)| {
                let selected = i == self.target_idx;
                div()
                    .id(("target-tab", i))
                    .role(Role::Tab)
                    .cursor_pointer()
                    .min_h(px(44.0))
                    .flex()
                    .flex_col()
                    .justify_center()
                    .border_b_2()
                    .border_color(colour_alpha(if selected { WHITE } else { BLACK }, alpha))
                    .font_family(FONT_SANS)
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_size(px(15.0))
                    .text_color(colour_alpha(if selected { WHITE } else { STEEL }, alpha))
                    .hover(|s| s.text_color(colour(self.tube)))
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.target_auto = false;
                        this.switch_target(i);
                        cx.notify();
                    }))
                    .child(t.tab)
            }),
        );

        let max_dev_w = if narrow {
            (vw - pad * 2.0 - 24.0).max(200.0)
        } else {
            420.0
        };
        let w0 = self.dev_w[0].min(max_dev_w);
        let h0 = self.dev_h[0];
        let w1 = self.dev_w[1].min(max_dev_w);
        let h1 = self.dev_h[1];
        let w2 = self.dev_w[2].min(max_dev_w);
        let h2 = self.dev_h[2];

        let chrome = match self.target_idx {
            0 | 1 => div()
                .absolute()
                .top(px(12.0))
                .left(px(w0 * 0.5 - 20.0))
                .w(px(40.0))
                .h(px(2.0))
                .bg(colour_alpha(WHITE, alpha))
                .into_any_element(),
            2 => div()
                .absolute()
                .left(px(-16.0))
                .right(px(-16.0))
                .bottom(px(-14.0))
                .h(px(2.0))
                .bg(colour_alpha(WHITE, alpha))
                .into_any_element(),
            _ => div()
                .absolute()
                .top_0()
                .left_0()
                .right_0()
                .h(px(28.0))
                .border_b_2()
                .border_color(colour_alpha(WHITE, alpha))
                .into_any_element(),
        };

        let active_target = &TARGET_TABS[self.target_idx];
        let dev_frame = div()
            .relative()
            .w_full()
            .h(px(312.0))
            .child(
                div()
                    .absolute()
                    .left(px(16.0))
                    .top(px(16.0))
                    .w(px(w2))
                    .h(px(h2))
                    .border_2()
                    .border_color(colour_alpha(GRAPHITE, alpha)),
            )
            .child(
                div()
                    .absolute()
                    .left(px(8.0))
                    .top(px(8.0))
                    .w(px(w1))
                    .h(px(h1))
                    .border_2()
                    .border_color(colour_alpha(STEEL, alpha)),
            )
            .child(
                div()
                    .absolute()
                    .left_0()
                    .top_0()
                    .w(px(w0))
                    .h(px(h0))
                    .border_2()
                    .border_color(colour_alpha(WHITE, alpha))
                    .bg(colour_alpha(BLACK, alpha))
                    .flex()
                    .flex_col()
                    .items_center()
                    .justify_center()
                    .gap(px(10.0))
                    .child(chrome)
                    .child(
                        div()
                            .font_family(FONT_SANS)
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_size(px(15.0))
                            .text_color(colour_alpha(WHITE, alpha))
                            .child("Count: 0"),
                    )
                    .child(
                        div()
                            .px(px(12.0))
                            .py(px(6.0))
                            .border_2()
                            .border_color(colour_alpha(self.tube, alpha))
                            .font_family(FONT_SANS)
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_size(px(12.0))
                            .text_color(colour_alpha(WHITE, alpha))
                            .child("Add one"),
                    ),
            );

        let after_el = self.target_afterimage.and_then(|ai| {
            let p = (self.now_ms - ai.start_ms) / ai.dur_ms;
            if (0.0..1.0).contains(&p) {
                Some(
                    div()
                        .absolute()
                        .left_0()
                        .top_0()
                        .font_family(FONT_SANS)
                        .font_weight(FontWeight::MEDIUM)
                        .text_size(px(13.0))
                        .text_color(colour_alpha(STEEL, (1.0 - p) * 0.5))
                        .child(ai.old_text),
                )
            } else {
                None
            }
        });

        let target_col = div()
            .flex_1()
            .min_w_0()
            .overflow_hidden()
            .flex()
            .flex_col()
            .gap(px(20.0))
            .child(tabs)
            .child(dev_frame)
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(6.0))
                    .child(
                        div()
                            .relative()
                            .font_family(FONT_SANS)
                            .font_weight(FontWeight::MEDIUM)
                            .text_size(px(13.0))
                            .text_color(colour_alpha(STEEL, alpha))
                            .children(after_el)
                            .child(active_target.runs),
                    )
                    .child(
                        div()
                            .font_family(FONT_MONO)
                            .text_size(px(13.0))
                            .text_color(colour_alpha(self.tube, alpha))
                            .child(format!("$ {}", active_target.cmd)),
                    )
                    .child(
                        div()
                            .max_w(px(420.0))
                            .font_family(FONT_SANS)
                            .text_size(px(14.0))
                            .line_height(px(20.0))
                            .text_color(colour_alpha(ASH, alpha))
                            .child(active_target.detail),
                    ),
            );

        div()
            .w_full()
            .max_w(px(1440.0))
            .mx_auto()
            .pt(px(top_pad))
            .px(px(pad))
            .flex()
            .flex_col()
            .child(echo_heading(
                "sec-code-h2",
                &["Write it once"],
                h2_size,
                (self.ptr_soft[0], vy),
                alpha,
                tint,
                2,
            ))
            .child(
                div()
                    .mt(px(24.0))
                    .max_w(px(660.0))
                    .font_family(FONT_SANS)
                    .text_size(px(lede_size))
                    .line_height(px(lede_size * 1.28))
                    .text_color(colour_alpha(ASH, alpha))
                    .child("One facade crate (`parallax = \"0.4\"`) re-exports GPUI, widgets, motion, and every platform entry point. Platform feel is applied automatically before your code runs."),
            )
            .child(
                div()
                    .mt(px((vw * 0.05).clamp(40.0, 80.0)))
                    .flex()
                    .when(narrow, |d| d.flex_col().gap(px(32.0)))
                    .when(!narrow, |d| d.flex_row().items_start().gap(px(44.0)))
                    .child(code_block)
                    .child(target_col),
            )
            .into_any_element()
    }

    fn render_capabilities(
        &self,
        vw: f32,
        pad: f32,
        narrow: bool,
        vy: f32,
        reduced_motion: bool,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let (alpha, tint) = self.section_alpha(3);
        let h2_size = (vw * 0.080).clamp(34.0, 116.0);
        let lede_size = (vw * 0.017).clamp(18.0, 24.0);
        let top_pad = (vw * 0.11).clamp(80.0, 150.0);
        let cap = &CAPABILITIES[self.active_cap];

        let selector = div().flex().flex_row().flex_wrap().gap(px(12.0)).children(
            CAPABILITIES.iter().enumerate().map(|(i, c)| {
                let active = i == self.active_cap;
                div()
                    .id(("cap-tab", i))
                    .role(Role::Tab)
                    .cursor_pointer()
                    .min_h(px(44.0))
                    .px(px(18.0))
                    .border_2()
                    .border_color(colour_alpha(
                        if active { self.tube } else { GRAPHITE },
                        alpha,
                    ))
                    .bg(colour_alpha(if active { WHITE } else { BLACK }, alpha))
                    .text_color(colour_alpha(if active { BLACK } else { WHITE }, alpha))
                    .flex()
                    .flex_row()
                    .items_center()
                    .gap(px(10.0))
                    .font_family(FONT_SANS)
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_size(px(15.0))
                    .hover(|s| s.border_color(colour(self.tube)))
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.active_cap = i;
                        cx.notify();
                    }))
                    .child(
                        div()
                            .font_family(FONT_MONO)
                            .text_size(px(12.0))
                            .text_color(colour_alpha(if active { BLACK } else { STEEL }, alpha))
                            .child(c.num),
                    )
                    .child(c.title)
            }),
        );

        let detail_card = div()
            .flex_1()
            .min_w_0()
            .overflow_hidden()
            .p(px(28.0))
            .border_2()
            .border_color(colour_alpha(WHITE, alpha))
            .bg(colour_alpha(BLACK, alpha))
            .flex()
            .flex_col()
            .gap(px(18.0))
            .child(
                div()
                    .font_family(FONT_MONO)
                    .text_size(px(13.0))
                    .text_color(colour_alpha(self.tube, alpha))
                    .child(cap.crate_name),
            )
            .child(
                div()
                    .id("cap-title-h3")
                    .role(Role::Heading)
                    .aria_level(3)
                    .font_family(FONT_SANS)
                    .font_weight(FontWeight::EXTRA_BOLD)
                    .text_size(px(if narrow { 26.0 } else { 32.0 }))
                    .line_height(px(if narrow { 28.0 } else { 34.0 }))
                    .text_color(colour_alpha(WHITE, alpha))
                    .child(cap.title.to_uppercase()),
            )
            .child(
                div()
                    .font_family(FONT_SANS)
                    .text_size(px(16.0))
                    .line_height(px(24.0))
                    .text_color(colour_alpha(ASH, alpha))
                    .child(cap.summary),
            )
            .child(div().pt(px(8.0)).flex().flex_col().gap(px(10.0)).children(
                cap.bullets.iter().map(|&b| {
                    div()
                        .min_w_0()
                        .flex()
                        .flex_row()
                        .items_start()
                        .gap(px(12.0))
                        .child(
                            div()
                                .pt(px(4.0))
                                .child(sheared_bar_element(8.0, 14.0, self.tube)),
                        )
                        .child(
                            div()
                                .flex_1()
                                .min_w_0()
                                .font_family(if self.active_cap == 0 {
                                    FONT_MONO
                                } else {
                                    FONT_SANS
                                })
                                .text_size(px(if self.active_cap == 0 { 13.0 } else { 15.0 }))
                                .line_height(px(21.0))
                                .text_color(colour_alpha(WHITE, alpha))
                                .child(b),
                        )
                }),
            ));

        // Interactive live 3D depth preview (built in GPUI canvas + custom depth slider)
        let p_depth = self.preview_depth;
        let view_entity = cx.entity().clone();
        let slider_w = if narrow {
            (vw - pad * 2.0).clamp(180.0, 280.0)
        } else {
            280.0
        };
        let live_stage = div()
            .flex_1()
            .min_w_0()
            .overflow_hidden()
            .flex()
            .flex_col()
            .gap(px(14.0))
            .child(
                div()
                    .id("cap-3d-stage")
                    .w_full()
                    .h(px(320.0))
                    .border_2()
                    .border_color(colour_alpha(GRAPHITE, alpha))
                    .cursor_crosshair()
                    .on_mouse_move(cx.listener(move |this, e: &MouseMoveEvent, window, _| {
                        let vp = window.viewport_size();
                        let x = ((f32::from(e.position.x) / f32::from(vp.width).max(1.0)) * 2.0
                            - 1.0)
                            .clamp(-1.0, 1.0);
                        let y = ((f32::from(e.position.y) / f32::from(vp.height).max(1.0)) * 2.0
                            - 1.0)
                            .clamp(-1.0, 1.0);
                        this.preview_ptr = [x, y];
                    }))
                    .child(
                        canvas(
                            |_, _, _| (),
                            move |stage_b, _, window, cx| {
                                let w = f32::from(stage_b.size.width);
                                let h = f32::from(stage_b.size.height);
                                let layout = HeroLayout {
                                    cx: w * 0.44,
                                    cy: h * 0.50,
                                    size: (h * 0.68).min(w * 0.48),
                                    top: 0.0,
                                    bottom: 0.0,
                                };
                                let labels = view_entity.read(cx).preview_hero.paint(
                                    window,
                                    stage_b,
                                    layout,
                                    0.0,
                                    p_depth,
                                    reduced_motion,
                                );
                                paint_z_labels(window, cx, &labels);
                            },
                        )
                        .size_full(),
                    ),
            )
            .child(
                div()
                    .flex()
                    .flex_row()
                    .items_center()
                    .justify_between()
                    .font_family(FONT_MONO)
                    .text_size(px(12.0))
                    .text_color(colour_alpha(STEEL, alpha))
                    .child("LIVE GPUI CANVAS · MOVE POINTER TO ORBIT")
                    .child(format!("Z-GAP {}px", self.preview_depth.round() as i32)),
            )
            .child(
                div()
                    .id("cap-depth-slider")
                    .role(Role::Slider)
                    .aria_label("Depth between copies")
                    .relative()
                    .w(px(slider_w))
                    .h(px(36.0))
                    .cursor_pointer()
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(move |this, e: &MouseDownEvent, window, cx| {
                            this.slider_dragging = true;
                            let vp_w = f32::from(window.viewport_size().width);
                            let base_x = if vp_w < NARROW_WIDTH {
                                pad
                            } else {
                                vp_w * 0.52
                            };
                            let rel =
                                ((f32::from(e.position.x) - base_x) / slider_w).clamp(0.0, 1.0);
                            this.preview_depth = ((rel * 320.0) / 4.0).round() * 4.0;
                            cx.notify();
                        }),
                    )
                    .on_mouse_move(cx.listener(move |this, e: &MouseMoveEvent, window, cx| {
                        if this.slider_dragging {
                            let vp_w = f32::from(window.viewport_size().width);
                            let base_x = if vp_w < NARROW_WIDTH {
                                pad
                            } else {
                                vp_w * 0.52
                            };
                            let rel =
                                ((f32::from(e.position.x) - base_x) / slider_w).clamp(0.0, 1.0);
                            this.preview_depth = ((rel * 320.0) / 4.0).round() * 4.0;
                            cx.notify();
                        }
                    }))
                    .on_mouse_up(
                        MouseButton::Left,
                        cx.listener(|this, _, _, cx| {
                            this.slider_dragging = false;
                            cx.notify();
                        }),
                    )
                    .child(
                        div()
                            .absolute()
                            .left_0()
                            .right_0()
                            .top(px(17.0))
                            .h(px(2.0))
                            .bg(colour_alpha(WHITE, alpha)),
                    )
                    .child(
                        div()
                            .absolute()
                            .top(px(8.0))
                            .left(px(self.slider_knob[2] * (slider_w - 18.0)))
                            .w(px(18.0))
                            .h(px(18.0))
                            .bg(colour_alpha(GRAPHITE, alpha)),
                    )
                    .child(
                        div()
                            .absolute()
                            .top(px(8.0))
                            .left(px(self.slider_knob[1] * (slider_w - 18.0)))
                            .w(px(18.0))
                            .h(px(18.0))
                            .bg(colour_alpha(STEEL, alpha)),
                    )
                    .child(
                        div()
                            .absolute()
                            .top(px(8.0))
                            .left(px(self.slider_knob[0] * (slider_w - 18.0)))
                            .w(px(18.0))
                            .h(px(18.0))
                            .bg(colour_alpha(WHITE, alpha)),
                    ),
            );

        div()
            .w_full()
            .max_w(px(1440.0))
            .mx_auto()
            .overflow_hidden()
            .pt(px(top_pad))
            .px(px(pad))
            .flex()
            .flex_col()
            .child(echo_heading(
                "sec-caps-h2",
                &["What's in", "the box"],
                h2_size,
                (self.ptr_soft[0], vy),
                alpha,
                tint,
                2,
            ))
            .child(
                div()
                    .mt(px(24.0))
                    .max_w(px(680.0))
                    .font_family(FONT_SANS)
                    .text_size(px(lede_size))
                    .line_height(px(lede_size * 1.28))
                    .text_color(colour_alpha(ASH, alpha))
                    .child("Everything needed to ship a real cross-platform GPUI app — from mobile builds and native OS dialogs to accessibility and motion. Even this page is compiled with Parallax."),
            )
            .child(div().mt(px(36.0)).child(selector))
            .child(
                div()
                    .w_full()
                    .mt(px(28.0))
                    .flex()
                    .when(narrow, |d| d.flex_col().gap(px(28.0)))
                    .when(!narrow, |d| d.flex_row().items_start().gap(px(36.0)))
                    .child(detail_card)
                    .child(live_stage),
            )
            .into_any_element()
    }

    fn render_start(
        &self,
        vw: f32,
        pad: f32,
        narrow: bool,
        vy: f32,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let (alpha, tint) = self.section_alpha(4);
        let h2_size = (vw * 0.080).clamp(34.0, 116.0);
        let lede_size = (vw * 0.017).clamp(18.0, 24.0);
        let top_pad = (vw * 0.11).clamp(80.0, 150.0);

        let code_box = |title: &'static str, body: &'static str| {
            div()
                .flex_1()
                .min_w_0()
                .overflow_hidden()
                .p(px(20.0))
                .border_2()
                .border_color(colour_alpha(GRAPHITE, alpha))
                .bg(colour_alpha(BLACK, alpha))
                .flex()
                .flex_col()
                .gap(px(12.0))
                .child(
                    div()
                        .font_family(FONT_MONO)
                        .text_size(px(12.0))
                        .text_color(colour_alpha(self.tube, alpha))
                        .child(title),
                )
                .child(
                    div()
                        .font_family(FONT_MONO)
                        .text_size(px(13.0))
                        .line_height(px(22.0))
                        .text_color(colour_alpha(ASH, alpha))
                        .children(body.lines().map(|l| {
                            div()
                                .overflow_hidden()
                                .child(if l.is_empty() { " " } else { l })
                        })),
                )
        };

        div()
            .w_full()
            .max_w(px(1440.0))
            .mx_auto()
            .pt(px(top_pad))
            .px(px(pad))
            .flex()
            .flex_col()
            .child(echo_heading(
                "sec-start-h2",
                &["Ship it", "everywhere"],
                h2_size,
                (self.ptr_soft[0], vy),
                alpha,
                tint,
                2,
            ))
            .child(
                div()
                    .mt(px(24.0))
                    .max_w(px(660.0))
                    .font_family(FONT_SANS)
                    .text_size(px(lede_size))
                    .line_height(px(lede_size * 1.28))
                    .text_color(colour_alpha(ASH, alpha))
                    .child("Open source under Apache 2.0. Add `parallax = \"0.4\"` from crates.io and run on every target with `cargo parallax`."),
            )
            .child(
                div()
                    .mt(px(36.0))
                    .flex()
                    .when(narrow, |d| d.flex_col().gap(px(20.0)))
                    .when(!narrow, |d| d.flex_row().gap(px(24.0)))
                    .child(code_box("CARGO.TOML + PARALLAX.TOML", QUICKSTART_TOML))
                    .child(code_box("TERMINAL", QUICKSTART_SH)),
            )
            .child(
                div()
                    .mt(px(32.0))
                    .flex()
                    .flex_wrap()
                    .gap(px(14.0))
                    .child(
                        px_btn("cta-guide", "Getting started →", true, narrow, self.tube, alpha)
                            .on_click(|_, _, cx| cx.open_url(GETTING_STARTED_URL)),
                    )
                    .child(
                        px_btn("cta-crates", "crates.io", false, narrow, self.tube, alpha)
                            .on_click(|_, _, cx| cx.open_url(CRATES_URL)),
                    )
                    .child(
                        px_btn("cta-roadmap", "Roadmap", false, narrow, self.tube, alpha)
                            .on_click(|_, _, cx| cx.open_url(ROADMAP_URL)),
                    )
                    .child(
                        px_btn("cta-top", "Back to top", false, narrow, self.tube, alpha)
                            .on_click(cx.listener(|this, _, window, cx| {
                                let vp = window.viewport_size();
                                this.scroll_to_section(
                                    "top",
                                    f32::from(vp.width),
                                    f32::from(vp.height),
                                    cx.reduce_motion(),
                                );
                                cx.notify();
                            })),
                    ),
            )
            .into_any_element()
    }

    fn render_footer(
        &self,
        vw: f32,
        pad: f32,
        narrow: bool,
        vy: f32,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let (alpha, tint) = self.section_alpha(5);
        let top_pad = (vw * 0.11).clamp(80.0, 150.0);
        let word_w = (vw.min(1440.0) - pad * 2.0).max(240.0);
        let word_h = word_w / 6.88;
        let mx = self.ptr_soft[0];
        let cqw = vw * 0.011;
        let g1_off = (cqw - mx * 8.0, cqw + vy);
        let g2_off = (cqw * 2.0 - mx * 16.0, cqw * 2.0 + vy * 2.0);
        let front_hex = tint.unwrap_or(WHITE);

        let foot_word = canvas(
            |_, _, _| (),
            move |b, _, window, _| {
                if alpha <= 0.001 {
                    return;
                }
                paint_wordmark(window, b, g2_off, [(alpha, GRAPHITE); 8]);
                paint_wordmark(window, b, g1_off, [(alpha, STEEL); 8]);
                paint_wordmark(window, b, (0.0, 0.0), [(alpha, front_hex); 8]);
            },
        )
        .w_full()
        .h(px(word_h));

        let tube = self.tube;
        let ext_link = move |id: &'static str, label: &'static str, url: &'static str| {
            div()
                .id(id)
                .role(Role::Link)
                .cursor_pointer()
                .py(px(3.0))
                .font_family(FONT_SANS)
                .text_size(px(14.0))
                .text_color(colour_alpha(ASH, alpha))
                .hover(move |s| s.text_color(colour(tube)))
                .on_click(move |_, _, cx| cx.open_url(url))
                .child(label)
        };

        let anchor_link = |id: &'static str,
                           label: &'static str,
                           section: &'static str,
                           cx: &mut Context<Self>| {
            div()
                .id(id)
                .role(Role::Link)
                .cursor_pointer()
                .py(px(3.0))
                .font_family(FONT_SANS)
                .text_size(px(14.0))
                .text_color(colour_alpha(ASH, alpha))
                .hover(move |s| s.text_color(colour(tube)))
                .on_click(cx.listener(move |this, _, window, cx| {
                    let vp = window.viewport_size();
                    this.scroll_to_section(
                        section,
                        f32::from(vp.width),
                        f32::from(vp.height),
                        cx.reduce_motion(),
                    );
                    cx.notify();
                }))
                .child(label)
        };

        let col_heading = |title: &'static str| {
            div()
                .pb(px(10.0))
                .font_family(FONT_MONO)
                .font_weight(FontWeight::SEMIBOLD)
                .text_size(px(12.0))
                .text_color(colour_alpha(WHITE, alpha))
                .child(title)
        };

        let col_project = div()
            .flex_1()
            .min_w(px(140.0))
            .flex()
            .flex_col()
            .gap(px(4.0))
            .child(col_heading("PROJECT"))
            .child(anchor_link("fl-top", "Overview", "top", cx))
            .child(anchor_link("fl-plats", "Platforms", "platforms", cx))
            .child(anchor_link("fl-arch", "Architecture", "architecture", cx))
            .child(anchor_link("fl-caps", "Capabilities", "capabilities", cx))
            .child(ext_link("fl-road", "Roadmap", ROADMAP_URL))
            .child(ext_link("fl-chg", "Changelog", CHANGELOG_URL));

        let col_docs = div()
            .flex_1()
            .min_w(px(140.0))
            .flex()
            .flex_col()
            .gap(px(4.0))
            .child(col_heading("DOCUMENTATION"))
            .child(ext_link("fl-gs", "Getting Started", GETTING_STARTED_URL))
            .child(ext_link("fl-new", "New App Guide", NEW_APP_URL))
            .child(ext_link("fl-touch", "Touch & Mouse", TOUCH_DOCS_URL))
            .child(ext_link("fl-feel", "Platform Feel", PLATFORM_FEEL_URL))
            .child(ext_link("fl-nv", "Native Views", NATIVE_VIEWS_URL))
            .child(ext_link("fl-plug", "Plugins", PLUGINS_URL));

        let col_crates = div()
            .flex_1()
            .min_w(px(140.0))
            .flex()
            .flex_col()
            .gap(px(4.0))
            .child(col_heading("CRATES & TOOLS"))
            .child(ext_link("fl-c-px", "parallax", CRATES_URL))
            .child(ext_link("fl-c-cli", "cargo-parallax", CRATES_CLI_URL))
            .child(ext_link("fl-c-wid", "parallax-widgets", CRATES_WIDGETS_URL))
            .child(ext_link("fl-c-mot", "parallax-motion", CRATES_MOTION_URL))
            .child(ext_link(
                "fl-c-nui",
                "parallax-native-ui",
                CRATES_NATIVE_UI_URL,
            ))
            .child(ext_link("fl-api", "API Stability", API_STABILITY_URL));

        let col_legal = div()
            .flex_1()
            .min_w(px(140.0))
            .flex()
            .flex_col()
            .gap(px(4.0))
            .child(col_heading("LEGAL & COMMUNITY"))
            .child(ext_link("fl-lic", "Apache-2.0 License", LICENSE_URL))
            .child(ext_link("fl-not", "Third-Party NOTICE", NOTICE_URL))
            .child(ext_link("fl-cred", "Credits & Ports", CREDITS_URL))
            .child(ext_link("fl-iss", "GitHub Issues", ISSUES_URL))
            .child(ext_link("fl-disc", "Discussions", DISCUSSIONS_URL))
            .child(ext_link("fl-spon", "Sponsor Parallax", SPONSORS_URL));

        let sponsor_bar = div()
            .mt(px(36.0 + cqw * 2.0))
            .pb(px(28.0))
            .border_b_2()
            .border_color(colour_alpha(GRAPHITE, alpha))
            .flex()
            .flex_wrap()
            .items_center()
            .justify_between()
            .gap(px(16.0))
            .child(
                div()
                    .flex()
                    .flex_row()
                    .flex_wrap()
                    .items_center()
                    .gap(px(12.0))
                    .child(
                        div()
                            .id("foot-sponsor-btn")
                            .role(Role::Link)
                            .cursor_pointer()
                            .min_h(px(44.0))
                            .px(px(20.0))
                            .border_2()
                            .border_color(colour_alpha(self.tube, alpha))
                            .bg(colour_alpha(self.tube, alpha))
                            .text_color(colour_alpha(BLACK, alpha))
                            .flex()
                            .flex_row()
                            .items_center()
                            .gap(px(8.0))
                            .font_family(FONT_SANS)
                            .font_weight(FontWeight::EXTRA_BOLD)
                            .text_size(px(14.0))
                            .hover(|s| s.bg(colour(WHITE)).border_color(colour(WHITE)))
                            .on_click(|_, _, cx| cx.open_url(SPONSORS_URL))
                            .child(heart_icon(15.0, BLACK, alpha))
                            .child("SPONSOR ON GITHUB"),
                    )
                    .child(
                        div()
                            .id("foot-star-btn")
                            .role(Role::Link)
                            .cursor_pointer()
                            .min_h(px(44.0))
                            .px(px(18.0))
                            .border_2()
                            .border_color(colour_alpha(WHITE, alpha))
                            .bg(colour_alpha(BLACK, alpha))
                            .text_color(colour_alpha(WHITE, alpha))
                            .flex()
                            .flex_row()
                            .items_center()
                            .gap(px(8.0))
                            .font_family(FONT_SANS)
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_size(px(15.0))
                            .hover(|s| {
                                s.border_color(colour(self.tube))
                                    .text_color(colour(self.tube))
                            })
                            .on_click(|_, _, cx| cx.open_url(GITHUB_URL))
                            .child(star_icon(15.0, WHITE, alpha))
                            .child("Star on GitHub"),
                    )
                    .child(
                        px_btn(
                            "foot-docs-btn",
                            "Read the Docs",
                            false,
                            true,
                            self.tube,
                            alpha,
                        )
                        .on_click(|_, _, cx| cx.open_url(DOCS_URL)),
                    ),
            )
            .child(
                div()
                    .flex()
                    .flex_row()
                    .flex_wrap()
                    .items_center()
                    .gap(px(10.0))
                    .child(
                        div()
                            .px(px(10.0))
                            .py(px(6.0))
                            .border_2()
                            .border_color(colour_alpha(GRAPHITE, alpha))
                            .font_family(FONT_MONO)
                            .text_size(px(12.0))
                            .text_color(colour_alpha(ASH, alpha))
                            .child("APACHE-2.0"),
                    )
                    .child(
                        div()
                            .px(px(10.0))
                            .py(px(6.0))
                            .border_2()
                            .border_color(colour_alpha(GRAPHITE, alpha))
                            .font_family(FONT_MONO)
                            .text_size(px(12.0))
                            .text_color(colour_alpha(STEEL, alpha))
                            .child("v0.4.1 · BUILT WITH PARALLAX"),
                    ),
            );

        let columns = div()
            .mt(px(32.0))
            .pb(px(32.0))
            .border_b_2()
            .border_color(colour_alpha(CARBON, alpha))
            .flex()
            .flex_wrap()
            .gap(px(if narrow { 28.0 } else { 40.0 }))
            .child(col_project)
            .child(col_docs)
            .child(col_crates)
            .child(col_legal);

        div()
            .w_full()
            .max_w(px(1440.0))
            .mx_auto()
            .overflow_hidden()
            .pt(px(top_pad))
            .pb(px(64.0))
            .px(px(pad))
            .flex()
            .flex_col()
            .child(foot_word)
            .child(sponsor_bar)
            .child(columns)
            .child(
                div()
                    .mt(px(24.0))
                    .flex()
                    .flex_wrap()
                    .justify_between()
                    .gap(px(12.0))
                    .font_family(FONT_MONO)
                    .text_size(px(12.0))
                    .text_color(colour_alpha(STEEL, alpha))
                    .child("© 2026 Syed Ali (xuckless) · Apache-2.0 · Ported code under BSD-3-Clause / MIT / OFL-1.1 (see NOTICE)")
                    .child("github.com/xuckless/parallax"),
            )
            .child(
                div()
                    .mt(px(18.0))
                    .max_w(px(960.0))
                    .font_family(FONT_SANS)
                    .text_size(px(12.0))
                    .line_height(px(18.0))
                    .text_color(colour_alpha(STEEL, alpha))
                    .child("Apple, the Apple logo, iPhone, iPad and macOS are trademarks of Apple Inc. Android is a trademark of Google LLC. Windows is a trademark of the Microsoft group of companies. Linux is the registered trademark of Linus Torvalds, and Tux was drawn by Larry Ewing. WebAssembly, GPUI and all other names and logos belong to their owners. They appear here only to name the platforms Parallax targets. Parallax is an independent open-source project, not affiliated with, sponsored by or endorsed by Zed Industries, Google, Apple or Microsoft."),
            )
            .into_any_element()
    }

    fn render_nav(&self, pad: f32, narrow: bool, cx: &mut Context<Self>) -> AnyElement {
        let (a_brand, t_brand) = self.nav_tubes[0].eval(self.now_ms);
        let brand_hex = if t_brand { self.tube } else { WHITE };

        let brand = div()
            .id("nav-brand")
            .role(Role::Link)
            .aria_label("Parallax home")
            .cursor_pointer()
            .min_h(px(44.0))
            .flex()
            .flex_row()
            .items_center()
            .gap(px(14.0))
            .on_click(cx.listener(|this, _, window, cx| {
                let vp = window.viewport_size();
                this.scroll_to_section(
                    "top",
                    f32::from(vp.width),
                    f32::from(vp.height),
                    cx.reduce_motion(),
                );
                cx.notify();
            }))
            .child(mark_element(
                30.0,
                a_brand,
                if t_brand { Some(self.tube) } else { None },
            ))
            .child(wordmark_element(17.0, brand_hex, a_brand));

        let desktop_nav = div()
            .flex()
            .flex_row()
            .items_center()
            .gap(px(32.0))
            .children(NAV_ITEMS.iter().enumerate().map(|(i, &(id, label))| {
                let (a, tint) = self.nav_tubes[i + 1].eval(self.now_ms);
                let hex = if tint { self.tube } else { WHITE };
                div()
                    .id(("nav-link", i))
                    .role(Role::Link)
                    .cursor_pointer()
                    .min_h(px(44.0))
                    .flex()
                    .items_center()
                    .font_family(FONT_SANS)
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_size(px(15.0))
                    .text_color(colour_alpha(hex, a))
                    .hover(|s| s.text_color(colour(self.tube)))
                    .on_click(cx.listener(move |this, _, window, cx| {
                        let vp = window.viewport_size();
                        this.scroll_to_section(
                            id,
                            f32::from(vp.width),
                            f32::from(vp.height),
                            cx.reduce_motion(),
                        );
                        cx.notify();
                    }))
                    .child(label)
            }))
            .child({
                let (a, tint) = self.nav_tubes[6].eval(self.now_ms);
                let hex = if tint { self.tube } else { WHITE };
                div()
                    .id("nav-gh")
                    .role(Role::Link)
                    .cursor_pointer()
                    .min_h(px(44.0))
                    .flex()
                    .items_center()
                    .font_family(FONT_SANS)
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_size(px(15.0))
                    .text_color(colour_alpha(hex, a))
                    .hover(|s| s.text_color(colour(self.tube)))
                    .on_click(|_, _, cx| cx.open_url(GITHUB_URL))
                    .child("GitHub")
            });

        let mobile_nav = div()
            .relative()
            .child(
                div()
                    .id("nav-menu-btn")
                    .cursor_pointer()
                    .min_h(px(44.0))
                    .px(px(16.0))
                    .border_2()
                    .border_color(colour(WHITE))
                    .bg(colour(BLACK))
                    .flex()
                    .items_center()
                    .gap(px(8.0))
                    .font_family(FONT_SANS)
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_size(px(15.0))
                    .text_color(colour(WHITE))
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.nav_menu_open = !this.nav_menu_open;
                        cx.notify();
                    }))
                    .child("Menu")
                    .child(if self.nav_menu_open { "▲" } else { "▼" }),
            )
            .when(self.nav_menu_open, |d| {
                d.child(
                    div()
                        .absolute()
                        .right_0()
                        .top(px(52.0))
                        .min_w(px(180.0))
                        .bg(colour(BLACK))
                        .border_2()
                        .border_color(colour(WHITE))
                        .flex()
                        .flex_col()
                        .children(NAV_ITEMS.iter().enumerate().map(|(i, &(id, label))| {
                            div()
                                .id(("mob-nav", i))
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
                                .on_click(cx.listener(move |this, _, window, cx| {
                                    this.nav_menu_open = false;
                                    let vp = window.viewport_size();
                                    this.scroll_to_section(
                                        id,
                                        f32::from(vp.width),
                                        f32::from(vp.height),
                                        cx.reduce_motion(),
                                    );
                                    cx.notify();
                                }))
                                .child(label)
                        })),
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
            .flex_row()
            .items_center()
            .justify_between()
            .child(brand)
            .child(if narrow {
                mobile_nav.into_any_element()
            } else {
                desktop_nav.into_any_element()
            })
            .into_any_element()
    }
}

impl Render for SiteView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let vp = window.viewport_size();
        let vw = f32::from(vp.width).max(320.0);
        let vh = f32::from(vp.height).max(480.0);
        let narrow = vw < NARROW_WIDTH;
        let pad = (vw * 0.044).clamp(20.0, 64.0);
        let reduced_motion = cx.reduce_motion();
        let bands = SectionBands::compute(vw, vh, narrow);

        self.tick(vw, vh, bands, reduced_motion);
        window.request_animation_frame();

        let vy = (self.vscroll.velocity * 14.0).clamp(-26.0, 26.0);
        let rule_offset = -(self.vscroll.current * 0.15) % 24.0;

        // Farthest parallax plane: 1px carbon ruled lines every 24px.
        let ruled_bg = canvas(
            |_, _, _| (),
            move |b, _, window, _| {
                let w = f32::from(b.size.width);
                let h = f32::from(b.size.height);
                let ox = f32::from(b.origin.x);
                let oy = f32::from(b.origin.y);
                let line_col = colour(CARBON);
                let mut y = rule_offset;
                while y < h {
                    if y >= 0.0 {
                        window.paint_quad(fill(
                            bounds(point(px(ox), px(oy + y)), size(px(w), px(1.0))),
                            line_col,
                        ));
                    }
                    y += 24.0;
                }
            },
        )
        .absolute()
        .inset_0()
        .size_full();

        // Virtualized right-edge 2px progress rail showing scroll position.
        let scroll_prog = self.vscroll.progress();
        let rail_h = (vh - NAV_HEIGHT).max(1.0);
        let thumb_h = (rail_h * (vh / bands.total_h.max(1.0))).clamp(32.0, rail_h);
        let thumb_y = NAV_HEIGHT + scroll_prog * (rail_h - thumb_h);

        let scroll_rail = div()
            .absolute()
            .top(px(thumb_y))
            .right(px(2.0))
            .w(px(3.0))
            .h(px(thumb_h))
            .bg(colour_alpha(
                if self.vscroll.velocity.abs() > 0.05 {
                    self.tube
                } else {
                    STEEL
                },
                0.85,
            ));

        // Virtual scroll viewport: wheel/touch/keyboard drive `self.vscroll`,
        // which smoothly translates the content stack and culls far-off heavy canvases.
        let virtual_content = div()
            .w_full()
            .mt(self.vscroll.offset_px())
            .flex()
            .flex_col()
            .child(self.render_hero((vw, vh), bands.hero_h, pad, narrow, reduced_motion, cx))
            .child(self.render_platforms(vw, pad, narrow, vy, cx))
            .child(self.render_architecture(vw, pad, narrow, vy, cx))
            .child(self.render_code(vw, pad, narrow, vy, cx))
            .child(self.render_capabilities(vw, pad, narrow, vy, reduced_motion, cx))
            .child(self.render_start(vw, pad, narrow, vy, cx))
            .child(self.render_footer(vw, pad, narrow, vy, cx));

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
                        this.vscroll
                            .scroll_to(this.vscroll.max_scroll, this.now_ms, 600.0, reduced)
                    }
                    _ => return,
                }
                cx.notify();
            }))
            .on_mouse_move(cx.listener(|this, e: &MouseMoveEvent, window, _| {
                let vp = window.viewport_size();
                this.ptr_raw[0] = ((f32::from(e.position.x) / f32::from(vp.width).max(1.0)) * 2.0
                    - 1.0)
                    .clamp(-1.0, 1.0);
                this.ptr_raw[1] = ((f32::from(e.position.y) / f32::from(vp.height).max(1.0)) * 2.0
                    - 1.0)
                    .clamp(-1.0, 1.0);
            }))
            .child(ruled_bg)
            .child(
                div()
                    .absolute()
                    .inset_0()
                    .size_full()
                    .overflow_hidden()
                    .child(virtual_content),
            )
            .child(scroll_rail)
            .child(self.render_nav(pad, narrow, cx))
    }
}
