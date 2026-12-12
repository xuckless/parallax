//! `web_session` and `web_view` on an `<iframe>` (docs/inlay-media-web.md, which says what a browser keeps from us
//! about a page of another site). The session owns the frame; a view is a box it moves into.

use std::cell::{Cell, RefCell};
use std::ffi::c_void;
use std::ptr::NonNull;
use std::rc::{Rc, Weak};

use js_sys::JSON;
use parallax::gpui::{App, Edges, SharedString, Window};
use parallax_inlay::WireReader;
use parallax_inlay::{Error, InlayEventSender, InlayImplementedInRust, LiveInlays};
use wasm_bindgen::prelude::*;
use web_sys::{Document, Event, HtmlElement, HtmlIFrameElement, MessageEvent, Url};

use crate::{
    JavascriptResult, JavascriptToEvaluate, WebPageState, WebSessionCommand, WebSessionEvent,
    WebSessionProps, WebViewProps,
};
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

pub fn web_session(
    event_sender: InlayEventSender,
    _: &mut Window,
    _: &mut App,
) -> Result<Rc<dyn InlayImplementedInRust>, Error> {
    let attributes = [("style", dom::FILL), ("allow", DELEGATED)];
    let frame: HtmlIFrameElement = dom::element("web_session", "iframe", &attributes)?;
    let page = web_sys::window()
        .ok_or_else(|| Error::CreationFailed("web_session", "no window".into()))?;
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
            event_sender,
            props: RefCell::default(),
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

pub fn web_view(
    event_sender: InlayEventSender,
    _: &mut Window,
    _: &mut App,
) -> Result<Rc<dyn InlayImplementedInRust>, Error> {
    let place = dom::element("web_view", "div", &[("style", dom::FILL)])?;
    Ok(Rc::new_cyclic(|this| View {
        this: this.clone(),
        event_sender,
        place,
        props: RefCell::default(),
        session: RefCell::default(),
    }))
}

struct Session {
    this: Weak<Session>,
    event_sender: InlayEventSender,
    frame: HtmlIFrameElement,
    props: RefCell<WebSessionProps>,
    page: Cell<Page>,
    /// Last asked for by the app.
    url: RefCell<SharedString>,
    past: Cell<Past>,
    /// Scripts of the app's that came before the first page.
    waiting: RefCell<Vec<JavascriptToEvaluate>>,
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
        if props.private_browsing && dom::get(&self.frame, "credentialless").is_undefined() {
            drop(props);
            // Shown all the same it would not be private.
            return self.fail("this browser has no private frames");
        }
        // Read when a page starts.
        let mut sandbox = ALLOWED.to_owned();
        if props.javascript_enabled {
            sandbox.push_str(" allow-scripts");
        }
        self.frame.set_attribute("sandbox", &sandbox).ok();
        dom::set(
            &self.frame,
            "credentialless",
            &props.private_browsing.into(),
        );
        if props.user_agent.is_some() {
            log::warn!("inlay-web-view: a page in a browser has the browser's user agent");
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
        WebSessionEvent::LoadingProgressChanged(0.).send_to_app(&self.event_sender);
        self.tell();
    }

    fn fail(&self, why: &str) {
        WebSessionEvent::LoadingFailed(why.to_owned().into()).send_to_app(&self.event_sender);
    }

    fn script(&self) -> String {
        let props = self.props.borrow();
        let schemes: js_sys::Array = props
            .url_schemes_sent_to_app
            .iter()
            .map(|scheme| JsValue::from_str(&scheme.to_lowercase()))
            .collect();
        let schemes = JSON::stringify(&schemes).map_or_else(|_| "[]".into(), String::from);
        let mut script = BRIDGE.replace("SCHEMES", &schemes);
        for own in &props.scripts_run_before_page {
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
            && self.props.borrow().javascript_enabled
            && let Some(window) = self.window()
            && let Err(error) = dom::call(&window, "eval", &[&self.script().into()])
        {
            log::error!(
                "inlay-web-view: the app's scripts: {}",
                dom::message(&error)
            );
        }
        WebSessionEvent::LoadingProgressChanged(1.).send_to_app(&self.event_sender);
        self.tell();
        self.with_view(|view| {
            view.dress(self);
            view.event_sender.first_frame_drawn();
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
        let state = WebPageState {
            // Another site's page: what the app asked for, wherever its links led since.
            url: document
                .as_ref()
                .and_then(|document| document.url().ok())
                .map_or_else(|| self.url.borrow().clone(), SharedString::from),
            title: document.map_or_else(SharedString::default, |document| document.title().into()),
            can_go_back,
            can_go_forward,
            is_loading: matches!(self.page.get(), Page::Loading(_)),
        };
        WebSessionEvent::PageStateChanged(state).send_to_app(&self.event_sender);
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
        type Says = fn(SharedString) -> WebSessionEvent;
        let tells: [(&str, Says); 2] = [
            ("message", WebSessionEvent::PageMessageReceived),
            ("opened", WebSessionEvent::LinkSentToApp),
        ];
        for (what, event) in tells {
            if let Some(text) = dom::get(&said, what).as_string() {
                event(text.into()).send_to_app(&self.event_sender);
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
                    session.with_view(|view| view.event_sender.first_frame_drawn());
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

    fn evaluate(&self, script: JavascriptToEvaluate) {
        // The frame has an empty page until then, which would answer.
        if matches!(self.page.get(), Page::None | Page::Loading(Turn::First)) {
            self.waiting.borrow_mut().push(script);
            return;
        }
        let JavascriptToEvaluate { id, source } = script;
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
        WebSessionEvent::JavascriptEvaluated(JavascriptResult {
            id,
            json_or_error_message: value,
            succeeded: ok,
        })
        .send_to_app(&self.event_sender);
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

impl InlayImplementedInRust for Session {
    fn apply_props(&self, mask: u64, from: &mut WireReader, _: &LiveInlays) -> Option<()> {
        self.props.borrow_mut().read_changed(mask, from)?;
        if mask & (WebSessionProps::URL | WebSessionProps::HTML) != 0 {
            self.go();
        }
        Some(())
    }

    fn run_command(&self, index: u16, from: &mut WireReader, _: &LiveInlays) -> Option<()> {
        match WebSessionCommand::read_from(index, from)? {
            WebSessionCommand::LoadUrl(url) => {
                self.visit(url);
            }
            WebSessionCommand::GoBack => self.step(Turn::Back),
            WebSessionCommand::GoForward => self.step(Turn::Forward),
            WebSessionCommand::Reload => self.reload(),
            WebSessionCommand::StopLoading => {
                // Another site's page cannot be stopped.
                if let Some(window) = self.window() {
                    window.stop().ok();
                }
            }
            WebSessionCommand::EvaluateJavascript(script) => self.evaluate(script),
        }
        Some(())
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
    event_sender: InlayEventSender,
    /// The box; the session's frame is its one child while this view has it.
    place: HtmlElement,
    props: RefCell<WebViewProps>,
    session: RefCell<Option<Rc<Session>>>,
}

impl View {
    fn dress(&self, session: &Session) {
        let props = self.props.borrow();
        // A browser shows what is behind a frame through a page without a background; alone in a tab it would be white.
        let behind = if props.transparent_background {
            ""
        } else {
            "white"
        };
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
            } = props.content_insets;
            // None leaves the page its own.
            let padding = if props.content_insets == Edges::default() {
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
            self.event_sender.first_frame_drawn();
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

impl InlayImplementedInRust for View {
    fn native_view_pointer(&self) -> Option<NonNull<c_void>> {
        dom::pointer(&self.place)
    }

    fn apply_props(
        &self,
        mask: u64,
        from: &mut WireReader,
        live_inlays: &LiveInlays,
    ) -> Option<()> {
        self.props.borrow_mut().read_changed(mask, from)?;
        if mask & WebViewProps::SESSION == 0 {
            if let Some(session) = &*self.session.borrow() {
                self.dress(session);
            }
            return Some(());
        }
        self.leave();
        // Destroyed before this came: the frame would lose its page outside the document.
        if !self.place.is_connected() {
            return Some(());
        }
        let session = live_inlays.get::<Session>(self.props.borrow().session);
        if let Some(session) = session {
            session.views.borrow_mut().push(self.this.clone());
            self.session.replace(Some(session.clone()));
            self.show(&session);
        }
        Some(())
    }

    /// While the box is still in the document, which its frame must not leave.
    fn before_view_removed(&self) {
        View::leave(self);
    }
}

impl Drop for View {
    fn drop(&mut self) {
        self.leave();
    }
}
