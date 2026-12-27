//! `parallax::router`: parallax-router's typed pages (docs/router.md), and [`open_router`], which sends it what opens the
//! app ([`AppOpened`](crate::AppOpened)).

pub use ::parallax_router::*;

use gpui::{App, Entity, Window};

use crate::app_opened::{AppOpened, OpenedBy, hold, on_app_opened, take_held};

/// The address in a link: a web link's path and query (`https://example.com/notes/3` → `/notes/3`), and all that follows
/// the app's own scheme (`myapp://notes/3` → `/notes/3`).
fn link_path(link: &str) -> String {
    let (scheme, rest) = link.split_once(':').unwrap_or(("", link));
    let rest = rest.trim_start_matches('/');
    match scheme {
        "http" | "https" => format!("/{}", rest.split_once('/').map_or("", |(_, path)| path)),
        _ => format!("/{rest}"),
    }
}

/// The address `opened` asks for: a link's always (one that is no page's shows the unknown page), anything else's only
/// when the table knows it, since it may be an action's name, a widget's kind or a file's path.
fn opened_path<P: Clone + PartialEq>(table: &PageTable<P>, opened: &AppOpened) -> Option<String> {
    let page = opened.page.as_deref()?;
    match opened.by {
        OpenedBy::Link => Some(link_path(page)),
        _ => table.parse(page).is_some().then(|| page.to_owned()),
    }
}

/// Opens `window`'s router ([`Router::open`]) and sends it everything that opens the app: it takes the app's one
/// [`on_app_opened`] handler, so an app with a router sets none. `to_page` hears each first and may name the page itself
/// (a file's, a share's `payload`); for `None` a link goes to its path, and anything else whose `page` is a page's
/// address (`notes/3`) to that. Each is a [`Router::go`]. Call it as the window opens, once per window: links go to the
/// newest.
///
/// ```ignore
/// let router = parallax::router::open_router(config, |_, _| None, window, cx);
/// let pages = router.read(cx).navigator().clone(); // the window draws it
/// ```
pub fn open_router<P: Clone + PartialEq + 'static>(
    config: RouterConfig<P>,
    to_page: impl Fn(&AppOpened, &mut App) -> Option<P> + 'static,
    window: &mut Window,
    cx: &mut App,
) -> Entity<Router<P>> {
    let table = config.table().clone();
    let path = move |opened: &AppOpened, cx: &mut App| match to_page(opened, cx) {
        Some(page) => Some(table.path(&page)),
        None => opened_path(&table, opened),
    };
    // The last that opened the app is what the person did last.
    let mut first = None;
    for opened in take_held(cx) {
        first = path(&opened, cx).or(first);
    }
    let router = Router::open(config, first, window, cx);
    let (shown_in, weak) = (window.window_handle(), router.downgrade());
    on_app_opened(cx, move |opened, cx| {
        let Some(path) = path(&opened, cx) else {
            return log::info!("opened by {:?}, for no page of the router", opened.by);
        };
        let gone = shown_in.update(cx, |_, window, cx| {
            weak.update(cx, |router, cx| router.go_to_path(&path, window, cx))
        });
        if !matches!(gone, Ok(Ok(()))) {
            // Its window closed (Android ended the Activity): the next one's router starts there.
            hold(cx, opened);
        }
    });
    router
}
