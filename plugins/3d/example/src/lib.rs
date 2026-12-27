//! parallax-3d's example (docs/plugin-3d.md): with `--model` a glTF file's still life under a sky, with an orbit camera,
//! that names what is clicked; without, what the checks look at: the built-in [`LitCube`] in a 640×400 [`Viewport3d`] (the window's width
//! less 32 on a phone), with an opaque
//! GPUI div over its top-left corner. Once a second it logs
//! `3d: gpui frames/s N, 3d frames/s M, presented T` (the checks read it); the viewport logs each surface size.
//!
//! Options (desktop and iOS arguments; the web's page query, `?animate&seconds=5`; Android's intent extras,
//! `--ez animate true --es seconds 9`): `--animate` swings the viewport's
//! width between 0.625 and 1 of its own (400 to 640 on a desktop; the resize check), `--seconds N` quits after N seconds.

use std::{cell::Cell, rc::Rc, time::Duration};

use parallax::gpui::{
    App, Bounds, ClickEvent, Context, Entity, IntoElement, ParentElement, Pixels, Point, Render,
    SharedString, Styled, Window, WindowBounds, WindowOptions, canvas, div, prelude::*, px, rgb,
    size,
};
use parallax_3d::{
    LitCube, Model, ModelError, OrbitCamera, Scene, Sky, SkyCube, Status, Viewport3d,
};
use web_time::Instant;

/// The window, the viewport and the div over it, in logical pixels (the checks look for these).
const WINDOW: [f32; 2] = [900., 600.];
const VIEWPORT: [f32; 4] = [110., 80., 640., 400.];
/// `--animate`'s width, as a fraction of the viewport's: middle + swing × sin(t), so 0.625 to 1.
const SWING: [f32; 2] = [0.8125, 0.1875];
const COVER: [f32; 4] = [24., 24., 200., 90.];
const BACKGROUND: u32 = 0x202020;
const COVER_COLOUR: u32 = 0x2050d0;
/// Shown where the 3D has not drawn yet: nothing else on screen is this colour.
const GAP: u32 = 0xc000c0;

#[derive(Copy, Clone, Default)]
struct Options {
    animate: bool,
    model: bool,
    seconds: Option<u64>,
}

impl Options {
    fn parse(argument: impl Fn(&str) -> Option<String>) -> Self {
        Self {
            animate: argument("animate").is_some(),
            model: argument("model").is_some(),
            seconds: argument("seconds").and_then(|value| value.parse().ok()),
        }
    }
}

/// The still life (assets/make-still-life.py makes it) and its viewport.
fn still_life(
    window: &mut Window,
    cx: &mut App,
) -> Result<(Model, Entity<Viewport3d>), ModelError> {
    let model = Model::from_bytes(include_bytes!("../assets/still-life.glb"))?;
    log::info!("3d: {model:?}");
    let sky = SkyCube::gradient(rgb(0x3f6fb5), rgb(0xdfe7ee), rgb(0x59534c));
    let scene = Scene::new(model.clone()).sky(Sky::Cube(sky));
    let viewport = Viewport3d::new(scene, window, cx);
    let camera = OrbitCamera::framing(&model);
    viewport.update(cx, |viewport, cx| {
        viewport.set_background(rgb(0x9fb4cc), cx);
        viewport.set_accessibility_label("A still life");
        viewport.set_orbit_camera(camera, cx);
    });
    Ok((model, viewport))
}

struct Demo {
    viewport: Entity<Viewport3d>,
    /// With `--model`, and the name of what was clicked.
    model: Option<Model>,
    picked: Option<SharedString>,
    animate: bool,
    start: Instant,
    /// GPUI frames painted, counted by a canvas.
    gpui_frames: Rc<Cell<u64>>,
}

