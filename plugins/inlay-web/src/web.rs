//! `web_session` and `web_view` on an `<iframe>` (docs/inlay-media-web.md, which says what a browser keeps from us
//! about a page of another site). The session owns the frame; a view is a box it moves into.

use std::cell::{Cell, RefCell};
use std::ffi::c_void;
use std::ptr::NonNull;
use std::rc::{Rc, Weak};

use js_sys::JSON;
use parallax::gpui::{App, Edges, SharedString, Window};
use parallax_inlay::value::{Reader, Value as _};
use parallax_inlay::wire::{Id, event};
use parallax_inlay::{Emitter, Error, Peers, RustInlay, take_props};
use wasm_bindgen::prelude::*;
use web_sys::{Document, Event, HtmlElement, HtmlIFrameElement, MessageEvent, Url};

use crate::{WebResult, WebScript, WebState};
use parallax_inlay::web::{self as dom, Listener};

/// Runs in every page we may reach, before the app's scripts and, for a page given as text, before its own. A page of
/// another site sends the same messages itself to be heard.
const BRIDGE: &str = include_str!("web/bridge.js");

/// What a page may do. Left out: taking the app's own page elsewhere (`allow-top-navigation`).
const ALLOWED: &str = "allow-same-origin allow-forms allow-popups allow-popups-to-escape-sandbox allow-modals \
     allow-downloads allow-pointer-lock allow-presentation allow-storage-access-by-user-activation";

/// What the app's own page may do and a page in it may too. The camera, the microphone and the place are left out: the
/// browser would not ask the person again for a page inside an app that has them.
const DELEGATED: &str = "autoplay; encrypted-media; fullscreen; picture-in-picture";

/// The bits of the props a page is loaded for.
const PAGE: u64 = 0b11;

/// `web_session`'s events, as its spec numbers them.
mod says {
    pub const STATE: u16 = 0;
    pub const PROGRESS: u16 = 1;
    pub const MESSAGE: u16 = 2;
    pub const OPENED: u16 = 3;
    pub const EVALUATED: u16 = 4;
    pub const FAILED: u16 = 5;
}

pub fn web_session(
    emitter: Emitter,
    _: &mut Window,
    _: &mut App,
) -> Result<Rc<dyn RustInlay>, Error> {
    let attributes = [("style", dom::FILL), ("allow", DELEGATED)];
    let frame: HtmlIFrameElement = dom::element("web_session", "iframe", &attributes)?;
    let page = web_sys::window().ok_or_else(|| Error::Create("web_session", "no window".into()))?;
    Ok(Rc::new_cyclic(|this: &Weak<Session>| {
        let on = |target: &web_sys::EventTarget, event, does: fn(&Session, Event)| {
            let this = this.clone();
            Listener::new(target, event, move |event| {
                if let Some(session) = this.upgrade() {
                    does(&session, event);
                }
            })
        };
        Session {
            this: this.clone(),
            emitter,
            props: RefCell::new(crate::WebSession::new("")),
            page: Cell::new(Page::None),
            url: RefCell::default(),
            past: Cell::default(),
            stepped: RefCell::default(),
            waiting: RefCell::default(),
            views: RefCell::default(),
            _listeners: [
                on(&frame, "load", |session, _| session.loaded()),
                on(&page, "message", Session::heard),
            ],
            frame,
        }
    }))
}

pub fn web_view(emitter: Emitter, _: &mut Window, _: &mut App) -> Result<Rc<dyn RustInlay>, Error> {
    let place = dom::element("web_view", "div", &[("style", dom::FILL)])?;
    Ok(Rc::new_cyclic(|this| View {
        this: this.clone(),
        emitter,
        place,
        props: RefCell::default(),
        session: RefCell::default(),
    }))
}

