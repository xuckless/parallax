//! "Meet the presets" (docs/site.md), built with Parallax itself. The homepage is static HTML and CSS in site/web
//! with no wasm; this crate is the presets page only.

mod brand;
mod flicker;
mod fx;
mod presets;
mod scroll;
mod tokens;
mod ui;

use parallax::gpui::{App, Bounds, WindowBounds, WindowOptions, prelude::*, px, size};

/// Embedded Geist and Geist Mono fonts (OFL-1.1, see `fonts/OFL.txt`).
const EMBEDDED_FONTS: [&[u8]; 5] = [
    include_bytes!("../fonts/Geist-Regular.ttf"),
    include_bytes!("../fonts/Geist-Medium.ttf"),
    include_bytes!("../fonts/Geist-SemiBold.ttf"),
    include_bytes!("../fonts/Geist-ExtraBold.ttf"),
    include_bytes!("../fonts/GeistMono-Regular.ttf"),
];

/// The accent this run shows: `?tube=` on the web, the brand's elsewhere.
fn tube() -> u32 {
    #[cfg(target_family = "wasm")]
    let query = web_sys::window()
        .and_then(|win| win.location().search().ok())
        .unwrap_or_default();
    #[cfg(not(target_family = "wasm"))]
    let query = String::new();
    tokens::parse_tube_query(&query)
}

/// Process-wide setup: the embedded Geist fonts, parallax-widgets and the web's semantics DOM.
pub fn launch(cx: &mut App) {
    let fonts = EMBEDDED_FONTS.iter().map(|f| (*f).into()).collect();
    if let Err(err) = cx.text_system().add_fonts(fonts) {
        log::error!("cannot load embedded Geist fonts: {err:#}");
    }
    parallax::widgets::init(cx);
    #[cfg(target_family = "wasm")]
    parallax::web::set_semantics_mode(cx, parallax::web::SemanticsMode::On);
    cx.activate(true);
}

/// Open the presets page's window.
pub fn open_window(cx: &mut App) {
    let behaviour = match parallax::platform::behaviour::current_behaviour() {
        Ok(behaviour) => behaviour,
        Err(err) => {
            log::error!("no behaviour row for this target: {err}");
            return;
        }
    };
    let tube = tube();
    let bounds = Bounds::centered(None, size(px(1280.0), px(820.0)), cx);
    let options = WindowOptions {
        window_bounds: Some(WindowBounds::Windowed(bounds)),
        ..Default::default()
    };
    presets::PresetsView::initial_theme(&behaviour).set(cx);
    let opened = cx.open_window(options, |window, cx| {
        let view = cx.new(|cx| presets::PresetsView::new(behaviour, tube, window, cx));
        cx.new(|cx| parallax::widgets::Root::new(view, window, cx))
    });
    if let Err(err) = opened {
        log::error!("cannot open the presets window: {err:#}");
    }
}

parallax::android_main!(launch, open_window);

/// Web entry point: wasm-bindgen invokes this on module load.
#[cfg(target_family = "wasm")]
#[wasm_bindgen::prelude::wasm_bindgen(start)]
pub fn start() {
    parallax::platform::web_init();
    if let Err(err) = parallax::run(|cx| {
        launch(cx);
        open_window(cx);
    }) {
        log::error!("no web platform: {err}");
    }
}
