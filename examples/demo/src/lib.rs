//! Paraphrase: a fake X-style social app on Parallax (examples/demo/README.md), one codebase on iOS, Android, the
//! web, macOS, Windows and Linux. Everything is generated in code: people, posts, pictures, HDR photos and motion.
//!
//! Modules: `data` (the world), `art` (pictures), `theme` (the brand as data), `state` (the app state), `nav` (places,
//! routes and the shell), `post` (the post row), `aside` (the right column), `screens/` (one file per screen),
//! `video/` (the native video player).

mod art;
mod aside;
mod commands;
mod data;
mod nav;
mod options;
mod post;
mod screens;
mod state;
mod theme;
mod video;

use std::cell::Cell;
use std::rc::Rc;
use std::time::Duration;

use parallax::gpui::{
    App, AppContext as _, Bounds, Context, DynamicRange, Entity, InputEvent as _,
    InteractiveElement as _, IntoElement, ParentElement as _, Render, ScrollDelta, ScrollEvent,
    SharedString, Styled as _, TitlebarOptions, TouchPhase, Window, WindowBounds, WindowOptions,
    canvas, div, point, px, size,
};
use parallax::platform::behaviour::device_behaviour;
use parallax::widgets::{self, Root};
use web_time::Instant;

use state::Paraphrase;

// LANE (spaces): the live stage is a parallax-3d Viewport3d.
use parallax_3d as _;

/// The window's view: the shell around the shown place (nav.rs), redrawn when the app state changes. It holds the
/// key context the shortcuts and menu actions live in (commands.rs), and keeps the window's title on the place, as
/// X's "Home / X".
struct Frame {
    app: Entity<Paraphrase>,
    /// The title last given to the window, so the OS is told only on a change.
    title: SharedString,
    /// With `--autoscroll`: when this frame's paint ended, so the probe tells the app's own work from the present.
    painted: Option<Rc<Cell<Instant>>>,
}

impl Render for Frame {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let palette = theme::Palette::of(cx);
        let place = self.app.read(cx).place;
        let title: SharedString =
            format!("{} / Paraphrase", nav::PLACES[place as usize].label).into();
        if title != self.title {
            window.set_window_title(&title);
            self.title = title;
        }
        let frame = div()
            .id("frame")
            .key_context(commands::CONTEXT)
            .size_full()
            // No fill: the shell's Scaffold paints the ground, inside the window's frame where the app draws one.
            .text_color(palette.text)
            .child(nav::shell(&self.app, cx))
            .children(self.painted.clone().map(|painted| {
                canvas(|_, _, _| {}, move |_, _, _, _| painted.set(Instant::now()))
                    .absolute()
                    .size_0()
            }));
        commands::handle(frame, &self.app)
    }
}

/// Geist (SIL OFL 1.1, site/fonts/OFL.txt) in the weights the ramp uses, and Geist Mono for code: every target draws
/// the same type, and the browser, which has no system fonts, has some.
const FONTS: [&[u8]; 5] = [
    include_bytes!("../../../site/fonts/Geist-Regular.ttf"),
    include_bytes!("../../../site/fonts/Geist-Medium.ttf"),
    include_bytes!("../../../site/fonts/Geist-SemiBold.ttf"),
    include_bytes!("../../../site/fonts/Geist-ExtraBold.ttf"),
    include_bytes!("../../../site/fonts/GeistMono-Regular.ttf"),
];

/// Setup once per process, after the facade's: fonts, parallax-widgets and the native UI plugin.
pub fn launch(cx: &mut App) {
    let fonts = FONTS
        .iter()
        .map(|font| std::borrow::Cow::Borrowed(*font))
        .collect();
    if let Err(error) = cx.text_system().add_fonts(fonts) {
        log::error!("paraphrase: cannot load Geist: {error:#}");
    }
    widgets::init(cx);
    parallax_native_ui::init(cx);
    commands::bind(cx);
    parallax_native_ui::set_app_menus(cx, commands::menus());
}