struct Session {
    this: Weak<Session>,
    emitter: Emitter,
    frame: HtmlIFrameElement,
    props: RefCell<crate::WebSession>,
    page: Cell<Page>,
    /// Last asked for by the app.
    url: RefCell<SharedString>,
    past: Cell<Past>,
    /// Scripts of the app's that came before the first page.
    waiting: RefCell<Vec<WebScript>>,
    /// Hears a step within the page last stepped in.
    stepped: RefCell<Option<Listener>>,
    /// Its views: the last one made has the frame, and the one before gets it back.
    views: RefCell<Vec<Weak<View>>>,
    _listeners: [Listener; 2],
}

#[derive(Clone, Copy, PartialEq)]
enum Page {
    None,
    /// The load that comes makes this of the history.
    Loading(Turn),
    Shown,
}

#[derive(Clone, Copy, PartialEq)]
enum Turn {
    First,
    Onward,
    Back,
    Forward,
    Again,
}

/// The page's history, counted from the loads: a browser tells an app nothing of another site's. A page's own steps
/// without a load (`pushState`) are missed.
#[derive(Clone, Copy, Default)]
struct Past {
    behind: u32,
    ahead: u32,
}

impl Past {
    fn after(self, turn: Turn) -> Self {
        let Self { behind, ahead } = self;
        match turn {
            Turn::First => Self::default(),
            Turn::Onward => Self {
                behind: behind + 1,
                ahead: 0,
            },
            Turn::Back => Self {
                behind: behind.saturating_sub(1),
                ahead: ahead + 1,
            },
            Turn::Forward => Self {
                behind: behind + 1,
                ahead: ahead.saturating_sub(1),
            },
            Turn::Again => self,
        }
    }
}

impl Session {
    /// The page's document, unless it is another site's.
    fn document(&self) -> Option<Document> {
        self.frame.content_document()
    }

    /// The page's window, unless it is another site's.
    fn window(&self) -> Option<web_sys::Window> {
        self.document()?.default_view()
    }

    /// Its own history, which Chromium and Safari 26 tell of a page we may reach.
    fn navigation(&self) -> Option<JsValue> {
        let window: JsValue = self.window()?.into();
        let navigation = dom::get(&window, "navigation");
        navigation.is_object().then_some(navigation)
    }

    /// The app's page, from the props.
    fn go(&self) {
        let props = self.props.borrow();
        if props.private && dom::get(&self.frame, "credentialless").is_undefined() {
            drop(props);
            // Shown all the same it would not be private.
            return self.fail("this browser has no private frames");
        }
        // Read when a page starts.
        let mut sandbox = ALLOWED.to_owned();
        if props.javascript {
            sandbox.push_str(" allow-scripts");
        }
        self.frame.set_attribute("sandbox", &sandbox).ok();
        dom::set(&self.frame, "credentialless", &props.private.into());
        if props.user_agent.is_some() {
            log::warn!("inlay-web: a page in a browser has the browser's user agent");
        }
        match &props.html {
            Some(html) => {
                let script = self.script().replace("</", "<\\/");
                let html = format!("<script>{script}</script>{html}");
                self.url.take();
                self.frame.set_srcdoc(&html);
                self.start();
            }
            None => self.visit(props.url.clone()),
        }
    }

    fn visit(&self, url: SharedString) {
        let within = self.within(&url);
        self.url.replace(url);
        self.open();
        if within {
            self.tell();
        } else {
            self.start();
        }
    }

    /// Whether `url` is a `#fragment` of the page that shows: the browser scrolls there, and says no `load`. Where
    /// another site's page went since is not known; a wrong yes only misses that load's start.
    fn within(&self, url: &str) -> bool {
        let here = self
            .document()
            .and_then(|document| document.url().ok())
            .unwrap_or_else(|| self.url.borrow().to_string());
        let page = |url: &str| {
            let base = dom::document()?.base_uri().ok()??;
            let url = Url::new_with_base(url, &base).ok()?;
            url.set_hash("");
            Some(url.href())
        };
        self.page.get() == Page::Shown && url.contains('#') && page(url) == page(&here)
    }

