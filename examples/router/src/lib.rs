//! A notes app on the typed router (docs/router.md): a list, a note that keeps its stars when the OS ends the app, a
//! search whose text is in the address, and a page that asks to sign in first. The same pages by a tap, by a link
//! (`parallax-router://notes/3`) and by the browser's address.

use parallax::gpui::{Global, WeakEntity};
use parallax::motion::navigator::Route;
use parallax::prelude::*;
use parallax::router::{
    PageRow, PageState, PageTable, PageValues, Restore, Router, RouterConfig, open_router,
};
use parallax::widgets::{ScrollView, Section, Space, Text, VStack};

pub const TITLE: &str = "Notes";

#[derive(Clone, Debug, PartialEq)]
pub enum Page {
    List,
    Note { id: u32 },
    Search { text: String },
    Account,
    SignIn,
    NotFound { path: String },
}

/// One row per page. To add a page: a variant, a row, and its view in `route`.
const PAGES: [PageRow<Page>; 5] = [
    PageRow::new(
        "/",
        |_| Some(Page::List),
        |page| (*page == Page::List).then(PageValues::new),
    ),
    PageRow::new(
        "/notes/{id}",
        |values| {
            let id = values.get("id").filter(|id| NOTES.contains(id))?;
            Some(Page::Note { id })
        },
        |page| match page {
            Page::Note { id } => Some(PageValues::new().with("id", id)),
            _ => None,
        },
    )
    .over(|_| Page::List),
    PageRow::new(
        "/search",
        |values| {
            let text = values.get("text").unwrap_or_default();
            Some(Page::Search { text })
        },
        |page| match page {
            Page::Search { text } => Some(PageValues::new().with("text", text)),
            _ => None,
        },
    )
    .over(|_| Page::List),
    PageRow::new(
        "/account",
        |_| Some(Page::Account),
        |page| (*page == Page::Account).then(PageValues::new),
    )
    .over(|_| Page::List),
    PageRow::new(
        "/sign-in",
        |_| Some(Page::SignIn),
        |page| (*page == Page::SignIn).then(PageValues::new),
    )
    .over(|_| Page::List),
];

const NOTES: std::ops::RangeInclusive<u32> = 1..=5;

/// Whether the person signed in, which the redirect asks.
#[derive(Default)]
struct SignedIn(bool);

impl Global for SignedIn {}

fn signed_in(cx: &App) -> bool {
    cx.try_global::<SignedIn>()
        .is_some_and(|signed_in| signed_in.0)
}

/// The window's content: the router's pages.
pub struct Notes {
    router: Option<Entity<Router<Page>>>,
}

impl Notes {
    pub fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let table = PageTable::new(PAGES, |path| Page::NotFound { path: path.into() });
        let router = match table {
            Ok(table) => {
                let config = RouterConfig::new(table, |opening, _, cx| {
                    let router = opening.router.clone();
                    let view = cx.new(|_| PageView {
                        page: opening.page.clone(),
                        path: opening.path.to_owned().into(),
                        stars: opening.state.load().unwrap_or(0),
                        state: opening.state.clone(),
                        router,
                    });
                    Route::new(move |_, _, _| view.clone().into_any_element())
                })
                .redirect(|page, cx| match (page, signed_in(cx)) {
                    (Page::Account, false) => Some(Page::SignIn),
                    (Page::SignIn, true) => Some(Page::Account),
                    _ => None,
                })
                .restore(restore());
                Some(open_router(config, |_, _| None, window, cx))
            }
            Err(error) => {
                log::error!("router: {error}");
                None
            }
        };
        if let Some(router) = &router {
            let say = |router: &Router<Page>| {
                log::info!(
                    "router: at {:?}, {:?}",
                    router.path(),
                    Vec::from_iter(router.pages())
                )
            };
            say(router.read(cx));
            cx.observe(router, move |_, router, cx| say(router.read(cx)))
                .detach();
        }
        Self { router }
    }
}

/// Phones and the browser keep the pages themselves; a desktop does in the file `ROUTER_PAGES` names, for trying it.
fn restore() -> Restore {
    let restore = Restore::new(env!("CARGO_PKG_VERSION"));
    match std::env::var_os("ROUTER_PAGES") {
        Some(file) => restore.desktop_file(file),
        None => restore,
    }
}

