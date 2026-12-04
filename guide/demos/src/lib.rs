//! The guide's live demos (docs/docs-site.md). The browser runs one GPUI window for the whole page; the page's
//! loader (site/docs-gen/assets/docs.js) calls [`mount`] with a demo id and its `<parallax-demo>` element as that
//! element scrolls into view, which moves GPUI's canvas into the element and shows that demo. Demos keep their state
//! while hidden.

pub mod demos;

use parallax::gpui::AnyView;
use parallax::prelude::*;
use parallax::gpui::WindowHandle;

/// A demo: builds its view once, the first time the page shows it.
pub type Demo = fn(&mut Window, &mut App) -> AnyView;

/// Demo id (the guide's ```rust demo=<id>``` and `<parallax-demo id>`) → its fn in demos.rs. Add a row per demo.
pub const DEMOS: &[(&str, Demo)] = &[
    ("counter", demos::counter),
    ("buttons", demos::buttons),
    ("switch", demos::switch),
];

/// The brand's black ground behind every demo (site/src/tokens.rs `BLACK`).
const GROUND: u32 = 0x000000;

/// The window's one view: the demo the page shows now, and every demo built so far.
pub struct DemoHost {
    built: Vec<(&'static str, AnyView)>,
    shown: Option<&'static str>,
}

impl DemoHost {
    pub fn new() -> Self {
        Self {
            built: Vec::new(),
            shown: None,
        }
    }

    /// Shows demo `id`, building it on its first showing. False for an id not in [`DEMOS`].
    pub fn show(&mut self, id: &str, window: &mut Window, cx: &mut Context<Self>) -> bool {
        let Some(&(id, demo)) = DEMOS.iter().find(|(known, _)| *known == id) else {
            return false;
        };
        if !self.built.iter().any(|(built, _)| *built == id) {
            let view = demo(window, cx);
            self.built.push((id, view));
        }
        self.shown = Some(id);
        cx.notify();
        true
    }
}

impl Default for DemoHost {
    fn default() -> Self {
        Self::new()
    }
}

impl Render for DemoHost {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let shown = self
            .built
            .iter()
            .find(|(id, _)| Some(*id) == self.shown)
            .map(|(_, view)| view.clone());
        div()
            .size_full()
            .p(px(24.))
            .flex()
            .items_center()
            .justify_center()
            .bg(rgb(GROUND))
            .text_color(cx.theme().colors.foreground)
            .children(shown)
    }
}

/// Geist (OFL, site/fonts): a browser gives GPUI no fonts, and the docs pages set their text in it.
const FONTS: [&[u8]; 2] = [
    include_bytes!("../../../site/fonts/Geist-Regular.ttf"),
    include_bytes!("../../../site/fonts/Geist-Medium.ttf"),
];

/// Widgets, Geist and the neutral dark theme on the brand's black: what every demo runs under.
pub fn launch(cx: &mut App) {
    if let Err(error) = cx
        .text_system()
        .add_fonts(FONTS.iter().map(|font| (*font).into()).collect())
    {
        log::error!("guide demos: cannot load Geist: {error:#}");
    }
    parallax::widgets::init(cx);
    match parallax::platform::behaviour::current_behaviour() {
        Ok(behaviour) => {
            let mut theme = Theme::neutral(Appearance::Dark, &behaviour);
            theme.colors.background = rgb(GROUND).into();
            theme.text.font_family = Some("Geist".into());
            theme.set(cx);
        }
        Err(error) => log::error!("guide demos: no behaviour row, no theme: {error}"),
    }
}

/// Opens the page's window around a [`DemoHost`], returned so [`mount`] can switch demos.
pub fn open_window(cx: &mut App) -> Option<(WindowHandle<Root>, Entity<DemoHost>)> {
    let host = cx.new(|_| DemoHost::new());
    let root_host = host.clone();
    match cx.open_window(WindowOptions::default(), |window, cx| {
        cx.new(|cx| Root::new(root_host, window, cx))
    }) {
        Ok(window) => Some((window, host)),
        Err(error) => {
            log::error!("guide demos: cannot open the window: {error:#}");
            None
        }
    }
}

#[cfg(target_family = "wasm")]
mod web {
    use std::cell::RefCell;

    use parallax::gpui::{App, AsyncApp, Entity, WindowHandle};
    use parallax::widgets::Root;
    use wasm_bindgen::prelude::*;

    use super::DemoHost;

