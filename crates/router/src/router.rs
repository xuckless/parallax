// The redirect rules are ported from flutter/packages @ f52d7d7a, packages/go_router/lib/src/configuration.dart
// (`redirect`, `_addRedirect`, `_errorRouteMatchList`), and what `push`, `replace`, `go` and a location from the platform
// mean, and when each makes a new entry in the browser's history, from its parser.dart and information_provider.dart
// (`NavigatingType`, `routerReportsNewRouteInformation`). Saving in one go a moment after a change, and before the app
// leaves the screen, is flutter/flutter @ 3.50.1 packages/flutter/lib/src/services/restoration.dart's
// (`RestorationManager.scheduleSerializationFor`, `flushData`). Copyright 2013 and 2014 The Flutter Authors.
// BSD-3-Clause, see third_party/flutter/LICENSE. Parallax changes: pages are values of the app's enum, not matched
// routes; the pages under one come from its row (`PageRow::over`), not from nesting; redirects are answered at once.

//! The router: an app's pages over parallax-motion's `Navigator`, with the addresses, the browser's history and the
//! saved pages kept in step.

#[cfg(not(any(target_os = "android", target_os = "ios", target_family = "wasm")))]
use std::io::Read as _;
use std::{path::PathBuf, rc::Rc, time::Duration};

use gpui::{
    AnyWindowHandle, App, AppContext as _, AppLifecyclePhase, Context, Entity, RouteInformation,
    Subscription, Task, WeakEntity, Window,
};
use parallax_motion::navigator::{Navigator, Popped, Route, RouteId, RouteRef};
use serde_json::Value;

use crate::{
    Error, PageState, PageTable,
    saved::{self, SavedPage},
};

/// How many redirects may follow each other (go_router's `redirectLimit`).
pub const REDIRECT_LIMIT: usize = 5;

/// How long after a page's state changed it is saved, with what else changed meanwhile. Safari takes a hundred changes
/// of the browser's history in 30 seconds.
const SAVE_DELAY: Duration = Duration::from_millis(500);

/// Whether the pages come back after the OS ended the app: Android and iOS keep them while the app is in the
/// background. A desktop has no such thing; there they go into a file, if the app names one.
#[derive(Clone, Debug)]
pub struct Restore {
    app_version: String,
    #[cfg_attr(
        any(target_os = "android", target_os = "ios", target_family = "wasm"),
        allow(dead_code, reason = "the desktop's")
    )]
    desktop_file: Option<PathBuf>,
}

impl Restore {
    /// Saves as `app_version` (`env!("CARGO_PKG_VERSION")`). What another version saved is dropped: the app starts fresh.
    pub fn new(app_version: impl Into<String>) -> Self {
        Self {
            app_version: app_version.into(),
            desktop_file: None,
        }
    }

    /// On macOS, Windows and Linux, saves into `file`, a path of the app's own.
    pub fn desktop_file(mut self, file: impl Into<PathBuf>) -> Self {
        self.desktop_file = Some(file.into());
        self
    }
}

/// A page about to open, as [`RouterConfig::new`]'s function sees it.
pub struct OpeningPage<'a, P: 'static> {
    /// The page.
    pub page: &'a P,
    /// Its address.
    pub path: &'a str,
    /// Its saved state: read it now, keep the handle to save it.
    pub state: &'a PageState,
    /// The router, for the page's links. It can't be used before the page is built.
    pub router: &'a WeakEntity<Router<P>>,
}

type BuildRoute<P> = Rc<dyn Fn(&OpeningPage<P>, &mut Window, &mut App) -> Route>;
type Redirect<P> = Rc<dyn Fn(&P, &App) -> Option<P>>;

/// What an app tells its router: the pages, how each is built, and the rules.
pub struct RouterConfig<P: 'static> {
    table: Rc<PageTable<P>>,
    build: BuildRoute<P>,
    redirect: Option<Redirect<P>>,
    restore: Option<Restore>,
}