    /// Loads `url`.
    fn open(&self) {
        // It goes before `src`.
        self.frame.remove_attribute("srcdoc").ok();
        let url = self.url.borrow();
        if url.is_empty() {
            self.frame.remove_attribute("src").ok();
            self.page.set(Page::None);
        } else {
            self.frame.set_src(&url);
        }
    }

    /// After a page was asked for.
    fn start(&self) {
        if self.url.borrow().is_empty() && self.frame.srcdoc().is_empty() {
            return;
        }
        let turn = match self.page.get() {
            Page::None => Turn::First,
            Page::Loading(turn) => turn,
            Page::Shown => Turn::Onward,
        };
        self.begin(turn);
        // Without a view it loads all the same, as long as it is in the document.
        if !self.frame.is_connected() {
            dom::park(&self.frame);
        }
    }

    fn begin(&self, turn: Turn) {
        self.page.set(Page::Loading(turn));
        self.emitter.say(says::PROGRESS, &0.);
        self.tell();
    }

    fn fail(&self, why: &str) {
        self.emitter.say(says::FAILED, &SharedString::new(why));
    }

    fn script(&self) -> String {
        let props = self.props.borrow();
        let schemes: js_sys::Array = props
            .external_schemes
            .iter()
            .map(|scheme| JsValue::from_str(&scheme.to_lowercase()))
            .collect();
        let schemes = JSON::stringify(&schemes).map_or_else(|_| "[]".into(), String::from);
        let mut script = BRIDGE.replace("SCHEMES", &schemes);
        for own in &props.scripts {
            script.push('\n');
            script.push_str(own);
        }
        script
    }

    /// A browser says this of a page that could not be reached too: only a page of the app's own site shows more.
    fn loaded(&self) {
        let turn = match self.page.get() {
            // The empty page a frame starts with.
            Page::None => return,
            Page::Loading(turn) => turn,
            // A link of the page's.
            Page::Shown => Turn::Onward,
        };
        self.past.set(self.past.get().after(turn));
        self.page.set(Page::Shown);
        // A page given as text has it already.
        if self.frame.srcdoc().is_empty()
            && self.props.borrow().javascript
            && let Some(window) = self.window()
            && let Err(error) = dom::call(&window, "eval", &[&self.script().into()])
        {
            log::error!("inlay-web: the app's scripts: {}", dom::message(&error));
        }
        self.emitter.say(says::PROGRESS, &1.);
        self.tell();
        self.with_view(|view| {
            view.dress(self);
            view.emitter.emit(event::DRAWN, Vec::new());
        });
        for script in self.waiting.take() {
            self.evaluate(script);
        }
    }

    fn tell(&self) {
        let document = self.document().filter(|_| self.page.get() == Page::Shown);
        let past = self.past.get();
        let [can_go_back, can_go_forward] = match self.navigation() {
            Some(navigation) => ["canGoBack", "canGoForward"]
                .map(|side| dom::get(&navigation, side).as_bool().unwrap_or_default()),
            None => [past.behind > 0, past.ahead > 0],
        };
        let state = WebState {
            // Another site's page: what the app asked for, wherever its links led since.
            url: document
                .as_ref()
                .and_then(|document| document.url().ok())
                .map_or_else(|| self.url.borrow().clone(), SharedString::from),
            title: document.map_or_else(SharedString::default, |document| document.title().into()),
            can_go_back,
            can_go_forward,
            loading: matches!(self.page.get(), Page::Loading(_)),
        };
        self.emitter.say(says::STATE, &state);
    }

    /// web/bridge.js's messages.
    fn heard(&self, event: Event) {
        let Ok(event) = event.dyn_into::<MessageEvent>() else {
            return;
        };
        let from: JsValue = event.source().into();
        if from.is_null() || from != JsValue::from(self.frame.content_window()) {
            return;
        }
        let said = dom::get(&event.data(), "parallax");
        for (what, index) in [("message", says::MESSAGE), ("opened", says::OPENED)] {
            if let Some(text) = dom::get(&said, what).as_string() {
                self.emitter.say(index, &SharedString::from(text));
            }
        }
    }