impl Render for Notes {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let pages = self.router.as_ref();
        div()
            .size_full()
            .children(pages.map(|router| router.read(cx).navigator().clone()))
    }
}

/// One page of the app.
struct PageView {
    page: Page,
    path: SharedString,
    stars: u32,
    state: PageState,
    router: WeakEntity<Router<Page>>,
}

/// How a button moves the router.
type Move = fn(&mut Router<Page>, Page, &mut Window, &mut Context<Router<Page>>);

impl PageView {
    fn link(&self, label: impl Into<SharedString>, how: Move, page: Page) -> Button {
        let (label, router) = (label.into(), self.router.clone());
        Button::new(label.clone())
            .accessibility_label(label.clone())
            .label(label)
            .on_click(move |_, window, cx| {
                // Fails only once the window is gone.
                let _ = router.update(cx, |router, cx| how(router, page.clone(), window, cx));
            })
    }

    fn star(&mut self, cx: &mut Context<Self>) {
        self.stars += 1;
        if let Err(error) = self.state.save(&self.stars, cx) {
            log::error!("router: {error}");
        }
        cx.notify();
    }

    fn sign_in(&mut self, signed_in: bool, window: &mut Window, cx: &mut Context<Self>) {
        cx.set_global(SignedIn(signed_in));
        let _ = self
            .router
            .update(cx, |router, cx| router.refresh(window, cx));
    }
}

impl Render for PageView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let section = match &self.page {
            Page::List => Section::new("Notes")
                .children(
                    NOTES
                        .map(|id| self.link(format!("Note {id}"), Router::push, Page::Note { id })),
                )
                .child(self.link(
                    "Search for milk",
                    Router::push,
                    Page::Search {
                        text: "milk & eggs".into(),
                    },
                ))
                .child(self.link("Account", Router::push, Page::Account)),
            Page::Note { id } => Section::new(format!("Note {id}"))
                .child(Text::body(format!("{} stars", self.stars)))
                .child(
                    Button::new("star")
                        .label("Add a star")
                        .accessibility_label("Add a star")
                        .on_click(cx.listener(|page, _, _, cx| page.star(cx))),
                )
                .child(self.link(
                    "Next note, on top",
                    Router::push,
                    Page::Note {
                        id: id % NOTES.end() + 1,
                    },
                ))
                .child(self.link(
                    "Next note, instead",
                    Router::replace,
                    Page::Note {
                        id: id % NOTES.end() + 1,
                    },
                ))
                .child(self.link("All notes", Router::go, Page::List)),
            Page::Search { text } => {
                Section::new("Search").child(Text::body(format!("Looking for {text}")))
            }
            Page::Account => Section::new("Account").child(
                Button::new("out")
                    .label("Sign out")
                    .accessibility_label("Sign out")
                    .on_click(cx.listener(|page, _, window, cx| page.sign_in(false, window, cx))),
            ),
            Page::SignIn => Section::new("Sign in").child(
                Button::new("in")
                    .label("Sign in")
                    .accessibility_label("Sign in")
                    .on_click(cx.listener(|page, _, window, cx| page.sign_in(true, window, cx))),
            ),
            Page::NotFound { path } => Section::new("No such page")
                .child(Text::body(path.clone()))
                .child(self.link("All notes", Router::go, Page::List)),
        };
        div().size_full().bg(cx.theme().colors.background).child(
            ScrollView::new("page").size_full().child(
                VStack::new(Space::Section)
                    .p(Space::Section.px(window, cx))
                    .child(Text::body(self.path.clone()))
                    .child(section),
            ),
        )
    }
}

parallax::android_app_fixed!(TITLE, Notes::new);

/// Web entry point: wasm-bindgen runs it when the module loads.
#[cfg(target_family = "wasm")]
#[wasm_bindgen::prelude::wasm_bindgen(start)]
pub fn start() {
    parallax::platform::web_init();
    if let Err(error) = parallax::app_fixed(TITLE, Notes::new) {
        log::error!("no web platform: {error}");
    }
}