impl<P: Clone + PartialEq + 'static> RouterConfig<P> {
    /// The pages of `table`, each opened as the [`Route`] `build` makes for it: once per opening, so make the page's
    /// view there and let the route show it.
    pub fn new(
        table: PageTable<P>,
        build: impl Fn(&OpeningPage<P>, &mut Window, &mut App) -> Route + 'static,
    ) -> Self {
        Self {
            table: Rc::new(table),
            build: Rc::new(build),
            redirect: None,
            restore: None,
        }
    }

    /// The page to show instead of the one asked for, `None` for that one: a sign-in page, say. It is asked of every
    /// page before it opens, by whatever way, and again of its own answer, at most [`REDIRECT_LIMIT`] times. When the
    /// answers change (the person signed in), call [`Router::refresh`].
    pub fn redirect(mut self, redirect: impl Fn(&P, &App) -> Option<P> + 'static) -> Self {
        self.redirect = Some(Rc::new(redirect));
        self
    }

    /// Brings the pages back after the OS ended the app. Off without this.
    pub fn restore(mut self, restore: Restore) -> Self {
        self.restore = Some(restore);
        self
    }

    /// The table, to read an address before there is a router.
    pub fn table(&self) -> &Rc<PageTable<P>> {
        &self.table
    }
}

/// A page to show, before it has a route.
struct Place<P> {
    page: P,
    path: String,
    state: Option<Value>,
}

/// A page on the navigator.
struct Shown<P> {
    route: RouteId,
    page: P,
    path: String,
    state: PageState,
}

/// What a change of pages is to the browser's history (go_router's `RouteInformationReportingType`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Report {
    /// A new entry (`navigate`).
    NewEntry,
    /// The entry changed (`neglect`).
    SameEntry,
    /// The browser moved there itself.
    AlreadyThere,
}

/// The pages of one window: opens them on its [`Navigator`], which the window draws ([`Self::navigator`]). It notifies
/// (`cx.observe`) when the pages change.
pub struct Router<P: 'static> {
    table: Rc<PageTable<P>>,
    build: BuildRoute<P>,
    redirect: Option<Redirect<P>>,
    restore: Option<Restore>,
    navigator: Entity<Navigator>,
    window: AnyWindowHandle,
    /// The router's pages on the navigator, bottom first; routes the app pushed there itself are not among them.
    shown: Vec<Shown<P>>,
    /// The routes of `shown` as the platform was last told.
    reported: Vec<RouteId>,
    /// Runs while a page's state waits to be saved.
    save: Option<Task<()>>,
    _subscriptions: Vec<Subscription>,
}

