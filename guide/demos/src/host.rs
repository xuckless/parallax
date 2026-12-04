//! The docs site's demo host (docs/docs-site.md, docs/web-islands.md). One GPUI app for the page, one window per
//! island: the page's loader (site/islands/islands.js) calls [`mount`] with a demo id and its `<parallax-island>`
//! element as that element nears the viewport, which opens a window whose canvas fills the element. Islands out of
//! view sleep (gpui_web draws no frames for them) and keep their state.

use parallax::gpui::{AnyElement, WindowHandle};
use parallax::prelude::*;

/// A demo, type-erased: the crate's `demo_<id>` with its element made `AnyElement`.
pub type Demo = fn(&mut Window, &mut App) -> AnyElement;

/// Demo id (```rust demo=<id>``` in guide/*.md) → its `demo_<id>`. Add a row with each new demo;
/// `every_demo_has_a_row` fails until you do.
pub const DEMOS: &[(&str, Demo)] = &[
    ("button", |w, cx| {
        crate::demo_button(w, cx).into_any_element()
    }),
    ("button_variants", |w, cx| {
        crate::demo_button_variants(w, cx).into_any_element()
    }),
    ("switch", |w, cx| {
        crate::demo_switch(w, cx).into_any_element()
    }),
    ("checkbox", |w, cx| {
        crate::demo_checkbox(w, cx).into_any_element()
    }),
    ("radio", |w, cx| crate::demo_radio(w, cx).into_any_element()),
    ("slider", |w, cx| {
        crate::demo_slider(w, cx).into_any_element()
    }),
    ("progress", |w, cx| {
        crate::demo_progress(w, cx).into_any_element()
    }),
    ("spinner", |w, cx| {
        crate::demo_spinner(w, cx).into_any_element()
    }),
    ("text_field", |w, cx| {
        crate::demo_text_field(w, cx).into_any_element()
    }),
    ("select", |w, cx| {
        crate::demo_select(w, cx).into_any_element()
    }),
    ("combobox", |w, cx| {
        crate::demo_combobox(w, cx).into_any_element()
    }),
    ("menu", |w, cx| crate::demo_menu(w, cx).into_any_element()),
    ("popover", |w, cx| {
        crate::demo_popover(w, cx).into_any_element()
    }),
    ("tooltip", |w, cx| {
        crate::demo_tooltip(w, cx).into_any_element()
    }),
    ("dialog", |w, cx| {
        crate::demo_dialog(w, cx).into_any_element()
    }),
    ("sheet", |w, cx| crate::demo_sheet(w, cx).into_any_element()),
    ("toast", |w, cx| crate::demo_toast(w, cx).into_any_element()),
    ("list", |w, cx| crate::demo_list(w, cx).into_any_element()),
    ("virtual_list", |w, cx| {
        crate::demo_virtual_list(w, cx).into_any_element()
    }),
    ("card_avatar", |w, cx| {
        crate::demo_card_avatar(w, cx).into_any_element()
    }),
    ("tabs", |w, cx| crate::demo_tabs(w, cx).into_any_element()),
    ("segmented", |w, cx| {
        crate::demo_segmented(w, cx).into_any_element()
    }),
    ("tab_bar", |w, cx| {
        crate::demo_tab_bar(w, cx).into_any_element()
    }),
    ("app_bar", |w, cx| {
        crate::demo_app_bar(w, cx).into_any_element()
    }),
    ("calendar", |w, cx| {
        crate::demo_calendar(w, cx).into_any_element()
    }),
    ("date_picker", |w, cx| {
        crate::demo_date_picker(w, cx).into_any_element()
    }),
    ("time_field", |w, cx| {
        crate::demo_time_field(w, cx).into_any_element()
    }),
    ("color_picker", |w, cx| {
        crate::demo_color_picker(w, cx).into_any_element()
    }),
    ("animated", |w, cx| {
        crate::demo_animated(w, cx).into_any_element()
    }),
    ("chain", |w, cx| crate::demo_chain(w, cx).into_any_element()),
    ("glass", |w, cx| crate::demo_glass(w, cx).into_any_element()),
    ("hdr", |w, cx| crate::demo_hdr(w, cx).into_any_element()),
    ("looks", |w, cx| crate::demo_looks(w, cx).into_any_element()),
];