    fn step(&self, turn: Turn) {
        let (forward, steps) = match turn {
            Turn::Back => (false, self.past.get().behind),
            _ => (true, self.past.get().ahead),
        };
        let name = if forward { "forward" } else { "back" };
        match self.navigation() {
            Some(navigation) => {
                let can = if forward { "canGoForward" } else { "canGoBack" };
                if !dom::get(&navigation, can).is_truthy() {
                    return;
                }
                dom::call(&navigation, name, &[]).ok();
            }
            // The frame's steps are among the app's own page's, so never more of them than were counted.
            None if steps > 0 => {
                let history = web_sys::window().map(|page| dom::get(&page, "history"));
                history.map(|history| dom::call(&history, name, &[]));
            }
            None => return,
        }
        self.page.set(Page::Loading(turn));
        // A step within the page (`pushState`, a `#fragment`) loads nothing: `popstate` is its end.
        let this = self.this.clone();
        self.stepped.replace(self.window().map(|window| {
            Listener::new(&window, "popstate", move |_| {
                let Some(session) = this.upgrade() else {
                    return;
                };
                if matches!(
                    session.page.get(),
                    Page::Loading(Turn::Back | Turn::Forward)
                ) {
                    session.page.set(Page::Shown);
                    session.tell();
                    // One made since the step waits for it.
                    session.with_view(|view| view.emitter.emit(event::DRAWN, Vec::new()));
                }
            })
        }));
    }

    fn reload(&self) {
        if self.page.get() == Page::None {
            return;
        }
        self.begin(Turn::Again);
        match self.window() {
            Some(window) => drop(window.location().reload()),
            // Another site's: what the app asked for, again, but for its `#fragment`, with which nothing would load.
            None => {
                let url = self.url.borrow();
                self.frame
                    .set_src(url.split('#').next().unwrap_or_default());
            }
        }
    }

    fn evaluate(&self, script: WebScript) {
        // The frame has an empty page until then, which would answer.
        if matches!(self.page.get(), Page::None | Page::Loading(Turn::First)) {
            self.waiting.borrow_mut().push(script);
            return;
        }
        let WebScript { id, source } = script;
        let result = match self.window() {
            Some(window) => dom::call(&window, "eval", &[&source.as_ref().into()]),
            None => Err("the browser runs no scripts in another site's page".into()),
        };
        let (ok, value) = match &result {
            // `undefined` has no JSON.
            Ok(value) => (
                true,
                JSON::stringify(value)
                    .ok()
                    .and_then(|json| json.as_string())
                    .unwrap_or_else(|| "null".into()),
            ),
            Err(error) => (false, dom::message(error)),
        };
        let value = value.into();
        self.emitter
            .say(says::EVALUATED, &WebResult { id, value, ok });
    }

    fn with_view(&self, tell: impl FnOnce(&View)) {
        let view = self.views.borrow().last().and_then(Weak::upgrade);
        if let Some(view) = view {
            tell(&view);
        }
    }

    /// The frame is somewhere else in the document now. `kept`: the page came with it.
    fn moved(&self, kept: bool) {
        // Loaded again from the start, its history gone.
        if !kept && self.page.get() != Page::None {
            self.begin(Turn::First);
        }
    }
}

impl RustInlay for Session {
    fn view(&self) -> Option<NonNull<c_void>> {
        None
    }

    fn apply(&self, mask: u64, from: &mut Reader, _: &Peers) {
        if take_props!(
            from,
            mask,
            self.props.borrow_mut(),
            [
                url,
                html,
                user_agent,
                javascript,
                inspectable,
                private,
                swipe_navigation,
                scripts,
                external_schemes,
            ]
        )
        .is_none()
        {
            log::error!("inlay-web: web_session's props do not decode");
            return;
        }
        if mask & PAGE != 0 {
            self.go();
        }
    }

