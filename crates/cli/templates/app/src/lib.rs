//! {{class}} as a library: what Android and the web load. The app is in app.rs; desktop and iOS start it from main.rs.

pub mod app;

parallax::android_main!(app::launch, app::open_window);

#[cfg(target_family = "wasm")]
#[wasm_bindgen::prelude::wasm_bindgen(start)]
pub fn start() {
    parallax::platform::web_init(); // panic hook and console logger
    let started = parallax::run(|cx| {
        // A browser gives an app no fonts. Yours: `cx.text_system().add_fonts` before this line, which then adds none.
        parallax::load_web_fallback_font(cx);
        app::launch(cx);
        app::open_window(cx);
    });
    if let Err(error) = started { log::error!("no web platform: {error}"); }
}