/// Opens the one window: an HDR surface where the renderer has one (others draw it as SDR), the app in `Root` so
/// drawers, sheets and toasts draw above it.
pub fn open_window(cx: &mut App) {
    let behaviour = match device_behaviour() {
        Ok(behaviour) => behaviour,
        Err(error) => {
            log::error!("paraphrase: no behaviour row for this target: {error}");
            return;
        }
    };
    let options = match options::parse(&launch_args()) {
        Ok(options) => options,
        Err(error) => {
            log::error!("paraphrase: {error}");
            return;
        }
    };
    let (w, h) = options.size;
    let bounds = Bounds::centered(None, size(px(w), px(h)), cx);
    let window_options = WindowOptions {
        window_bounds: Some(WindowBounds::Windowed(bounds)),
        dynamic_range: DynamicRange::High,
        titlebar: Some(TitlebarOptions {
            title: Some("Paraphrase".into()),
            ..Default::default()
        }),
        ..Default::default()
    };
    let opened = cx.open_window(window_options, move |window, cx| {
        let app = cx.new(|cx| Paraphrase::new(options.theme, behaviour, options.place, window, cx));
        if let Some(route) = options.route {
            let app = app.clone();
            window.defer(cx, move |window, cx| nav::push(&app, route, window, cx));
        }
        if let Some(open) = options.overlay {
            let app = app.clone();
            window.defer(cx, move |window, cx| open(&app, window, cx));
        }
        let painted = options
            .autoscroll
            .map(|_| Rc::new(Cell::new(Instant::now())));
        if let (Some(seconds), Some(painted)) = (options.autoscroll, painted.clone()) {
            let app = app.clone();
            // After the feed's first load and its first pictures.
            window
                .spawn(cx, async move |cx| {
                    cx.background_executor().timer(Duration::from_secs(3)).await;
                    log::info!("paraphrase: autoscroll: started");
                    cx.update(|window, cx| Autoscroll::new(seconds, painted, app).step(window, cx))
                        .ok();
                })
                .detach();
        }
        let frame = cx.new(|cx| {
            cx.observe(&app, |_, _, cx| cx.notify()).detach();
            cx.observe_window_bounds(window, |_, window, cx| {
                if let Err(error) = state::place_toasts(window, cx) {
                    log::error!("paraphrase: cannot place the toasts: {error}");
                }
            })
            .detach();
            Frame {
                app,
                title: SharedString::default(),
                painted,
            }
        });
        // Keys reach the frame's shortcuts before anything inside it has focus: the shell holds the app's focus.
        let focus = frame.read(cx).app.read(cx).focus.clone();
        window.focus(&focus, cx);
        cx.new(|cx| Root::new(frame, window, cx))
    });
    cx.spawn(async move |_| match opened.await {
        Ok(_) => log::info!("paraphrase: window open"),
        Err(error) => log::error!("paraphrase: cannot open the window: {error:#}"),
    })
    .detach();
    cx.activate(true);
}

/// `--autoscroll`'s pace in logical px per second: a brisk flick's, so a long feed pages in while it runs.
const AUTOSCROLL_SPEED: f32 = 2400.;

/// `--autoscroll <seconds>`: one synthetic wheel scroll per frame over the window's middle (the feed column at every
/// size), so the shown place scrolls down steadily, then a log line of the frames' intervals and, after the scroll
/// settles, of how many frames an idle window drew (0 is right). Run with `GPUI_MEASUREMENTS=1` for each frame's draw
/// time too (docs/examples-demo-frame-rate.md).
struct Autoscroll {
    until: Duration,
    started: Instant,
    last: Instant,
    /// Each frame's interval since the one before, in ms.
    intervals: Vec<f32>,
    /// When the frame's paint ended (`Frame::painted`).
    painted: Rc<Cell<Instant>>,
    /// Each frame's own work, from this step to its paint's end, in ms: what scrolling costs the app, without the
    /// renderer's present (the headless Weston's is a software one).
    work: Vec<f32>,
    /// Read for how far Home's feed went.
    app: Entity<Paraphrase>,
}

impl Autoscroll {
    fn new(seconds: f32, painted: Rc<Cell<Instant>>, app: Entity<Paraphrase>) -> Self {
        let now = Instant::now();
        Self {
            until: Duration::from_secs_f32(seconds),
            started: now,
            last: now,
            intervals: Vec::new(),
            painted,
            work: Vec::new(),
            app,
        }
    }

