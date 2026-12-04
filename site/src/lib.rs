//! Parallax GitHub Pages site, built with Parallax itself.

pub mod brand;
pub mod flicker;
pub mod hero;
pub mod logos;
pub mod scroll;
pub mod site;
pub mod tokens;
pub mod ui;

use parallax::gpui::{App, Bounds, WindowBounds, WindowOptions, prelude::*, px, size};

use site::SiteView;
use tokens::DEFAULT_TUBE;

/// Embedded Geist and Geist Mono fonts (OFL-1.1, see `fonts/OFL.txt`).
const EMBEDDED_FONTS: [&[u8]; 5] = [
    include_bytes!("../fonts/Geist-Regular.ttf"),
    include_bytes!("../fonts/Geist-Medium.ttf"),
    include_bytes!("../fonts/Geist-SemiBold.ttf"),
    include_bytes!("../fonts/Geist-ExtraBold.ttf"),
    include_bytes!("../fonts/GeistMono-Regular.ttf"),
];

fn tube_from_url() -> u32 {
    #[cfg(target_family = "wasm")]
    {
        if let Some(win) = web_sys::window()
            && let Ok(search) = win.location().search()
        {
            return tokens::parse_tube_query(&search);
        }
    }
    DEFAULT_TUBE
}

/// Process-wide setup: load embedded Geist fonts and enable web semantics DOM for SEO & screen readers.
pub fn launch(cx: &mut App) {
    let fonts = EMBEDDED_FONTS.iter().map(|f| (*f).into()).collect();
    if let Err(err) = cx.text_system().add_fonts(fonts) {
        log::error!("cannot load embedded Geist fonts: {err:#}");
    }
    #[cfg(target_family = "wasm")]
    parallax::web::set_semantics_mode(cx, parallax::web::SemanticsMode::On);
    cx.activate(true);
}

/// Open the homepage window.
pub fn open_window(cx: &mut App) {
    let tube = tube_from_url();
    let reduced = cx.reduce_motion();
    let bounds = Bounds::centered(None, size(px(1280.0), px(820.0)), cx);
    let options = WindowOptions {
        window_bounds: Some(WindowBounds::Windowed(bounds)),
        ..Default::default()
    };
    if let Err(err) = cx.open_window(options, |_, cx| cx.new(|_| SiteView::new(tube, reduced))) {
        log::error!("cannot open site window: {err:#}");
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