impl Demo {
    fn new(options: Options, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let [_, _, width, height] = VIEWPORT;
        let [middle, swing] = SWING;
        // What the checks look for (scripts/3d-checks.sh, 3d-web-check.mjs), in a window wide enough for the viewport.
        log::info!(
            "3d: geometry viewport {width}x{height} narrowest {} cover {COVER_COLOUR:06x} gap {GAP:06x}",
            width * (middle - swing)
        );
        let still_life = options.model.then(|| still_life(window, cx)).transpose();
        let still_life = still_life.unwrap_or_else(|error| {
            log::error!("3d: {error}");
            None
        });
        let (model, viewport) = match still_life {
            Some((model, viewport)) => (Some(model), viewport),
            None => (None, Viewport3d::new(LitCube::default(), window, cx)),
        };
        if model.is_none() {
            viewport.update(cx, |viewport, cx| {
                viewport.set_background(rgb(GAP), cx);
                viewport.set_accessibility_label("A lit cube turning");
            });
        }
        let gpui_frames = Rc::new(Cell::new(0));
        let counted = gpui_frames.clone();
        cx.spawn(async move |this, cx| {
            let mut seconds = 0;
            let mut last = (0, 0);
            loop {
                cx.background_executor().timer(Duration::from_secs(1)).await;
                seconds += 1;
                let Ok(frames) = this.update(cx, |this, cx| this.viewport.read(cx).frames()) else {
                    return;
                };
                let gpui = counted.get();
                log::info!(
                    "3d: gpui frames/s {}, 3d frames/s {}, presented {frames}",
                    gpui - last.0,
                    frames - last.1
                );
                last = (gpui, frames);
                if options.seconds == Some(seconds) {
                    cx.update(|cx| cx.quit());
                    return;
                }
            }
        })
        .detach();
        Self {
            viewport,
            model,
            picked: None,
            animate: options.animate,
            start: Instant::now(),
            gpui_frames,
        }
    }
}

impl Demo {
    /// Names the node under `at`.
    fn pick(&mut self, at: Point<Pixels>, cx: &mut Context<Self>) {
        let Some(model) = &self.model else { return };
        let hit = self.viewport.read(cx).pick(at);
        log::info!("3d: picked {hit:?}");
        self.picked = hit.map(|hit| match model.node_name(hit.node) {
            Some(name) => name.to_string().into(),
            None => format!("node {}", hit.node).into(),
        });
        cx.notify();
    }
}

impl Render for Demo {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let [left, top, width, height] = VIEWPORT;
        // A phone is narrower than the viewport: it fits the window's width there, 16 px from each side.
        let room = f32::from(window.viewport_size().width);
        let (left, width) = if room >= 2. * left + width {
            (left, width)
        } else {
            (16., room - 32.)
        };
        let width = if self.animate {
            window.request_animation_frame();
            // 400..640 on a desktop: the surface is resized every frame.
            let [middle, swing] = SWING;
            width * (middle + swing * (self.start.elapsed().as_secs_f32() * 0.9).sin())
        } else {
            width
        };
        let status = match self.viewport.read(cx).status() {
            Status::Starting => "starting".to_string(),
            Status::Running(adapter) => format!("{} ({:?})", adapter.name, adapter.backend),
            Status::Failed(error) => error.to_string(),
        };
        let counted = self.gpui_frames.clone();
        let [cover_left, cover_top, cover_width, cover_height] = COVER;
        div()
            .size_full()
            .bg(rgb(BACKGROUND))
            .text_color(rgb(0xffffff))
            .child(div().p_4().child(format!("parallax-3d: {status}")))
            .child(
                div()
                    .absolute()
                    .left(px(left))
                    .top(px(top))
                    .w(px(width))
                    .h(px(height))
                    .id("viewport")
                    .on_click(cx.listener(|this, event: &ClickEvent, _, cx| {
                        this.pick(event.position(), cx);
                    }))
                    .child(self.viewport.clone())
                    .children(self.model.is_none().then(|| {
                        div()
                            .absolute()
                            .left(px(cover_left))
                            .top(px(cover_top))
                            .w(px(cover_width))
                            .h(px(cover_height))
                            .bg(rgb(COVER_COLOUR))
                            .p_2()
                            .child("GPUI over 3D")
                    })),
            )
            .children(self.model.is_some().then(|| {
                let picked = self.picked.clone().unwrap_or("Click something".into());
                div()
                    .absolute()
                    .left(px(left))
                    .top(px(top + height + 12.))
                    .child(picked)
            }))
            .child(
                canvas(
                    |_, _, _| {},
                    move |_, (), _, _| counted.set(counted.get() + 1),
                )
                .absolute()
                .size_0(),
            )
    }
}

fn open_window(options: Options, cx: &mut App) {
    let [width, height] = WINDOW;
    let window_options = WindowOptions {
        window_bounds: Some(WindowBounds::Windowed(Bounds::centered(
            None,
            size(px(width), px(height)),
            cx,
        ))),
        ..Default::default()
    };
    let opened = cx.open_window(window_options, move |window, cx| {
        #[cfg(target_os = "android")]
        let options = intent_options(window).unwrap_or(options);
        cx.new(|cx| Demo::new(options, window, cx))
    });
    // The window opens asynchronously; the detached task keeps the request alive.
    cx.spawn(async move |cx| match opened.await {
        Ok(_) => log::info!("3d: window open"),
        Err(error) => {
            log::error!("3d: cannot open the window: {error:#}");
            cx.update(|cx| cx.quit());
        }
    })
    .detach();
    cx.activate(true);
}

