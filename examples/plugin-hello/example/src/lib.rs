//! plugin-hello's example: one window showing the plugin's greeting, also logged as `plugin-hello: <greeting>`.
//! `launch` and `open_window` run on every target: main.rs on desktop and iOS, `android_main!` on Android, `start` on
//! the web.

use parallax::gpui::{App, Context, Window, WindowOptions, div, prelude::*, px, rgb};

/// The greeting, asked for at the first frame: by then Android's Activity shows the window.
struct Example {
    greeting: Option<String>,
}

impl Render for Example {
    fn render(&mut self, window: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let greeting = self.greeting.get_or_insert_with(|| {
            let greeting = plugin_hello::greeting(window).unwrap_or_else(|error| error.to_string());
            log::info!("plugin-hello: {greeting}");
            greeting
        });
        // A column, not a centred row: the text gets the window's width and wraps.
        div()
            .size_full()
            .flex()
            .flex_col()
            .justify_center()
            .p(px(24.))
            .text_center()
            .bg(rgb(0xffffff))
            .text_color(rgb(0x1e1e2e))
            .text_size(px(20.))
            .child(greeting.clone())
    }
}

/// Sets the app up once per process.
pub fn launch(cx: &mut App) {
    cx.activate(true);
}

/// Opens one window. Android and the web size it themselves.
pub fn open_window(cx: &mut App) {
    // The window opens asynchronously; detaching keeps the request alive and logs a failure.
    cx.open_window(WindowOptions::default(), |_, cx| {
        cx.new(|_| Example { greeting: None })
    })
    .detach_and_log_err(cx);
}

parallax::android_main!(launch, open_window);

/// The web's entry point. A browser gives GPUI no system fonts, so Parallax's own is loaded; embed yours with
/// `cx.text_system().add_fonts` before that line.
#[cfg(target_family = "wasm")]
#[wasm_bindgen::prelude::wasm_bindgen(start)]
pub fn start() {
    parallax::platform::web_init();
    if let Err(error) = parallax::run(|cx| {
        parallax::load_web_fallback_font(cx);
        launch(cx);
        open_window(cx);
    }) {
        log::error!("no web platform: {error}");
    }
}