    /// One frame: scrolls by the time since the last, then asks for the next frame, until the time is up.
    fn step(mut self, window: &mut Window, cx: &mut App) {
        let now = Instant::now();
        let dt = now - self.last;
        if self.painted.get() > self.last {
            self.work
                .push((self.painted.get() - self.last).as_secs_f32() * 1000.);
        }
        self.last = now;
        let done = now - self.started >= self.until;
        if !self.intervals.is_empty() || dt > Duration::ZERO {
            self.intervals.push(dt.as_secs_f32() * 1000.);
        }
        let size = window.viewport_size();
        let event = ScrollEvent {
            position: point(size.width * 0.45, size.height * 0.6),
            // A long stall scrolls no further than a 20 frames/s step would, as a person's fling would not jump.
            delta: ScrollDelta::Pixels(point(
                px(0.),
                px(-AUTOSCROLL_SPEED * dt.as_secs_f32().min(0.05)),
            )),
            touch_phase: if done {
                TouchPhase::Ended
            } else {
                TouchPhase::Moved
            },
            ..Default::default()
        };
        window.dispatch_event(event.to_platform_input(), cx);
        if !done {
            window.on_next_frame(move |window, cx| self.step(window, cx));
            return;
        }
        // The first interval is the wait before the first step.
        let mut ms = self.intervals.split_off(1.min(self.intervals.len()));
        let seconds = (now - self.started).as_secs_f32();
        let frames = ms.len();
        let quantiles = |ms: &mut Vec<f32>| {
            ms.sort_by(f32::total_cmp);
            let at = |q: f32| {
                ms.get(((ms.len() as f32 - 1.) * q) as usize)
                    .copied()
                    .unwrap_or(0.)
            };
            format!(
                "p50 {:.1} ms, p95 {:.1} ms, p99 {:.1} ms, max {:.1} ms",
                at(0.5),
                at(0.95),
                at(0.99),
                at(1.)
            )
        };
        log::info!(
            "paraphrase: autoscroll: {frames} frames in {seconds:.1} s ({:.0} frames/s); interval {}; app work {}; \
             Home's feed {:.0} px down",
            frames as f32 / seconds,
            quantiles(&mut ms),
            quantiles(&mut self.work),
            -f32::from(self.app.read(cx).home_scroll.offset().y),
        );
        // Idle: the scrollbar fades for a moment, then nothing should draw.
        window
            .spawn(cx, async move |cx| {
                cx.background_executor().timer(Duration::from_secs(2)).await;
                log::info!("paraphrase: autoscroll: idle from here");
                cx.background_executor().timer(Duration::from_secs(5)).await;
                log::info!("paraphrase: autoscroll: idle 5 s done");
            })
            .detach();
    }
}

/// The launch options' arguments: the command line on desktop and iOS, the page's query on the web, the Activity's
/// extras on Android.
fn launch_args() -> Vec<String> {
    #[cfg(target_family = "wasm")]
    let args = web_sys::window()
        .and_then(|window| window.location().search().ok())
        .map(|query| options::query_args(&query))
        .unwrap_or_default();
    #[cfg(target_os = "android")]
    let args = parallax::android::launch_args().unwrap_or_else(|error| {
        log::error!("paraphrase: no launch extras: {error}");
        Vec::new()
    });
    #[cfg(not(any(target_os = "android", target_family = "wasm")))]
    let args = std::env::args().skip(1).collect();
    args
}

/// Desktop and iOS entry point (main.rs). `parallax::run` applies the platform behaviour table first.
#[cfg(not(any(target_os = "android", target_family = "wasm")))]
pub fn main() -> Result<(), parallax::platform::Error> {
    env_logger::Builder::from_env(
        env_logger::Env::default().default_filter_or("warn,paraphrase=info"),
    )
    .init();
    parallax::run(|cx| {
        launch(cx);
        open_window(cx);
    })
}

parallax::android_main!(launch, open_window);

/// Web entry point: wasm-bindgen runs it when the module loads.
#[cfg(target_family = "wasm")]
#[wasm_bindgen::prelude::wasm_bindgen(start)]
pub fn start() {
    parallax::platform::web_init();
    if let Err(error) = parallax::run(|cx| {
        launch(cx);
        open_window(cx);
    }) {
        log::error!("paraphrase: no web platform: {error}");
    }
}