/// Desktop and iOS options: `--name [value]` arguments.
#[cfg(not(any(target_os = "android", target_family = "wasm")))]
fn argument(name: &str) -> Option<String> {
    let args: Vec<String> = std::env::args().collect();
    let at = args.iter().position(|arg| *arg == format!("--{name}"))?;
    let value = args.get(at + 1).filter(|value| !value.starts_with("--"));
    Some(value.cloned().unwrap_or_default())
}

/// Desktop and iOS entry point (main.rs).
#[cfg(not(any(target_os = "android", target_family = "wasm")))]
pub fn main() -> Result<(), parallax::platform::Error> {
    env_logger::Builder::from_env(env_logger::Env::default().default_filter_or(
        "warn,parallax_3d_example=info,parallax_3d=debug,gpui_renderer_wgpu::wgpu_renderer=info",
    ))
    .init();
    let options = Options::parse(argument);
    parallax::run(move |cx| open_window(options, cx))
}

/// Android options: the launching intent's extras, each as `String.valueOf` of its value; `None` without an
/// Activity.
#[cfg(target_os = "android")]
fn intent_options(window: &mut Window) -> Option<Options> {
    use parallax::android::jni::{JNIEnv, errors::Result, objects::JObject};
    fn extra(env: &mut JNIEnv, activity: &JObject, name: &str) -> Result<Option<String>> {
        let intent = env
            .call_method(activity, "getIntent", "()Landroid/content/Intent;", &[])?
            .l()?;
        let extras = env
            .call_method(&intent, "getExtras", "()Landroid/os/Bundle;", &[])?
            .l()?;
        if extras.is_null() {
            return Ok(None);
        }
        let key = env.new_string(name)?;
        let value = env
            .call_method(
                &extras,
                "get",
                "(Ljava/lang/String;)Ljava/lang/Object;",
                &[(&key).into()],
            )?
            .l()?;
        if value.is_null() {
            return Ok(None);
        }
        let text = env
            .call_static_method(
                "java/lang/String",
                "valueOf",
                "(Ljava/lang/Object;)Ljava/lang/String;",
                &[(&value).into()],
            )?
            .l()?;
        Ok(Some(env.get_string(&text.into())?.into()))
    }
    let read = parallax::android::with_activity(window, |env, activity| {
        ["animate", "model", "seconds"]
            .map(|name| (name, extra(env, activity, name).ok().flatten()))
    });
    let extras = read
        .inspect_err(|error| log::error!("3d: cannot read the intent: {error}"))
        .ok()?;
    Some(Options::parse(|name| {
        extras
            .iter()
            .find(|(key, _)| *key == name)
            .and_then(|(_, value)| value.clone())
            .filter(|value| value != "false")
    }))
}

#[cfg(target_os = "android")]
fn launch(_: &mut App) {}

/// Android reads its options once the window (and so the Activity) exists (`intent_options`).
#[cfg(target_os = "android")]
fn open_android_window(cx: &mut App) {
    open_window(Options::default(), cx);
}

#[cfg(target_os = "android")]
parallax::android_main!(launch, open_android_window);

/// Web entry point. A browser gives GPUI no fonts: hello's Noto Sans (OFL). Options from the page's query.
#[cfg(target_family = "wasm")]
#[wasm_bindgen::prelude::wasm_bindgen(start)]
pub fn start() {
    parallax::platform::web_init();
    let query = web_sys::window()
        .and_then(|window| window.location().search().ok())
        .unwrap_or_default();
    let options = Options::parse(|name| {
        query.trim_start_matches('?').split('&').find_map(|pair| {
            let (key, value) = pair.split_once('=').unwrap_or((pair, ""));
            (key == name).then(|| value.to_string())
        })
    });
    let started = parallax::run(move |cx| {
        let font = include_bytes!("../../../../examples/hello/fonts/NotoSans-Regular.ttf");
        match cx.text_system().add_fonts(vec![font.as_slice().into()]) {
            Ok(()) => open_window(options, cx),
            Err(error) => log::error!("3d: cannot load the embedded font: {error:#}"),
        }
    });
    if let Err(error) = started {
        log::error!("3d: no web platform: {error}");
    }
}
