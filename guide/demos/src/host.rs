//! The docs site's demo host (docs/docs-site.md). The browser runs one GPUI window for the whole page; the page's
//! loader (site/docs-gen/assets/docs.js) calls [`mount`] with a demo id and its `<parallax-demo>` element as that
//! element scrolls into view, which moves GPUI's canvas into the element and renders that demo there. Demos keep
//! their `use_keyed_state` state while hidden. An element may name a look and appearance (`data-look="matter"
//! data-appearance="light"`, [`LOOKS`](parallax_presets::LOOKS) names): mounting it sets that theme first (the theme
//! is the app's, so one look shows at a time).

use parallax::gpui::{AnyElement, WindowHandle};
use parallax::platform::behaviour::Behaviour;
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

/// Demos the site shows that no guide page has (the homepage's island; docs/site.md). Add a row per site demo.
pub const SITE_DEMOS: &[(&str, Demo)] = &[("showcase", |w, cx| {
    div()
        .flex()
        .flex_col()
        .gap_4()
        .child(crate::demo_button_variants(w, cx))
        .child(
            div()
                .flex()
                .flex_wrap()
                .gap_4()
                .items_center()
                .child(crate::demo_switch(w, cx))
                .child(crate::demo_checkbox(w, cx)),
        )
        .child(crate::demo_segmented(w, cx))
        .child(crate::demo_slider(w, cx))
        .into_any_element()
})];

/// Every table `mount` looks in, in order: the guide's, the site's, and with the `gallery` feature the local
/// widget gallery's (docs/site.md). Add a table here.
const TABLES: &[&[(&str, Demo)]] = &[
    DEMOS,
    SITE_DEMOS,
    #[cfg(feature = "gallery")]
    crate::gallery::GALLERY,
];

/// The demo with `id`, from any of [`TABLES`].
pub fn find(id: &str) -> Option<Demo> {
    TABLES
        .iter()
        .flat_map(|table| table.iter())
        .find(|(known, _)| *known == id)
        .map(|(_, demo)| *demo)
}

/// The brand's black ground behind every demo (site/src/tokens.rs `BLACK`).
const GROUND: u32 = 0x000000;

/// `data-appearance` values → appearance. Anything else is dark, the site's ground.
const APPEARANCES: [(&str, Appearance); 2] =
    [("light", Appearance::Light), ("dark", Appearance::Dark)];

/// The theme an island asks for: look `name` (a `LOOKS` name) in `appearance` (an [`APPEARANCES`] name), set in
/// Geist (the browser gives GPUI no other font). The neutral dark look keeps the brand's black ground. None for an
/// unknown look.
pub fn island_theme(name: &str, appearance: Option<&str>, behaviour: &Behaviour) -> Option<Theme> {
    let look = parallax_presets::Look::from_name(name)?;
    let appearance = APPEARANCES
        .iter()
        .find(|(known, _)| Some(*known) == appearance)
        .map_or(Appearance::Dark, |(_, appearance)| *appearance);
    let mut theme = look.theme(appearance, behaviour);
    if look == parallax_presets::Look::Neutral && appearance == Appearance::Dark {
        theme.colors.background = rgb(GROUND).into();
    }
    theme.text.font_family = Some("Geist".into());
    Some(theme)
}

/// The window's one view: the demo the page shows now, rendered afresh each frame as the guide's signature expects.
#[derive(Default)]
pub struct DemoHost {
    shown: Option<Demo>,
}

impl DemoHost {
    /// Shows demo `id`. False for an id not in [`DEMOS`].
    pub fn show(&mut self, id: &str, cx: &mut Context<Self>) -> bool {
        let Some(demo) = find(id) else {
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
        let ground = cx.theme().colors.background;
        let shown = self.shown.map(|demo| demo(window, cx));
        div()
            .size_full()
            .p(px(24.))
            .flex()
            .items_center()
            .justify_center()
            .bg(ground)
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
        Ok(behaviour) => match island_theme("neutral", Some("dark"), &behaviour) {
            Some(theme) => theme.set(cx),
            None => log::error!("guide demos: no neutral look"),
        },
        Err(error) => log::error!("guide demos: no behaviour row, no theme: {error}"),
    }
}

/// Opens the page's window: a [`DemoHost`] in a `Root` (overlay demos need it), returned so [`mount`] can switch.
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
        let Host::Ready {
            window,
            host,
            canvas,
            ..
        } = host
        else {
            return Err("guide demos: the window is not open".into());
        };
        if let Some(look) = mount.element.get_attribute("data-look") {
            let appearance = mount.element.get_attribute("data-appearance");
            let behaviour = parallax::platform::behaviour::current_behaviour()
                .map_err(|error| JsValue::from(format!("guide demos: {error}")))?;
            let theme = super::island_theme(&look, appearance.as_deref(), &behaviour)
                .ok_or_else(|| JsValue::from(format!("guide demos: no look {look:?}")))?;
            theme.set(cx);
        }
        mount.element.append_child(canvas)?;
        let shown = window.update(cx, |_, _, cx| {
            host.update(cx, |host, cx| host.show(&mount.id, cx))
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
        document
            .query_selector("body > canvas")
            .ok()??
            .dyn_into()
            .ok()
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
                    *host = Host::Ready {
                        app,
                        window,
                        host: demo_host,
                        canvas,
                    };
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

    /// Every look and appearance an island can name gives a theme in Geist; unknown looks give none.
    #[test]
    fn island_themes() {
        let row = parallax::platform::behaviour::web_behaviour(parallax::platform::Target::Linux)
            .unwrap();
        for (name, _) in parallax_presets::LOOKS {
            for appearance in [Some("light"), Some("dark"), None] {
                let theme = island_theme(name, appearance, &row).expect(name);
                assert_eq!(theme.text.font_family.as_deref(), Some("Geist"), "{name}");
            }
        }
        let ground = island_theme("neutral", Some("dark"), &row).map(|t| t.colors.background);
        assert_eq!(ground, Some(rgb(GROUND).into()));
        assert!(island_theme("nope", None, &row).is_none());
    }

    /// Every row of DEMOS renders under the docs' theme in a Root, as the page shows it.
    #[parallax::gpui::test]
    fn every_demo_draws(cx: &mut TestAppContext) {
        cx.update(launch);
        let host = cx.new(|_| DemoHost::default());
        let root_host = host.clone();
        let (_, cx) = cx.add_window_view(|window, cx| Root::new(root_host, window, cx));
        for (id, _) in TABLES.iter().flat_map(|table| table.iter()) {
            let shown = cx.update(|_, cx| host.update(cx, |host, cx| host.show(id, cx)));
            assert!(shown, "demo {id}");
            cx.run_until_parked();
        }
        let unknown = cx.update(|_, cx| host.update(cx, |host, cx| host.show("nope", cx)));
        assert!(!unknown);
    }
}
