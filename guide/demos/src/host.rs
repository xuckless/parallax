//! The docs site's demo host (docs/docs-site.md, docs/web-islands.md). One GPUI app for the page, one window per
//! island: the page's loader (site/docs-gen/assets/islands.js) calls [`mount`] with a demo id and its `<parallax-island>`
//! element as that element nears the viewport, which opens a window whose canvas fills the element. Islands out of
//! view sleep (gpui_web draws no frames for them) and keep their state.
//! An element may name a look and appearance (`data-look="matter" data-appearance="light"`,
//! [`LOOKS`](parallax_looks::LOOKS) names; neutral and dark when absent): every mount sets that theme for the
//! island's window (`Theme::set_for_window`), so each island shows its own look.

use parallax::gpui::{AnyElement, Task, WindowHandle};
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
    ("controlled", |w, cx| {
        crate::demo_controlled(w, cx).into_any_element()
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
    ("context_menu", |w, cx| {
        crate::demo_context_menu(w, cx).into_any_element()
    }),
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
    ("zoom", |w, cx| crate::demo_zoom(w, cx).into_any_element()),
    ("zoom_in_scroll", |w, cx| {
        crate::demo_zoom_in_scroll(w, cx).into_any_element()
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
    ("animated_layout", |w, cx| {
        crate::demo_animated_layout(w, cx).into_any_element()
    }),
    ("list_layout", |w, cx| {
        crate::demo_list_layout(w, cx).into_any_element()
    }),
    ("floating_tab_bar", |w, cx| {
        crate::demo_floating_tab_bar(w, cx).into_any_element()
    }),
    ("flexible_title", |w, cx| {
        crate::demo_flexible_title(w, cx).into_any_element()
    }),
    ("chain", |w, cx| crate::demo_chain(w, cx).into_any_element()),
    ("hold_button", |w, cx| {
        crate::demo_hold_button(w, cx).into_any_element()
    }),
    ("icon_morph", |w, cx| {
        crate::demo_icon_morph(w, cx).into_any_element()
    }),
    ("glass", |w, cx| crate::demo_glass(w, cx).into_any_element()),
    ("hdr", |w, cx| crate::demo_hdr(w, cx).into_any_element()),
    ("looks", |w, cx| crate::demo_looks(w, cx).into_any_element()),
];

/// Every id → demo table, searched in order: the guide's, the site's and the gallery's (docs/site.md). A new one: a row.
const TABLES: &[&[(&str, Demo)]] = &[DEMOS, crate::site::SITE_DEMOS, crate::gallery::GALLERY];

/// The demo with `id`, from any of [`TABLES`].
pub fn find(id: &str) -> Option<Demo> {
    TABLES
        .iter()
        .flat_map(|table| table.iter())
        .find(|(known, _)| *known == id)
        .map(|(_, demo)| *demo)
}

/// The brand's black ground behind every demo (docs.css `--black`).
const GROUND: u32 = 0x000000;

/// `data-appearance` values → appearance, also looks.json's keys (examples/look_tokens.rs). Anything else is dark, the
/// site's ground.
pub const APPEARANCES: [(&str, Appearance); 2] =
    [("light", Appearance::Light), ("dark", Appearance::Dark)];

/// The theme an island asks for: look `name` (a `LOOKS` name) in `appearance` (an [`APPEARANCES`] name), set in
/// Geist (the browser gives GPUI no other font). The neutral dark look keeps the brand's black ground. None for an
/// unknown look.
pub fn island_theme(name: &str, appearance: Option<&str>, behaviour: &Behaviour) -> Option<Theme> {
    let look = parallax_looks::Look::from_name(name)?;
    let appearance = APPEARANCES
        .iter()
        .find(|(known, _)| Some(*known) == appearance)
        .map_or(Appearance::Dark, |(_, appearance)| *appearance);
    let mut theme = look.theme(appearance, behaviour);
    if look == parallax_looks::Look::Neutral && appearance == Appearance::Dark {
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
    /// Shows demo `id`. False for an id in none of [`TABLES`].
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

/// Geist (OFL, site/fonts): a browser gives GPUI no fonts, and the docs pages set their text in it. SemiBold and
/// ExtraBold are the homepage's control and heading weights (600, 800), so its islands set type as the page does.
const FONTS: [&[u8]; 4] = [
    include_bytes!("../../../site/fonts/Geist-Regular.ttf"),
    include_bytes!("../../../site/fonts/Geist-Medium.ttf"),
    include_bytes!("../../../site/fonts/Geist-SemiBold.ttf"),
    include_bytes!("../../../site/fonts/Geist-ExtraBold.ttf"),
];

/// `data-theme` values → a theme laid over the island's look: a page that draws its own palette names it here. Add a
/// row per page theme.
pub const THEMES: &[(&str, PageTheme)] = &[("site", crate::site_theme::site)];

/// A page theme: the look's theme in, the page's out.
pub type PageTheme = fn(Theme) -> Theme;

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

/// Opens an island's window: a [`DemoHost`] in a `Root` (overlay demos need it), returned so [`mount`] can switch.
/// The window opens asynchronously (GPUI 0.3.16): the task resolves to it once it is open.
pub fn open_window(
    cx: &mut App,
) -> (
    Task<parallax::gpui::Result<WindowHandle<Root>>>,
    Entity<DemoHost>,
) {
    let host = cx.new(|_| DemoHost::default());
    let root_host = host.clone();
    // An island opening as the reader scrolls must not take the keyboard from the one in use: a window takes
    // focus when clicked (docs/web-islands.md). Unfocused, it is still page content in view, so it animates at the
    // full rate (GPUI's default halves an inactive window's).
    let options = WindowOptions {
        focus: false,
        inactive_frame_interval: None,
        ..WindowOptions::default()
    };
    let opening = cx.open_window(options, |window, cx| {
        cx.new(|cx| Root::new(root_host, window, cx))
    });
    (opening, host)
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
    #[derive(Clone)]
    struct Island {
        element: web_sys::Element,
        window: WindowHandle<Root>,
        host: Entity<DemoHost>,
    }

    /// An island whose window is still opening (windows open asynchronously): the mounts of its element made
    /// meanwhile, in order.
    struct Opening {
        element: web_sys::Element,
        mounts: Vec<Mount>,
    }

    /// The page's GPUI app as `mount` sees it.
    enum Host {
        /// GPUI is still starting (graphics, fonts): mounts wait here, in order.
        Starting { pending: Vec<Mount> },
        /// Running: one island per mounted element, and the islands whose windows are still opening.
        Ready {
            app: AsyncApp,
            islands: Vec<Island>,
            opening: Vec<Opening>,
        },
        /// No graphics: every mount fails.
        Failed,
    }

    thread_local! {
        /// Forced by the JS boundary: `mount` and `unmount` are wasm exports the page calls with no GPUI context,
        /// so they find the app here. Written by `start` once GPUI runs, read by each call.
        static HOST: RefCell<Host> = const { RefCell::new(Host::Starting { pending: Vec::new() }) };
    }

    /// Opens `opening`'s island (a window whose canvas moves into its element): once the window is open, its
    /// mounts are shown in order and settled. A new island is kept only once one of them shows; otherwise, or when
    /// its element was unmounted meanwhile, its window closes again.
    fn open(app: &AsyncApp, opening: Opening) {
        let element = opening.element.clone();
        let (task, host) = app.update(super::open_window);
        HOST.with_borrow_mut(|state| match state {
            Host::Ready { opening: all, .. } => all.push(opening),
            Host::Starting { .. } | Host::Failed => {}
        });
        app.spawn(async move |cx: &mut AsyncApp| {
            let window = task.await;
            cx.update(|cx| opened(cx, &element, window, host));
        })
        .detach();
    }

    /// Ends an [`open`]: keeps the island and shows its element's mounts, or closes the window.
    fn opened(
        cx: &mut App,
        element: &web_sys::Element,
        window: parallax::gpui::Result<WindowHandle<Root>>,
        host: Entity<DemoHost>,
    ) {
        let mounts = HOST.with_borrow_mut(|state| match state {
            Host::Ready { opening, .. } => opening
                .iter()
                .position(|opening| opening.element == *element)
                .map(|index| opening.remove(index).mounts),
            Host::Starting { .. } | Host::Failed => None,
        });
        let window = match window {
            Ok(window) => window,
            Err(error) => {
                let error = JsValue::from(format!("guide demos: cannot open a window: {error:#}"));
                for mount in mounts.iter().flatten() {
                    settle(mount, Err(error.clone()));
                }
                return;
            }
        };
        let island = Island {
            element: element.clone(),
            window,
            host,
        };
        // Unmounted while opening: the window goes again.
        let Some(mounts) = mounts else {
            return close(cx, &island);
        };
        let shown: Vec<Result<(), JsValue>> = mounts
            .iter()
            .map(|mount| show_in(cx, &island, &mount.id))
            .collect();
        let placed = match shown.iter().any(Result::is_ok) {
            true => parallax::web::window_canvas(window.into())
                .ok_or_else(|| JsValue::from_str("guide demos: the window has no canvas"))
                .and_then(|canvas| element.append_child(&canvas).map(drop)),
            false => Err(JsValue::from_str("guide demos: no demo shows")),
        };
        match &placed {
            Ok(()) => HOST.with_borrow_mut(|state| match state {
                Host::Ready { islands, .. } => islands.push(island),
                Host::Starting { .. } | Host::Failed => {}
            }),
            Err(_) => close(cx, &island),
        }
        for (mount, shown) in mounts.iter().zip(shown) {
            settle(mount, shown.and(placed.clone()));
        }
    }

    /// Gives `island`'s window the look its element names (`data-look`, `data-appearance`; neutral and dark when
    /// absent) under the page theme it names (`data-theme`, a [`THEMES`](super::THEMES) row; none when absent), then
    /// switches it to demo `id`.
    fn show_in(cx: &mut App, island: &Island, id: &str) -> Result<(), JsValue> {
        let look = island
            .element
            .get_attribute("data-look")
            .unwrap_or_else(|| "neutral".into());
        let appearance = island.element.get_attribute("data-appearance");
        let behaviour = parallax::platform::behaviour::current_behaviour()
            .map_err(|error| JsValue::from(format!("guide demos: {error}")))?;
        let theme = super::island_theme(&look, appearance.as_deref(), &behaviour)
            .ok_or_else(|| JsValue::from(format!("guide demos: no look {look:?}")))?;
        let theme = match island.element.get_attribute("data-theme") {
            None => theme,
            Some(name) => super::THEMES
                .iter()
                .find(|(known, _)| *known == name)
                .map(|(_, over)| over(theme))
                .ok_or_else(|| JsValue::from(format!("guide demos: no theme {name:?}")))?,
        };
        theme.set_for_window(island.window.window_id(), cx);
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

    /// Closes `island`'s window; its canvas goes with it.
    fn close(cx: &mut App, island: &Island) {
        parallax::widgets::Theme::clear_for_window(island.window.window_id(), cx);
        if let Err(error) = island
            .window
            .update(cx, |_, window, _| window.remove_window())
        {
            log::error!("guide demos: cannot close an island: {error:#}");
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
            place(mount);
        })
    }

    /// What a mount does now: wait (for GPUI, or for its island's window to open), show in its open island, open
    /// an island, or fail.
    enum Placement {
        Waiting,
        Show(AsyncApp, Island, Mount),
        Open(AsyncApp, Mount),
        Fail(Mount),
    }

    /// Shows a mount now, or keeps it until GPUI runs or its island's window is open. The decision is taken with
    /// the host borrowed; GPUI is called after, so an island opening meanwhile finds the host free.
    fn place(mount: Mount) {
        let placement = HOST.with_borrow_mut(|host| match host {
            Host::Starting { pending } => {
                pending.push(mount);
                Placement::Waiting
            }
            Host::Ready {
                app,
                islands,
                opening,
            } => {
                let island = islands
                    .iter()
                    .find(|island| island.element == mount.element);
                let waiting = opening
                    .iter_mut()
                    .find(|opening| opening.element == mount.element);
                match (island, waiting) {
                    (Some(island), _) => Placement::Show(app.clone(), island.clone(), mount),
                    (None, Some(waiting)) => {
                        waiting.mounts.push(mount);
                        Placement::Waiting
                    }
                    (None, None) => Placement::Open(app.clone(), mount),
                }
            }
            Host::Failed => Placement::Fail(mount),
        });
        match placement {
            Placement::Waiting => {}
            Placement::Show(app, island, mount) => {
                let shown = app.update(|cx| show_in(cx, &island, &mount.id));
                settle(&mount, shown);
            }
            Placement::Open(app, mount) => open(
                &app,
                Opening {
                    element: mount.element.clone(),
                    mounts: vec![mount],
                },
            ),
            Placement::Fail(mount) => settle(&mount, Err("guide demos: no graphics".into())),
        }
    }

    /// Closes `element`'s island, if it has one: its window and canvas go. A mount still waiting for GPUI is
    /// dropped, its promise rejected.
    #[wasm_bindgen]
    pub fn unmount(element: web_sys::Element) {
        HOST.with_borrow_mut(|host| match host {
            Host::Starting { pending } => {
                let (gone, kept) = std::mem::take(pending)
                    .into_iter()
                    .partition(|mount| mount.element == element);
                *pending = kept;
                for mount in gone {
                    settle(&mount, Err("guide demos: unmounted".into()));
                }
            }
            Host::Ready {
                app,
                islands,
                opening,
            } => {
                if let Some(index) = islands.iter().position(|island| island.element == element) {
                    let island = islands.remove(index);
                    app.clone().update(|cx| close(cx, &island));
                }
                // An island still opening closes when its window opens (`opened` finds it gone).
                if let Some(index) = opening
                    .iter()
                    .position(|opening| opening.element == element)
                {
                    for mount in opening.remove(index).mounts {
                        settle(&mount, Err("guide demos: unmounted".into()));
                    }
                }
            }
            Host::Failed => {}
        });
    }

    /// Ends startup: `Ready` with `app`, or `Failed` without one; the mounts waiting meanwhile are placed.
    fn started(app: Option<AsyncApp>) {
        let next = match app {
            Some(app) => Host::Ready {
                app,
                islands: Vec::new(),
                opening: Vec::new(),
            },
            None => Host::Failed,
        };
        let pending = HOST.with_borrow_mut(|host| match std::mem::replace(host, next) {
            Host::Starting { pending } => pending,
            Host::Ready { .. } | Host::Failed => Vec::new(),
        });
        pending.into_iter().for_each(place);
    }

    /// wasm-bindgen runs it when the page's loader first imports the bundle.
    #[wasm_bindgen(start)]
    pub fn start() {
        parallax::platform::web_init();
        let ran = parallax::run(|cx| {
            parallax::web::set_semantics_mode(cx, parallax::web::SemanticsMode::On);
            super::launch(cx);
            // Islands open after launch, not during it: without graphics gpui_web shows its notice in place of a
            // window opened at launch, and islands are the page's own HTML (they say so themselves).
            cx.spawn(async move |cx: &mut AsyncApp| started(Some(cx.clone())))
                .detach();
        });
        if let Err(error) = ran {
            log::error!("guide demos: no web platform: {error}");
            started(None);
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

    /// Every look and appearance an island can name gives a theme in Geist; unknown looks give none.
    #[test]
    fn island_themes() {
        let row = parallax::platform::behaviour::web_behaviour(parallax::platform::Target::Linux)
            .expect("Linux has a behaviour row");
        for (name, _) in parallax_looks::LOOKS {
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
        let (_, ref mut cx) = cx.add_window_view(|window, cx| Root::new(root_host, window, cx));
        for (id, _) in TABLES.iter().flat_map(|table| table.iter()) {
            let shown = cx.update(|_, cx| host.update(cx, |host, cx| host.show(id, cx)));
            assert!(shown, "demo {id}");
            cx.run_until_parked();
        }
        let unknown = cx.update(|_, cx| host.update(cx, |host, cx| host.show("nope", cx)));
        assert!(!unknown);
    }
}