    /// A `mount` that came before the window opened: the latest one wins.
    struct Mount {
        id: String,
        element: web_sys::Element,
    }

    /// The page's GPUI app as `mount` sees it.
    enum Host {
        /// GPUI is still starting (graphics, fonts): `mount` waits here.
        Starting { pending: Option<Mount> },
        /// The window is open and its canvas found.
        Ready {
            app: AsyncApp,
            window: WindowHandle<Root>,
            host: Entity<DemoHost>,
            canvas: web_sys::HtmlCanvasElement,
        },
        /// No window (no graphics): every `mount` fails.
        Failed,
    }

    thread_local! {
        /// Forced by the JS boundary: `mount` is a wasm export the page calls with no GPUI context, so it finds the
        /// app here. Written by `start` once the window opens, read by each `mount`.
        static HOST: RefCell<Host> = const { RefCell::new(Host::Starting { pending: None }) };
    }

    /// Moves the canvas into the mount's element and shows its demo, with the app at hand (`cx`): `mount` borrows it
    /// through the AsyncApp, `start` already holds it.
    fn show(cx: &mut App, host: &Host, mount: Mount) -> Result<(), JsValue> {
        let Host::Ready { window, host, canvas, .. } = host else {
            return Err("guide demos: the window is not open".into());
        };
        mount.element.append_child(canvas)?;
        let shown = window.update(cx, |_, window, cx| {
            host.update(cx, |host, cx| host.show(&mount.id, window, cx))
        });
        match shown {
            Ok(true) => Ok(()),
            Ok(false) => Err(format!("guide demos: no demo {:?}", mount.id).into()),
            Err(error) => Err(format!("guide demos: {error:#}").into()),
        }
    }

    /// Moves GPUI's canvas into `element` (it fills it) and shows demo `id` there.
    #[wasm_bindgen]
    pub fn mount(id: String, element: web_sys::Element) -> Result<(), JsValue> {
        let mount = Mount { id, element };
        HOST.with_borrow_mut(|host| match host {
            Host::Starting { pending } => {
                *pending = Some(mount);
                Ok(())
            }
            Host::Ready { app, .. } => app.clone().update(|cx| show(cx, host, mount)),
            Host::Failed => Err("guide demos: no graphics".into()),
        })
    }

    /// The canvas gpui_web appended to `<body>` for the window.
    fn window_canvas() -> Option<web_sys::HtmlCanvasElement> {
        let document = web_sys::window()?.document()?;
        document.query_selector("body > canvas").ok()??.dyn_into().ok()
    }

    /// wasm-bindgen runs it when the page's loader first imports the bundle.
    #[wasm_bindgen(start)]
    pub fn start() {
        parallax::platform::web_init();
        let started = parallax::run(|cx| {
            parallax::web::set_semantics_mode(cx, parallax::web::SemanticsMode::On);
            super::launch(cx);
            let opened = super::open_window(cx).zip(window_canvas());
            let app = cx.to_async();
            HOST.with_borrow_mut(|host| {
                let pending = match std::mem::replace(host, Host::Failed) {
                    Host::Starting { pending } => pending,
                    Host::Ready { .. } | Host::Failed => None,
                };
                if let Some(((window, demo_host), canvas)) = opened {
                    *host = Host::Ready { app, window, host: demo_host, canvas };
                }
                if let Some(mount) = pending
                    && let Err(error) = show(cx, host, mount)
                {
                    log::error!("{error:?}");
                }
            });
        });
        if let Err(error) = started {
            log::error!("guide demos: no web platform: {error}");
        }
    }
}

#[cfg(target_family = "wasm")]
pub use web::mount;

#[cfg(test)]
mod tests {
    use parallax::gpui::TestAppContext;

    use super::*;

    /// Every row of DEMOS builds and draws under the guide's theme.
    #[parallax::gpui::test]
    fn every_demo_draws(cx: &mut TestAppContext) {
        cx.update(launch);
        let (host, cx) = cx.add_window_view(|_, _| DemoHost::new());
        for (id, _) in DEMOS {
            let shown = cx.update(|window, cx| {
                host.update(cx, |host, cx| host.show(id, window, cx))
            });
            assert!(shown, "demo {id}");
            cx.run_until_parked();
        }
        let unknown = cx.update(|window, cx| host.update(cx, |host, cx| host.show("nope", window, cx)));
        assert!(!unknown);
    }
}