impl<P: Clone + PartialEq + 'static> Router<P> {
    /// A router showing the page at `link` (what opened the app), or else in the browser the address's, or else the
    /// pages the OS kept, or else the page at `/`. Apps call the facade's `parallax::router::open_router`, which also
    /// sends it what opens the app later.
    pub fn open(
        config: RouterConfig<P>,
        link: Option<String>,
        window: &mut Window,
        cx: &mut App,
    ) -> Entity<Self> {
        cx.new(|cx| Self::new(config, link, window, cx))
    }

    fn new(
        RouterConfig {
            table,
            build,
            redirect,
            restore,
        }: RouterConfig<P>,
        link: Option<String>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let router = cx.weak_entity();
        let address = window.follow_route_information(cx, move |address, window, cx| {
            // Fails only once the router is gone, and nobody follows.
            let _ = router.update(cx, |router, cx| router.follow(address, window, cx));
        });
        let mut router = Self {
            table,
            build,
            redirect,
            restore,
            // Replaced below: a route needs the router's rules, and the navigator its first routes.
            navigator: cx.new(|cx| Navigator::new([], cx)),
            window: window.window_handle(),
            shown: Vec::new(),
            reported: Vec::new(),
            save: None,
            _subscriptions: Vec::new(),
        };
        let places = match (link, address) {
            (Some(link), _) => router.places_at(&link),
            (None, Some(address)) => router.places_of(&address),
            (None, None) => router
                .saved(window)
                .and_then(|text| router.saved_places(&text))
                .unwrap_or_else(|| router.places_at("/")),
        };
        let (routes, states): (Vec<_>, Vec<_>) = router
            .admitted(places, cx)
            .into_iter()
            .map(|place| {
                let (route, state) = router.route(&place, window, cx);
                (route, (place, state))
            })
            .unzip();
        router.navigator = cx.new(|cx| Navigator::new(routes, cx));
        let routes = router.navigator.read(cx).routes();
        router.shown = states
            .into_iter()
            .zip(routes)
            .map(|((place, state), route)| Shown {
                route: route.id,
                page: place.page,
                path: place.path,
                state,
            })
            .collect();
        router.sync(Report::SameEntry, window, cx);
        router._subscriptions = vec![
            // Back, a swipe, a pop from the page: the navigator moved by itself.
            cx.subscribe_in(&router.navigator, window, |router, _, _, window, cx| {
                router.sync(Report::NewEntry, window, cx)
            }),
            // The OS takes what is saved as the app leaves the screen.
            cx.on_app_lifecycle({
                let router = cx.weak_entity();
                move |phase, cx| match phase {
                    AppLifecyclePhase::Inactive | AppLifecyclePhase::Background => {
                        let _ = router.update(cx, |router, cx| router.save_now(cx));
                    }
                    AppLifecyclePhase::Active
                    | AppLifecyclePhase::Foreground
                    | AppLifecyclePhase::Disconnected => {}
                }
            }),
            cx.on_app_quit(|router, cx| {
                router.save_now(cx);
                std::future::ready(())
            }),
        ];
        router
    }

    /// The page stack to draw, and to push what is no page of the table on (a dialog's route).
    pub fn navigator(&self) -> &Entity<Navigator> {
        &self.navigator
    }

    /// The pages, bottom first.
    pub fn pages(&self) -> impl DoubleEndedIterator<Item = &P> {
        self.shown.iter().map(|shown| &shown.page)
    }

    /// The page on top.
    pub fn page(&self) -> Option<&P> {
        self.pages().next_back()
    }

    /// The address of the page on top.
    pub fn path(&self) -> Option<&str> {
        self.shown.last().map(|shown| &*shown.path)
    }

    /// Opens `page` over the pages there are, even when it is one of them.
    pub fn push(&mut self, page: P, window: &mut Window, cx: &mut Context<Self>) {
        self.push_for_result::<()>(page, window, cx);
    }

    /// [`Self::push`], and what the page is popped with (`Navigator::pop_with`).
    pub fn push_for_result<T: 'static>(
        &mut self,
        page: P,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Popped<T> {
        let place = self.redirected(self.place(page), cx);
        let popped = self.show(place, window, cx, |navigator, route, window, cx| {
            navigator.push(route, window, cx)
        });
        self.sync(Report::NewEntry, window, cx);
        popped
    }

    /// Puts `page` in place of the one on top, with no transition and no new entry in the browser's history.
    pub fn replace(&mut self, page: P, window: &mut Window, cx: &mut Context<Self>) {
        let Some(top) = self.shown.last().map(|shown| shown.route) else {
            return self.push(page, window, cx);
        };
        let place = self.redirected(self.place(page), cx);
        self.show(place, window, cx, |navigator, route, window, cx| {
            // What the app put over the page (a dialog's route) goes with it.
            navigator.pop_until(|route| route.id == top, window, cx);
            if let Err(error) = navigator.replace::<()>(top, route, window, cx) {
                log::error!("cannot replace the page on top: {error}");
            }
        });
        self.sync(Report::SameEntry, window, cx);
    }

    /// Goes to `page`: the pages become it and those its row puts under it ([`PageRow::over`](crate::PageRow::over)).
    /// The ones that stay are kept as they are.
    pub fn go(&mut self, page: P, window: &mut Window, cx: &mut Context<Self>) {
        let place = self.place(page);
        self.go_to(self.over_its_pages(place), Report::NewEntry, window, cx);
    }

    /// [`Self::go`] to the page at `path`, the unknown page when there is none.
    pub fn go_to_path(&mut self, path: &str, window: &mut Window, cx: &mut Context<Self>) {
        self.go_to(self.places_at(path), Report::NewEntry, window, cx);
    }

    /// Goes back a page, unless it is the first or refuses (`Navigator::maybe_pop`); `false` when nothing here took it.
    pub fn pop(&mut self, window: &mut Window, cx: &mut Context<Self>) -> bool {
        let popped = self
            .navigator
            .update(cx, |navigator, cx| navigator.maybe_pop(window, cx));
        self.sync(Report::NewEntry, window, cx);
        popped
    }

    /// Asks the redirect of the pages again: call it when its answers changed.
    pub fn refresh(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let places = self.shown.iter().map(|shown| Place {
            page: shown.page.clone(),
            path: shown.path.clone(),
            state: shown.state.value(),
        });
        self.go_to(places.collect(), Report::SameEntry, window, cx);
    }

    /// The browser moved to `address`, by back, forward or an edited address.
    fn follow(&mut self, address: RouteInformation, window: &mut Window, cx: &mut Context<Self>) {
        let places = self.places_of(&address);
        self.go_to(places, Report::AlreadyThere, window, cx);
        // A redirect led elsewhere, or the address is another writing of the page's.
        if self.path() != Some(&*address.location) || address.state.is_none() {
            self.store(Report::SameEntry, window);
        }
    }

    fn place(&self, page: P) -> Place<P> {
        Place {
            path: self.table.path(&page),
            page,
            state: None,
        }
    }

    /// `place` with the pages its row puts under it.
    fn over_its_pages(&self, place: Place<P>) -> Vec<Place<P>> {
        let under = self.table.under(&place.page);
        let mut places: Vec<_> = under.into_iter().map(|page| self.place(page)).collect();
        places.push(place);
        places
    }

    fn places_at(&self, path: &str) -> Vec<Place<P>> {
        let (page, path) = self.table.open(path);
        self.over_its_pages(Place {
            page,
            path,
            state: None,
        })
    }

    /// The pages an entry of the browser's history keeps, if they are its address's; else that address's.
    fn places_of(&self, address: &RouteInformation) -> Vec<Place<P>> {
        let at_address = self.places_at(&address.location);
        address
            .state
            .as_deref()
            .and_then(|state| self.saved_places(state))
            .filter(|kept| {
                kept.last().map(|place| &place.path) == at_address.last().map(|place| &place.path)
            })
            .unwrap_or(at_address)
    }

    /// The version the pages are saved as. The browser's history keeps them also without [`Restore`]: back needs them.
    fn app_version(&self) -> &str {
        self.restore
            .as_ref()
            .map_or("", |restore| &*restore.app_version)
    }

    fn saved_places(&self, text: &str) -> Option<Vec<Place<P>>> {
        let pages = saved::decode(self.app_version(), text)
            .map_err(|error| log::info!("starting without the saved pages: {error}"))
            .ok()?;
        let places = pages.into_iter().map(|SavedPage { path, state }| {
            let (page, path) = self.table.open(&path);
            Place { page, path, state }
        });
        Some(places.collect())
    }

    /// The pages of `places` the redirect lets open: the top one or where it leads, over those of the others that it
    /// leaves alone.
    fn admitted(&self, mut places: Vec<Place<P>>, cx: &App) -> Vec<Place<P>> {
        let Some(asked) = places.pop() else {
            return places;
        };
        let path = asked.path.clone();
        let top = self.redirected(asked, cx);
        if top.path != path {
            places = self.over_its_pages(top);
            return self.unredirected(places, cx);
        }
        places.push(top);
        self.unredirected(places, cx)
    }

    /// `places` without the pages under the top one that would lead elsewhere.
    fn unredirected(&self, mut places: Vec<Place<P>>, cx: &App) -> Vec<Place<P>> {
        let Some((redirect, top)) = self.redirect.as_ref().zip(places.pop()) else {
            return places;
        };
        places.retain(|place| redirect(&place.page, cx).is_none_or(|to| to == place.page));
        places.push(top);
        places
    }

    /// Where the redirects lead from `asked`; its own unknown page when they lead nowhere (`_errorRouteMatchList`).
    fn redirected(&self, asked: Place<P>, cx: &App) -> Place<P> {
        let Some(redirect) = &self.redirect else {
            return asked;
        };
        let asked_path = asked.path.clone();
        let mut place = asked;
        let mut history = vec![asked_path.clone()];
        while let Some(next) = redirect(&place.page, cx).filter(|next| *next != place.page) {
            let next = self.place(next);
            let looped = history.contains(&next.path);
            history.push(next.path.clone());
            let error = match looped {
                true => Error::RedirectLoop(history),
                // The first is where it began, not a redirect.
                false if history.len() > REDIRECT_LIMIT + 1 => Error::TooManyRedirects(history),
                false => {
                    place = next;
                    continue;
                }
            };
            log::error!("{error}");
            let (page, path) = self.table.unknown(&asked_path);
            return Place {
                page,
                path,
                state: None,
            };
        }
        place
    }

    /// `place`'s route, as the app builds it, and its state.
    fn route(
        &self,
        place: &Place<P>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> (Route, PageState) {
        let router = cx.weak_entity();
        let state = PageState::new(
            place.state.clone(),
            Rc::new({
                let router = router.clone();
                move |cx| {
                    // Later: a page may save while the router builds it.
                    let router = router.clone();
                    cx.defer(move |cx| {
                        let _ = router.update(cx, |router, cx| router.save_soon(cx));
                    });
                }
            }),
        );
        let opening = OpeningPage {
            page: &place.page,
            path: &place.path,
            state: &state,
            router: &router,
        };
        let route = (self.build)(&opening, window, cx).name(place.path.clone());
        (route, state)
    }

    /// Puts `place` on the navigator with `add`, which leaves its route on top.
    fn show<T>(
        &mut self,
        place: Place<P>,
        window: &mut Window,
        cx: &mut Context<Self>,
        add: impl FnOnce(&mut Navigator, Route, &mut Window, &mut Context<Navigator>) -> T,
    ) -> T {
        let (route, state) = self.route(&place, window, cx);
        let (added, top) = self.navigator.update(cx, |navigator, cx| {
            let added = add(navigator, route, window, cx);
            (added, navigator.routes().pop())
        });
        if let Some(top) = top {
            self.shown.push(Shown {
                route: top.id,
                page: place.page,
                path: place.path,
                state,
            });
        }
        added
    }

    /// Makes the pages those of `places` the redirect admits, keeping the ones both have from the bottom up.
    fn go_to(
        &mut self,
        places: Vec<Place<P>>,
        report: Report,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let places = self.admitted(places, cx);
        let kept = places
            .iter()
            .zip(&self.shown)
            // The page too: every page without an address of its own is at `/`.
            .take_while(|(place, shown)| place.path == shown.path && place.page == shown.page)
            .count();
        let last_kept = kept.checked_sub(1).map(|last| self.shown[last].route);
        let mut added = places.into_iter().skip(kept);
        match added.next() {
            None => self.navigator.update(cx, |navigator, cx| {
                navigator.pop_until(|route| Some(route.id) == last_kept, window, cx)
            }),
            Some(first) => {
                self.show(first, window, cx, |navigator, route, window, cx| {
                    let keep = |route: &RouteRef| Some(route.id) == last_kept;
                    drop(navigator.push_and_remove_until::<()>(route, keep, window, cx))
                });
                for place in added {
                    self.show(place, window, cx, |navigator, route, window, cx| {
                        drop(navigator.push::<()>(route, window, cx))
                    });
                }
            }
        }
        self.sync(report, window, cx);
    }

    /// Follows the navigator: drops the pages that left it and, if the pages changed, tells the platform.
    fn sync(&mut self, report: Report, window: &mut Window, cx: &mut Context<Self>) {
        let routes = self.navigator.read(cx).routes();
        self.shown
            .retain(|shown| routes.iter().any(|route| route.id == shown.route));
        let shown: Vec<_> = self.shown.iter().map(|shown| shown.route).collect();
        if shown != self.reported {
            self.reported = shown;
            self.store(report, window);
            cx.notify();
        }
    }

    /// Tells the platform where the app is, and gives it the pages to keep.
    fn store(&mut self, report: Report, window: &Window) {
        // Up to date again, whatever waited.
        self.save = None;
        let Some(location) = self.path().map(str::to_owned) else {
            return;
        };
        let state = self.saved_pages();
        if self.restore.is_some() {
            window.set_restoration_data(state.as_deref());
            self.write_desktop_file(state.as_deref());
        }
        let address = RouteInformation { location, state };
        match report {
            Report::NewEntry => window.set_route_information(&address, false),
            Report::SameEntry => window.set_route_information(&address, true),
            Report::AlreadyThere => {}
        }
    }

    fn saved_pages(&self) -> Option<String> {
        let pages = self.shown.iter().map(|shown| SavedPage {
            path: shown.path.clone(),
            state: shown.state.value(),
        });
        saved::encode(self.app_version(), pages.collect())
            .map_err(|error| log::error!("the pages are not saved: {error}"))
            .ok()
    }

    fn save_soon(&mut self, cx: &mut Context<Self>) {
        if self.save.is_none() {
            self.save = Some(cx.spawn(async move |router, cx| {
                cx.background_executor().timer(SAVE_DELAY).await;
                let _ = router.update(cx, |router, cx| router.save_now(cx));
            }));
        }
    }

    /// Saves a page's state that waits to be.
    fn save_now(&mut self, cx: &mut Context<Self>) {
        if self.save.is_none() {
            return;
        }
        let window = self.window;
        let stored = window.update(cx, |_, window, _| self.store(Report::SameEntry, window));
        // The window went first as the app quits; the file still takes it.
        if stored.is_err() {
            self.save = None;
            self.write_desktop_file(self.saved_pages().as_deref());
        }
    }

    /// What the OS or the desktop's file kept.
    fn saved(&self, window: &Window) -> Option<String> {
        let restore = self.restore.as_ref()?;
        cfg_select! {
            any(target_os = "android", target_os = "ios", target_family = "wasm") => {{
                let _ = restore;
                window.restoration_data()
            }}
            _ => {{
                let _ = window;
                let file = std::fs::File::open(restore.desktop_file.as_ref()?).ok()?;
                // One byte over the limit is enough to be refused as too large.
                let mut text = String::new();
                file.take(saved::MAX_SAVED_BYTES as u64 + 1)
                    .read_to_string(&mut text)
                    .ok()?;
                Some(text)
            }}
        }
    }

    /// Writes beside the file and renames, so a crash leaves the old one.
    #[cfg(not(any(target_os = "android", target_os = "ios", target_family = "wasm")))]
    fn write_desktop_file(&self, text: Option<&str>) {
        let file = self
            .restore
            .as_ref()
            .and_then(|restore| restore.desktop_file.as_ref());
        let (Some(file), Some(text)) = (file, text) else {
            return;
        };
        let new = file.with_extension("new");
        let written = file
            .parent()
            .map_or(Ok(()), std::fs::create_dir_all)
            .and_then(|()| std::fs::write(&new, text))
            .and_then(|()| std::fs::rename(&new, file));
        if let Err(error) = written {
            log::error!("cannot save the pages to {}: {error}", file.display());
        }
    }

    #[cfg(any(target_os = "android", target_os = "ios", target_family = "wasm"))]
    fn write_desktop_file(&self, _: Option<&str>) {}
}
