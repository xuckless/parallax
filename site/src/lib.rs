//! Parallax GitHub Pages site, built with Parallax itself.

pub mod brand;
pub mod flicker;
pub mod fx;
pub mod hero;
pub mod logos;
pub mod presets;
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

/// The site's pages: the homepage, and "Meet the presets" (site/web/presets.html).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Page {
    Home,
    Presets,
}

/// The page a URL path (web) or a launch argument (desktop) names: anything ending in `presets.html` or
/// `presets` is the presets page, the rest the homepage.
pub fn page_for(path: &str) -> Page {
    let path = path.trim_end_matches('/');
    match path.ends_with("presets.html") || path.ends_with("presets") {
        true => Page::Presets,
        false => Page::Home,
    }
}

/// The page and `?tube=` this run shows: the browser's location on the web, the arguments elsewhere.
fn page_and_tube() -> (Page, u32) {
    #[cfg(target_family = "wasm")]
    {
        if let Some(win) = web_sys::window() {
            let location = win.location();
            let page = location.pathname().map_or(Page::Home, |p| page_for(&p));
            let tube = location
                .search()
                .map_or(DEFAULT_TUBE, |q| tokens::parse_tube_query(&q));
            return (page, tube);
        }
    }
    let page = std::env::args()
        .skip(1)
        .map(|a| page_for(&a))
        .find(|p| *p == Page::Presets)
        .unwrap_or(Page::Home);
    (page, DEFAULT_TUBE)
}

/// Process-wide setup: the embedded Geist fonts, parallax-widgets (the presets page) and the web's semantics DOM.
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

/// Open the page's window.
pub fn open_window(cx: &mut App) {
    let (page, tube) = page_and_tube();
    let reduced = cx.reduce_motion();
    let bounds = Bounds::centered(None, size(px(1280.0), px(820.0)), cx);
    let options = WindowOptions {
        window_bounds: Some(WindowBounds::Windowed(bounds)),
        ..Default::default()
    };
    let opened = match page {
        Page::Home => cx
            .open_window(options, |_, cx| {
                cx.new(|cx| SiteView::new(tube, reduced, cx))
            })
            .map(|_| ()),
        Page::Presets => {
            let behaviour = match parallax::platform::behaviour::current_behaviour() {
                Ok(behaviour) => behaviour,
                Err(err) => {
                    log::error!("no behaviour row for this target: {err}");
                    return;
                }
            };
            presets::PresetsView::initial_theme(&behaviour, cx).set(cx);
            cx.open_window(options, |window, cx| {
                let view = cx.new(|cx| presets::PresetsView::new(behaviour, tube, window, cx));
                cx.new(|cx| parallax::widgets::Root::new(view, window, cx))
            })
            .map(|_| ())
        }
    };
    if let Err(err) = opened {
        log::error!("cannot open the site's window: {err:#}");
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn page_table() {
        let cases = [
            ("root", "/parallax/", Page::Home),
            ("index", "/parallax/index.html", Page::Home),
            ("presets page", "/parallax/presets.html", Page::Presets),
            ("desktop argument", "presets", Page::Presets),
            ("trailing slash", "/presets/", Page::Presets),
        ];
        for (name, path, want) in cases {
            assert_eq!(page_for(path), want, "{name}");
        }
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
