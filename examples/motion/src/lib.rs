//! The motion demo (docs/examples-motion.md): one window, a tab per screen (screens.rs), GPUI's frame counter and the
//! idle meter that proves Gate 7's "no frames while idle" (docs/motion-idle-check.md).
//!
//! The meter: every pointer press or release (and the window opening, which plays the curves) restarts it. It waits
//! `SETTLE`, longer than any animation here runs, then counts the frames GPUI paints over `IDLE` and logs
//! `motion: idle frames N over M ms`. N must be 0: nothing moves, so nothing may be drawn. The line before it,
//! `motion: idle window starts, F frames so far`, shows the animation itself was drawn (F well above 1).

mod glass;
mod screens;

use std::{cell::Cell, rc::Rc, time::Duration};

use parallax::gpui::{
    App, Bounds, Context, KeyBinding, Role, Task, Window, WindowBounds, WindowOptions, canvas, div,
    prelude::*, px, rgb, size,
};
use screens::{SCREENS, Screens};

/// How long the meter waits after the last press or release: longer than any animation in screens.rs runs.
const SETTLE: Duration = Duration::from_secs(6);
/// How long it counts frames once everything has settled.
const IDLE: Duration = Duration::from_secs(2);

/// The window's root: the tabs, the shown screen, the frame counter and the meter.
struct Demo {
    shown: usize,
    screens: Screens,
    /// Frames GPUI painted, counted by a canvas in the root (it paints whenever the window draws).
    frames: Rc<Cell<u64>>,
    /// The running measurement; replacing it drops (cancels) the one before.
    meter: Task<()>,
}

impl Demo {
    fn new(cx: &mut Context<Self>) -> Self {
        let mut demo = Self {
            shown: 0,
            screens: Screens::new(cx),
            frames: Rc::default(),
            meter: Task::ready(()),
        };
        demo.restart_meter(cx);
        demo
    }

    /// Settle, then count the frames painted over `IDLE`. Reads the counter without notifying, so the meter itself
    /// draws nothing.
    fn restart_meter(&mut self, cx: &mut Context<Self>) {
        let frames = self.frames.clone();
        self.meter = cx.spawn(async move |_, cx| {
            cx.background_executor().timer(SETTLE).await;
            let from = frames.get();
            // Brackets the window for checks that count frames outside the app (Wayland commits, the browser's rAF).
            log::info!("motion: idle window starts, {from} frames so far");
            cx.background_executor().timer(IDLE).await;
            log::info!(
                "motion: idle frames {} over {} ms",
                frames.get() - from,
                IDLE.as_millis()
            );
        });
    }
}

impl Render for Demo {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let frames = self.frames.clone();
        let counter = canvas(|_, _, _| {}, move |_, _, _, _| frames.set(frames.get() + 1))
            .absolute()
            .size_0();
        let screen = (SCREENS[self.shown].1)(self, window, cx);
        let tabs = SCREENS.iter().enumerate().map(|(index, (name, _))| {
            div()
                .id(*name)
                .role(Role::Tab)
                .aria_label(*name)
                .px_2()
                .py_1()
                .rounded_md()
                .bg(rgb(if index == self.shown {
                    0x3a5bd0
                } else {
                    0x2a2a2a
                }))
                .child(*name)
                .on_click(cx.listener(move |demo, _, _, cx| {
                    demo.shown = index;
                    cx.notify();
                }))
        });
        div()
            .id("motion")
            .size_full()
            .flex()
            .flex_col()
            .gap_3()
            .p_3()
            .bg(rgb(0x181818))
            .text_color(rgb(0xf0f0f0))
            .capture_any_mouse_down(cx.listener(|demo, _, _, cx| demo.restart_meter(cx)))
            .capture_any_mouse_up(cx.listener(|demo, _, _, cx| demo.restart_meter(cx)))
            .child(counter)
            .child(div().flex().flex_wrap().gap_2().children(tabs))
            .child(screen)
    }
}

/// Setup once per process, after the facade's (the behaviour row's gesture tuning and page transitions, the
/// platform's back keys): Escape goes back in the demo's page stacks too. Not a default (Flutter binds Escape to
/// dismissing, not to popping): an app opts in like this.
pub fn launch(cx: &mut App) {
    cx.bind_keys([KeyBinding::new(
        "escape",
        parallax::motion::navigator::Back,
        Some("Navigator"),
    )]);
}

/// Opens one window. Android and the web size it themselves and ignore the bounds.
pub fn open_window(cx: &mut App) {
    let bounds = Bounds::centered(None, size(px(420.), px(720.)), cx);
    let options = WindowOptions {
        window_bounds: Some(WindowBounds::Windowed(bounds)),
        ..Default::default()
    };
    let opened = cx.open_window(options, |_, cx| cx.new(Demo::new));
    // The window opens asynchronously; the detached task keeps the request alive.
    cx.spawn(async move |_| match opened.await {
        Ok(_) => log::info!("motion: window open"),
        Err(error) => log::error!("motion: cannot open the window: {error:#}"),
    })
    .detach();
    cx.activate(true);
}

/// Desktop and iOS entry point (main.rs). `parallax::run` applies the platform behaviour table first.
#[cfg(not(any(target_os = "android", target_family = "wasm")))]
pub fn main() -> Result<(), parallax::platform::Error> {
    // stderr logger: warnings from every crate, `info` from motion, unless RUST_LOG says otherwise.
    env_logger::Builder::from_env(env_logger::Env::default().default_filter_or("warn,motion=info"))
        .init();
    parallax::run(|cx| {
        launch(cx);
        open_window(cx);
    })
}

parallax::android_main!(launch, open_window);

/// Web entry point: wasm-bindgen runs it when the module loads. A browser gives GPUI no fonts: hello's Noto Sans
/// (OFL).
#[cfg(target_family = "wasm")]
#[wasm_bindgen::prelude::wasm_bindgen(start)]
pub fn start() {
    parallax::platform::web_init();
    let started = parallax::run(|cx| {
        let font = include_bytes!("../../hello/fonts/NotoSans-Regular.ttf");
        match cx.text_system().add_fonts(vec![font.as_slice().into()]) {
            Ok(()) => {
                launch(cx);
                open_window(cx);
            }
            Err(error) => log::error!("motion: cannot load the embedded font: {error:#}"),
        }
    });
    if let Err(error) = started {
        log::error!("motion: no web platform: {error}");
    }
}