    fn command(&self, index: u16, from: &mut Reader, _: &Peers) {
        match index {
            0 => {
                let Some(url) = SharedString::take(from) else {
                    return log::error!("inlay-web: `load` does not decode");
                };
                self.visit(url);
            }
            1 => self.step(Turn::Back),
            2 => self.step(Turn::Forward),
            3 => self.reload(),
            4 => {
                // Another site's page cannot be stopped.
                if let Some(window) = self.window() {
                    window.stop().ok();
                }
            }
            _ => match WebScript::take(from) {
                Some(script) => self.evaluate(script),
                None => log::error!("inlay-web: `evaluate` does not decode"),
            },
        }
    }
}

impl Drop for Session {
    fn drop(&mut self) {
        self.frame.remove();
    }
}

/// Where a session's page shows.
struct View {
    this: Weak<View>,
    emitter: Emitter,
    /// The box; the session's frame is its one child while this view has it.
    place: HtmlElement,
    props: RefCell<Props>,
    session: RefCell<Option<Rc<Session>>>,
}

/// `web_view`'s props, in the spec's order.
#[derive(Default)]
struct Props {
    session: Id,
    transparent: bool,
    insets: Edges<f64>,
}

impl View {
    fn dress(&self, session: &Session) {
        let props = self.props.borrow();
        // A browser shows what is behind a frame through a page without a background; alone in a tab it would be white.
        let behind = if props.transparent { "" } else { "white" };
        self.place.style().set_property("background", behind).ok();
        let page = session
            .document()
            .and_then(|document| document.document_element())
            .and_then(|root| root.dyn_into::<HtmlElement>().ok());
        if let Some(root) = page {
            let Edges {
                top,
                right,
                bottom,
                left,
            } = props.insets;
            // None leaves the page its own.
            let padding = if props.insets == Edges::default() {
                String::new()
            } else {
                format!("{top}px {right}px {bottom}px {left}px")
            };
            root.style().set_property("padding", &padding).ok();
        }
    }

    /// The session's frame comes here.
    fn show(&self, session: &Session) {
        session.moved(dom::adopt(&self.place, &session.frame));
        self.dress(session);
        if session.page.get() == Page::Shown {
            self.emitter.emit(event::DRAWN, Vec::new());
        }
    }

    fn leave(&self) {
        let Some(session) = self.session.take() else {
            return;
        };
        let had = session
            .views
            .borrow()
            .last()
            .is_some_and(|last| last.ptr_eq(&self.this));
        session
            .views
            .borrow_mut()
            .retain(|view| !view.ptr_eq(&self.this));
        if !had {
            return;
        }
        let before = session.views.borrow().last().and_then(Weak::upgrade);
        match before {
            Some(view) => view.show(&session),
            None => session.moved(dom::park(&session.frame)),
        }
    }
}

impl RustInlay for View {
    fn view(&self) -> Option<NonNull<c_void>> {
        dom::pointer(&self.place)
    }

    fn apply(&self, mask: u64, from: &mut Reader, peers: &Peers) {
        if take_props!(
            from,
            mask,
            self.props.borrow_mut(),
            [session, transparent, insets]
        )
        .is_none()
        {
            log::error!("inlay-web: web_view's props do not decode");
            return;
        }
        if mask & 1 == 0 {
            if let Some(session) = &*self.session.borrow() {
                self.dress(session);
            }
            return;
        }
        self.leave();
        // Destroyed before this came: the frame would lose its page outside the document.
        if !self.place.is_connected() {
            return;
        }
        let Some(session) = peers.get::<Session>(self.props.borrow().session) else {
            return;
        };
        session.views.borrow_mut().push(self.this.clone());
        self.session.replace(Some(session.clone()));
        self.show(&session);
    }

    fn command(&self, _: u16, _: &mut Reader, _: &Peers) {}

    /// While the box is still in the document, which its frame must not leave.
    fn leave(&self) {
        View::leave(self);
    }
}

impl Drop for View {
    fn drop(&mut self) {
        self.leave();
    }
}