/// The brand's black ground behind every demo (site/src/tokens.rs `BLACK`).
const GROUND: u32 = 0x000000;

/// The window's one view: the demo the page shows now, rendered afresh each frame as the guide's signature expects.
#[derive(Default)]
pub struct DemoHost {
    shown: Option<Demo>,
}

impl DemoHost {
    /// Shows demo `id`. False for an id not in [`DEMOS`].
    pub fn show(&mut self, id: &str, cx: &mut Context<Self>) -> bool {
        let Some(&(_, demo)) = DEMOS.iter().find(|(known, _)| *known == id) else {
            return false;
        };
        self.shown = Some(demo);
        cx.notify();
        true
    }
}

impl Render for DemoHost {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let foreground = cx.theme().colors.foreground;
        let shown = self.shown.map(|demo| demo(window, cx));
        div()
            .size_full()
            .p(px(24.))
            .flex()
            .items_center()
            .justify_center()
            .bg(rgb(GROUND))
            .text_color(foreground)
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

/// Opens an island's window: a [`DemoHost`] in a `Root` (overlay demos need it), returned so [`mount`] can switch.
pub fn open_window(cx: &mut App) -> Option<(WindowHandle<Root>, Entity<DemoHost>)> {
    let host = cx.new(|_| DemoHost::default());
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

    /// A `mount` call: demo `id` in `element`, and its promise's two ends.
    struct Mount {
        id: String,
        element: web_sys::Element,
        resolve: js_sys::Function,
        reject: js_sys::Function,
    }

    /// One island: a GPUI window whose canvas fills a page element.
    struct Island {
        element: web_sys::Element,
        window: WindowHandle<Root>,
        host: Entity<DemoHost>,
    }

    /// The page's GPUI app as `mount` sees it.
    enum Host {
        /// GPUI is still starting (graphics, fonts): mounts wait here, in order.
        Starting { pending: Vec<Mount> },
        /// Running: one island per mounted element.
        Ready { app: AsyncApp, islands: Vec<Island> },
        /// No graphics: every mount fails.
        Failed,
    }

    thread_local! {
        /// Forced by the JS boundary: `mount` and `unmount` are wasm exports the page calls with no GPUI context,
        /// so they find the app here. Written by `start` once GPUI runs, read by each call.
        static HOST: RefCell<Host> = const { RefCell::new(Host::Starting { pending: Vec::new() }) };
    }

    /// Shows demo `id` in `element`'s island, opening the island (a window whose canvas moves into `element`) the
    /// first time.
    fn show(
        cx: &mut App,
        islands: &mut Vec<Island>,
        id: &str,
        element: &web_sys::Element,
    ) -> Result<(), JsValue> {
        let island = match islands.iter().position(|island| island.element == *element) {
            Some(index) => &islands[index],
            None => {
                let (window, host) = super::open_window(cx)
                    .ok_or_else(|| JsValue::from_str("guide demos: cannot open a window"))?;
                let canvas = parallax::web::window_canvas(window.into())
                    .ok_or_else(|| JsValue::from_str("guide demos: the window has no canvas"))?;
                element.append_child(&canvas)?;
                islands.push(Island {
                    element: element.clone(),
                    window,
                    host,
                });
                &islands[islands.len() - 1]
            }
        };
        let host = island.host.clone();
        match island
            .window
            .update(cx, |_, _, cx| host.update(cx, |host, cx| host.show(id, cx)))
        {
            Ok(true) => Ok(()),
            Ok(false) => Err(format!("guide demos: no demo {id:?}").into()),
            Err(error) => Err(format!("guide demos: {error:#}").into()),
        }
    }

    /// Settles a mount's promise with `shown`.
    fn settle(mount: &Mount, shown: Result<(), JsValue>) {
        let settled = match shown {
            Ok(()) => mount.resolve.call0(&JsValue::NULL),
            Err(error) => mount.reject.call1(&JsValue::NULL, &error),
        };
        if let Err(error) = settled {
            log::error!("guide demos: cannot settle a mount: {error:?}");
        }
    }

    /// Shows demo `id` in `element`: its own GPUI window, whose canvas fills the element (docs/web-islands.md).
    /// Mounting an element again switches its demo. Resolves once the demo shows; rejects without graphics or for
    /// an unknown id.
    #[wasm_bindgen]
    pub fn mount(id: String, element: web_sys::Element) -> js_sys::Promise {
        js_sys::Promise::new(&mut |resolve, reject| {
            let mount = Mount {
                id: id.clone(),
                element: element.clone(),
                resolve,
                reject,
            };
            HOST.with_borrow_mut(|host| match host {
                Host::Starting { pending } => pending.push(mount),
                Host::Ready { app, islands } => {
                    let shown = app
                        .clone()
                        .update(|cx| show(cx, islands, &mount.id, &mount.element));
                    settle(&mount, shown);
                }
                Host::Failed => settle(&mount, Err("guide demos: no graphics".into())),
            });
        })
    }

    /// Closes `element`'s island, if it has one: its window and canvas go.
    #[wasm_bindgen]
    pub fn unmount(element: web_sys::Element) {
        HOST.with_borrow_mut(|host| {
            let Host::Ready { app, islands } = host else {
                return;
            };
            let Some(index) = islands.iter().position(|island| island.element == element) else {
                return;
            };
            let island = islands.remove(index);
            app.clone().update(|cx| {
                if let Err(error) = island
                    .window
                    .update(cx, |_, window, _| window.remove_window())
                {
                    log::error!("guide demos: cannot close an island: {error:#}");
                }
            });
        });
    }

    /// wasm-bindgen runs it when the page's loader first imports the bundle.
    #[wasm_bindgen(start)]
    pub fn start() {
        parallax::platform::web_init();
        let started = parallax::run(|cx| {
            parallax::web::set_semantics_mode(cx, parallax::web::SemanticsMode::On);
            super::launch(cx);
            let app = cx.to_async();
            HOST.with_borrow_mut(|host| {
                let pending = match std::mem::replace(host, Host::Failed) {
                    Host::Starting { pending } => pending,
                    Host::Ready { .. } | Host::Failed => Vec::new(),
                };
                let mut islands = Vec::new();
                for mount in &pending {
                    settle(mount, show(cx, &mut islands, &mount.id, &mount.element));
                }
                *host = Host::Ready { app, islands };
            });
        });
        if let Err(error) = started {
            log::error!("guide demos: no web platform: {error}");
        }
    }
}

#[cfg(target_family = "wasm")]
pub use web::{mount, unmount};

#[cfg(test)]
mod tests {
    use parallax::gpui::TestAppContext;

    use super::*;

    /// DEMOS has one row per `pub fn demo_<id>` in lib.rs, in the same order.
    #[test]
    fn every_demo_has_a_row() {
        let ids: Vec<&str> = include_str!("lib.rs")
            .lines()
            .filter_map(|line| line.strip_prefix("pub fn demo_"))
            .filter_map(|rest| rest.split('(').next())
            .collect();
        let rows: Vec<&str> = DEMOS.iter().map(|(id, _)| *id).collect();
        assert_eq!(rows, ids);
    }

    /// Every row of DEMOS renders under the docs' theme in a Root, as the page shows it.
    #[parallax::gpui::test]
    fn every_demo_draws(cx: &mut TestAppContext) {
        cx.update(launch);
        let host = cx.new(|_| DemoHost::default());
        let root_host = host.clone();
        let (_, cx) = cx.add_window_view(|window, cx| Root::new(root_host, window, cx));
        for (id, _) in DEMOS {
            let shown = cx.update(|_, cx| host.update(cx, |host, cx| host.show(id, cx)));
            assert!(shown, "demo {id}");
            cx.run_until_parked();
        }
        let unknown = cx.update(|_, cx| host.update(cx, |host, cx| host.show("nope", cx)));
        assert!(!unknown);
    }
}
