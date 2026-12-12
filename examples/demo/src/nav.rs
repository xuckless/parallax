//! Where the person is and how they move: the places (one page stack each), the pushed routes, and the shell that
//! shows them by window size.
//!
//! - The size class picks the navigation, through parallax-widgets' own table (`ShellNavigation::for_class`): a
//!   bottom tab bar on a phone, a side bar from 600 px. The side bar's width and the right column come from the
//!   window's width (`FRAMES`).
//! - Each place keeps its own page stack (`TabStacks`, one parallax-motion navigator per place) with the platform's
//!   page transition and back (iOS swipe, Android predictive back, the browser's back button, Escape).
//! - Screens move with `push(app, Route::Post(id), window, cx)`, `back(app, window, cx)` and `open(app, place, …)`.
//! - A route says where it shows (`Layer`): most go on the shown place's stack, inside the shell; media covers the
//!   whole window, side bar and tab bar included, as X's media viewer does, on the window's own stack
//!   (`Paraphrase::window_stack`, the shell at its root).
//!
//! NavigationShell is not used: it has no slot for X's Post button, the account chip or the compose FAB, and its
//! sidebar is a raised Material drawer. The shell keeps its size-class table and builds X's chrome from TabBar; iOS and Android phones
//! get the OS's own bar (`os_tab_bar`).

use parallax::gpui::{
    AnyElement, AnyView, App, AppContext as _, Entity, FocusHandle, FontWeight,
    InteractiveElement as _, IntoElement as _, ParentElement as _, Pixels, Role, SharedString,
    StatefulInteractiveElement as _, Styled as _, Window, div, prelude::FluentBuilder as _, px,
    relative,
};
use parallax::icons::icon;
use parallax::motion::navigator;
use parallax::motion::transitions::PageTransition;
use parallax::widgets::{
    ActiveTheme as _, Appearance, Avatar, AvatarSize, Badge, BadgeContent, BadgePart, DialogPart,
    Modals, NavigationDrawer, NavigationDrawerItem, NavigationDrawerPart, Placement,
    ShellNavigation, SizeClass, TabBar, TabBarItem, TabBarPart, Text,
};
use parallax_inlay::{Inlay, Layer as InlayLayer, icon_path};
use parallax_inlay_chrome as chrome;

use crate::data::{ChatId, PostId, SpaceId, UserId};
use crate::screens::{
    bookmarks, chat, compose, edit_profile, explore, home, labs, media_viewer, messages, money,
    notifications, post_detail, prism, profile, settings, spaces,
};
use crate::state::Paraphrase;
use crate::theme::Palette;

/// A top-level place: one page stack each.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Place {
    Home,
    Explore,
    Prism,
    Spaces,
    Notifications,
    Messages,
    Bookmarks,
    Money,
    Profile,
    Settings,
    Labs,
}

/// One place's row: its name in launch options, label, icon (parallax-icons) and Apple's symbol for it on a phone's tab
/// bar (`None`: it opens from the account drawer). Order = the side bar's and the page stacks'. To add a place: a variant,
/// a row here and its arm in `root`.
pub struct PlaceRow {
    pub place: Place,
    pub name: &'static str,
    pub label: &'static str,
    pub icon: &'static str,
    pub phone_tab: Option<&'static str>,
}

pub const PLACES: [PlaceRow; 11] = [
    row(Place::Home, "home", "Home", "house", Some("house")),
    row(
        Place::Explore,
        "explore",
        "Explore",
        "search",
        Some("magnifyingglass"),
    ),
    row(Place::Prism, "prism", "Prism", "sparkles", Some("sparkles")),
    row(
        Place::Spaces,
        "spaces",
        "Spaces",
        "audio-lines",
        Some("waveform"),
    ),
    row(
        Place::Notifications,
        "notifications",
        "Notifications",
        "bell",
        Some("bell"),
    ),
    row(
        Place::Messages,
        "messages",
        "Messages",
        "mail",
        Some("envelope"),
    ),
    row(Place::Bookmarks, "bookmarks", "Bookmarks", "bookmark", None),
    row(Place::Money, "money", "Money", "wallet", None),
    row(Place::Profile, "profile", "Profile", "user", None),
    row(Place::Settings, "settings", "Settings", "settings", None),
    row(Place::Labs, "labs", "Labs", "flask-conical", None),
];

const fn row(
    place: Place,
    name: &'static str,
    label: &'static str,
    icon: &'static str,
    phone_tab: Option<&'static str>,
) -> PlaceRow {
    PlaceRow {
        place,
        name,
        label,
        icon,
        phone_tab,
    }
}

/// Where a route's page shows: on the shown place's stack inside the shell, or over the whole window.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Layer {
    Place,
    Window,
}

/// A page pushed on the shown place's stack, or over the window (`Route::presentation`).
#[derive(Clone, Debug, PartialEq)]
pub enum Route {
    Post(PostId),
    Profile(UserId),
    Chat(ChatId),
    Compose,
    /// The composer opened with a launch scene (`compose:1` text and a poll, `compose:2` the schedule sheet).
    ComposeScene(usize),
    Settings,
    Money,
    Spaces,
    Labs,
    Bookmarks,
    Media {
        post: PostId,
        index: usize,
    },
    EditProfile,
    Search(SharedString),
    /// A live audio room (spaces lane).
    Room(SpaceId),
    /// Prism with suggestion `n` asked and answered (prism lane).
    Ask(usize),
    /// Money with the send sheet open (money lane).
    Send,
    /// One settings page (`settings:display`, `setting:about`).
    Setting(settings::Page),
    /// Labs showing one section of cards (`labs:elastic`).
    LabsSection(labs::Section),
}

impl Route {
    /// The route's screen, a new view each push.
    fn view(&self, app: &Entity<Paraphrase>, cx: &mut App) -> AnyView {
        let app = app.clone();
        match self.clone() {
            Route::Post(id) => cx
                .new(|cx| post_detail::PostDetail::new(app, id, cx))
                .into(),
            Route::Profile(user) => cx.new(|cx| profile::Profile::new(app, user, cx)).into(),
            Route::Chat(id) => cx.new(|cx| chat::Chat::new(app, id, cx)).into(),
            Route::Compose => cx.new(|cx| compose::Compose::new(app, cx)).into(),
            Route::ComposeScene(n) => cx
                .new(|cx| compose::Compose::scene(app, compose::Scene::of(n), cx))
                .into(),
            Route::Settings => cx.new(|cx| settings::Settings::new(app, cx)).into(),
            Route::Money => cx.new(|cx| money::Money::new(app, cx)).into(),
            Route::Spaces => cx.new(|cx| spaces::Spaces::new(app, cx)).into(),
            Route::Labs => cx.new(|cx| labs::Labs::new(app, cx)).into(),
            Route::Bookmarks => cx.new(|cx| bookmarks::Bookmarks::new(app, cx)).into(),
            Route::Media { post, index } => cx
                .new(|cx| media_viewer::MediaViewer::new(app, post, index, cx))
                .into(),
            Route::EditProfile => cx.new(|cx| edit_profile::EditProfile::new(app, cx)).into(),
            Route::Search(query) => cx.new(|cx| explore::Explore::search(app, query, cx)).into(),
            Route::Room(id) => cx.new(|cx| spaces::Room::new(app, id, cx)).into(),
            Route::Ask(n) => cx.new(|cx| prism::Prism::asked(app, n, cx)).into(),
            Route::Send => cx.new(|cx| money::Money::sending(app, cx)).into(),
            Route::Setting(page) => cx
                .new(|cx| settings::Settings::page(app, Some(page), cx))
                .into(),
            Route::LabsSection(section) => cx
                .new(|cx| labs::Labs::section(app, Some(section), cx))
                .into(),
        }
    }

    /// Where the route shows, and its own transition where it is not the platform's. To change one: its arm.
    fn presentation(&self) -> (Layer, Option<PageTransition>) {
        match self {
            Route::Compose | Route::ComposeScene(_) => {
                (Layer::Place, Some(PageTransition::FadeUpwards))
            }
            Route::Media { .. } => (Layer::Window, Some(PageTransition::Zoom)),
            Route::Post(_)
            | Route::Profile(_)
            | Route::Chat(_)
            | Route::Settings
            | Route::Money
            | Route::Spaces
            | Route::Labs
            | Route::Bookmarks
            | Route::EditProfile
            | Route::Search(_)
            | Route::Room(_)
            | Route::Ask(_)
            | Route::Send
            | Route::Setting(_)
            | Route::LabsSection(_) => (Layer::Place, None),
        }
    }

    /// The route for a place a phone's tab bar has no tab for (`open`).
    fn of_place(place: Place, me: UserId) -> Option<Route> {
        match place {
            Place::Bookmarks => Some(Route::Bookmarks),
            Place::Money => Some(Route::Money),
            Place::Profile => Some(Route::Profile(me)),
            Place::Settings => Some(Route::Settings),
            Place::Labs => Some(Route::Labs),
            Place::Spaces => Some(Route::Spaces),
            Place::Home
            | Place::Explore
            | Place::Prism
            | Place::Notifications
            | Place::Messages => None,
        }
    }

    /// The route from a launch option: `post:12`, `profile:3`, `chat:0`, `media:5` (`media:5:2`: its third item),
    /// `search:rust`, `compose`, ….
    /// To add one: an arm.
    pub fn parse(text: &str) -> Option<Route> {
        let (name, arg) = text.split_once(':').unwrap_or((text, "0"));
        let n = arg.parse().unwrap_or(0);
        Some(match name {
            "post" => Route::Post(n),
            "profile" => Route::Profile(n),
            "chat" => Route::Chat(n),
            "compose" => match n {
                0 => Route::Compose,
                n => Route::ComposeScene(n),
            },
            "settings" => match settings::Page::named(arg) {
                Some(page) => Route::Setting(page),
                None => Route::Settings,
            },
            "money" => Route::Money,
            "spaces" => Route::Spaces,
            "labs" => match labs::Section::named(arg) {
                Some(section) => Route::LabsSection(section),
                None => Route::Labs,
            },
            "bookmarks" => Route::Bookmarks,
            "media" => {
                let (post, index) = arg.split_once(':').unwrap_or((arg, "0"));
                Route::Media {
                    post: post.parse().unwrap_or(0),
                    index: index.parse().unwrap_or(0),
                }
            }
            "edit-profile" => Route::EditProfile,
            "search" => Route::Search(arg.to_string().into()),
            "room" => Route::Room(n),
            "ask" => Route::Ask(n),
            "send" => Route::Send,
            _ => return None,
        })
    }
}

/// A navigator route drawing `view`.
fn page(view: AnyView, name: String, transition: Option<PageTransition>) -> navigator::Route {
    let route = navigator::Route::new(move |_, _, _| view.clone().into_any_element()).name(name);
    match transition {
        Some(transition) => route.page_transition(transition),
        None => route,
    }
}

/// The root page of `place`'s stack.
pub fn root(place: Place, app: &Entity<Paraphrase>, cx: &mut App) -> navigator::Route {
    let a = app.clone();
    let view: AnyView = match place {
        Place::Home => cx.new(|cx| home::Home::new(a, cx)).into(),
        Place::Explore => cx.new(|cx| explore::Explore::new(a, cx)).into(),
        Place::Prism => cx.new(|cx| prism::Prism::new(a, cx)).into(),
        Place::Spaces => cx.new(|cx| spaces::Spaces::new(a, cx)).into(),
        Place::Notifications => cx.new(|cx| notifications::Notifications::new(a, cx)).into(),
        Place::Messages => cx.new(|cx| messages::Messages::new(a, cx)).into(),
        Place::Bookmarks => cx.new(|cx| bookmarks::Bookmarks::new(a, cx)).into(),
        Place::Money => cx.new(|cx| money::Money::new(a, cx)).into(),
        // The viewer is user 0 (data.rs).
        Place::Profile => cx.new(|cx| profile::Profile::new(a, 0, cx)).into(),
        Place::Settings => cx.new(|cx| settings::Settings::new(a, cx)).into(),
        Place::Labs => cx.new(|cx| labs::Labs::new(a, cx)).into(),
    };
    page(view, format!("{place:?}"), None)
}

/// The shown place's navigator.
fn navigator(app: &Entity<Paraphrase>, cx: &App) -> Option<Entity<navigator::Navigator>> {
    let state = app.read(cx);
    state
        .stacks
        .read(cx)
        .navigators()
        .get(state.place as usize)
        .cloned()
}

/// The window stack's root page: the shell. It tracks the app's focus, so a page pushed over the window takes focus
/// from it and gives it back on pop (a navigator moves only focus held inside it).
pub fn window_root(app: &Entity<Paraphrase>, focus: &FocusHandle) -> navigator::Route {
    let (app, focus) = (app.clone(), focus.clone());
    navigator::Route::new(move |route, window, cx| {
        let covered = route.secondary_animation.value > 0.;
        div()
            .size_full()
            .track_focus(&focus)
            .child(columns(&app, covered, window, cx))
            .into_any_element()
    })
    .name("Shell")
}

/// Pushes `route` where it shows: the shown place's stack, or the window's.
pub fn push(app: &Entity<Paraphrase>, route: Route, window: &mut Window, cx: &mut App) {
    let (layer, transition) = route.presentation();
    let stack = match layer {
        Layer::Place => navigator(app, cx),
        Layer::Window => Some(app.read(cx).window_stack.clone()),
    };
    let Some(navigator) = stack else {
        return;
    };
    let view = route.view(app, cx);
    app.update(cx, |app, _| app.mark_pushed(view.entity_id()));
    let route = page(view, format!("{route:?}"), transition);
    navigator.update(cx, |navigator, cx| {
        // Nothing waits for a result.
        drop(navigator.push::<()>(route, window, cx));
    });
}

/// Pops the top page (a page's back button, the media viewer's close): a page over the window first, else the shown
/// place's.
pub fn back(app: &Entity<Paraphrase>, window: &mut Window, cx: &mut App) {
    let over = app.read(cx).window_stack.clone();
    let stack = match over.read(cx).can_pop() {
        true => Some(over),
        false => navigator(app, cx),
    };
    if let Some(navigator) = stack {
        navigator.update(cx, |navigator, cx| navigator.maybe_pop(window, cx));
    }
}

/// Goes to `place`: its tab where the navigation shows one, else its page pushed on the shown stack (a phone's
/// drawer items).
pub fn open(app: &Entity<Paraphrase>, place: Place, window: &mut Window, cx: &mut App) {
    let on_bar = PLACES[place as usize].phone_tab.is_some() || !compact(window);
    let me = app.read(cx).store.me;
    match (on_bar, Route::of_place(place, me)) {
        (false, Some(route)) => push(app, route, window, cx),
        (true, _) | (false, None) => {
            app.update(cx, |app, cx| app.select(place, window, cx));
        }
    }
}

/// Whether the window is phone-sized: a bottom tab bar, each screen with its own top bar.
pub fn compact(window: &Window) -> bool {
    // ShellNavigation is non-exhaustive: anything but the tab bar is a side bar here.
    ShellNavigation::for_class(SizeClass::of_window(window)) == ShellNavigation::TabBar
}

/// A side bar's form: icons only, or icons and labels like X on the web.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Side {
    Icons,
    Labels,
}

impl Side {
    /// The side bar's width: X's 275 with labels, 88 with icons only.
    fn width(self) -> f32 {
        match self {
            Side::Labels => 275.,
            Side::Icons => 88.,
        }
    }
}

/// A wide frame, X web's breakpoints: (least window width, side bar, right column's width if shown). The last row the
/// width reaches wins; each row's columns fit its least width (88 + 600 + 30 + 290 = 1008, 88 + 600 + 30 + 350 = 1068,
/// 275 + 600 + 30 + 350 = 1255). To change where columns appear: a number.
const FRAMES: [(f32, Side, Option<f32>); 4] = [
    (0., Side::Icons, None),
    (1020., Side::Icons, Some(290.)),
    (1100., Side::Icons, Some(350.)),
    (1265., Side::Labels, Some(350.)),
];

/// X web's centre column width.
const CENTRE: f32 = 600.;
/// The gap between the centre column and the right column (X's 30).
const GAP: f32 = 30.;
/// Places whose page takes the right column's room too, as X's web app does (Messages: the list beside the chat).
/// To widen another place: a row.
const SPANS_ASIDE: [Place; 1] = [Place::Messages];

/// The window's content: its page stack, the shell at the root (`window_root`) and media over it.
pub fn shell(app: &Entity<Paraphrase>, cx: &App) -> AnyElement {
    app.read(cx).window_stack.clone().into_any_element()
}

/// The shell: the side bar or tab bar around the shown place's page stack. `covered`: a page over the window is on it, or
/// on its way.
fn columns(
    app: &Entity<Paraphrase>,
    covered: bool,
    window: &mut Window,
    cx: &mut App,
) -> AnyElement {
    let content = navigator(app, cx).map(|n| n.into_any_element());
    match compact(window) {
        true => phone(app, content, covered, window, cx),
        // The shell spans the window, so the window's width is the available width (SizeClassLayout only sizes
        // its width, leaving a full-height shell no height).
        false => {
            let width = f32::from(window.viewport_size().width);
            let (_, side, aside) = FRAMES
                .iter()
                .rev()
                .find(|(min, _, _)| width >= *min)
                .copied()
                .unwrap_or(FRAMES[0]);
            wide(app, content, side, aside, window, cx)
        }
    }
}

/// How many new things `place` holds: its badge on the tab bar and side bar. To badge another place: an arm.
fn unread(place: Place, state: &Paraphrase) -> usize {
    match place {
        Place::Notifications => state.unread_notifications(),
        Place::Messages => state.unread_messages(),
        Place::Home
        | Place::Explore
        | Place::Prism
        | Place::Spaces
        | Place::Bookmarks
        | Place::Money
        | Place::Profile
        | Place::Settings
        | Place::Labs => 0,
    }
}

/// A tab's badge: X caps a count at 20+, and shows none for 0.
fn badge(unread: usize) -> Option<SharedString> {
    match unread {
        0 => None,
        1..=20 => Some(unread.to_string().into()),
        _ => Some("20+".into()),
    }
}

/// Paraphrase's own tab bar: X's, icons only and no pill, with a hairline on top. It leaves as Home scrolls forward.
fn tab_bar(app: &Entity<Paraphrase>, window: &mut Window, cx: &mut App) -> TabBar {
    let palette = Palette::of(cx);
    // The bar paints into the window's bottom corners, so it rounds them as a client-decorated window's frame does.
    let corners = parallax::widgets::window_corner_radii(window, cx);
    let state = app.read(cx);
    let tabs: Vec<&PlaceRow> = PLACES.iter().filter(|r| r.phone_tab.is_some()).collect();
    let items = tabs.iter().map(|r| {
        let on = r.place == state.place;
        let unread = unread(r.place, state);
        let item = TabBarItem::new(r.label).icon(
            icon(r.icon)
                .size(px(26.))
                .stroke(if on { 2.6 } else { 1.8 })
                .color(palette.text),
        );
        match badge(unread) {
            None => item,
            Some(badge) => item.badge(badge).badge_label(format!("{unread} unread")),
        }
    });
    let places: Vec<Place> = tabs.iter().map(|r| r.place).collect();
    let app = app.clone();
    TabBar::new("tabs")
        .accessibility_label("Places")
        .items(items)
        .selected(tabs.iter().position(|r| r.place == state.place))
        .hide_on_scroll(&state.home_scroll)
        .part(TabBarPart::Label, |s| s.hidden())
        .part(TabBarPart::Indicator, |s| s.invisible())
        // X's badges wear the accent.
        .part(TabBarPart::Badge, |s| {
            s.bg(palette.accent).text_color(palette.on_accent)
        })
        .part(TabBarPart::Root, move |s| {
            s.bg(palette.ground)
                .border_t_1()
                .border_color(palette.hairline)
                .rounded_bl(corners.bottom_left)
                .rounded_br(corners.bottom_right)
        })
        .on_select(move |ix, window, cx| {
            let place = places[ix];
            app.update(cx, |app, cx| app.select(place, window, cx));
        })
}

/// The glass bar's size against Home's scroll, as iOS does it: small after a scroll forward, whole after one back.
#[derive(Default)]
struct Glass {
    /// Where Home was when the bar last followed it.
    at: Pixels,
    minimized: bool,
}

impl Glass {
    /// Home has scrolled to `offset`. Less than 8 px is a resting finger.
    fn follow(&mut self, offset: Pixels) -> bool {
        if (offset - self.at).abs() > px(8.) || offset <= px(0.) {
            self.minimized = offset > self.at && offset > px(0.);
            self.at = offset;
        }
        self.minimized
    }
}

/// The OS's own tab bar: Apple's glass, Material's navigation bar. `floats`: the page scrolls on beneath it, so it
/// shrinks as Home scrolls forward (iOS; Material's stays).
fn os_tab_bar(
    app: &Entity<Paraphrase>,
    floats: bool,
    covered: bool,
    window: &mut Window,
    cx: &mut App,
) -> AnyElement {
    let offset = -app.read(cx).home_scroll.offset().y;
    let glass = window.use_keyed_state("glass", cx, |_, _| Glass::default());
    let minimized = glass.update(cx, |glass, _| glass.follow(offset)) && floats;
    let state = app.read(cx);
    let items = PLACES.iter().filter_map(|r| {
        Some(chrome::BarItem {
            id: r.name.into(),
            title: r.label.into(),
            icon: Some(chrome::Icon {
                symbol: r.phone_tab?.into(),
                path: icon_path(r.icon),
            }),
            badge: badge(unread(r.place, state)),
            enabled: true,
        })
    });
    let props = chrome::TabBar::new(items.collect::<Vec<_>>(), PLACES[state.place as usize].name)
        .tint(Palette::of(cx).accent)
        .minimized(minimized)
        .bottom_inset(f64::from(window.insets().safe_area.bottom));
    let app = app.clone();
    Inlay::new("tabs", props)
        .label("Places")
        // The bar is over GPUI's content, which a page coming over the window has to cover.
        .when(covered, |bar| bar.layer(InlayLayer::Under))
        // The selected tab again goes to its place's root page, and makes a small bar whole.
        .on_event(move |event, window, cx| {
            let (chrome::TabBarEvent::Selected(name) | chrome::TabBarEvent::Reselected(name)) =
                event;
            glass.update(cx, |glass, _| glass.minimized = false);
            if let Some(row) = PLACES.iter().find(|r| r.name == name.as_ref()) {
                app.update(cx, |app, cx| app.select(row.place, window, cx));
            }
        })
        .map(|bar| match minimized {
            true => bar.ml(px(16.)),
            false => bar.w_full(),
        })
        .into_any_element()
}

/// Phone: the page over a bottom tab bar, a compose button, the account drawer from the edge.
fn phone(
    app: &Entity<Paraphrase>,
    content: Option<AnyElement>,
    covered: bool,
    window: &mut Window,
    cx: &mut App,
) -> AnyElement {
    let palette = Palette::of(cx);
    let shown = app.read(cx).place;
    let at_root = navigator(app, cx).is_none_or(|n| !n.read(cx).can_pop());
    // Glass has the feed beneath it, whose last row leaves room for it; every other page ends above the bar.
    let floats = cfg!(target_os = "ios") && at_root && shown == Place::Home;
    let bar = match cfg!(any(target_os = "ios", target_os = "android")) {
        true => os_tab_bar(app, floats, covered, window, cx),
        false => tab_bar(app, window, cx).into_any_element(),
    };
    // X's compose button floats over the feeds' roots only; a pushed page has its own actions.
    let fab = (at_root && matches!(shown, Place::Home | Place::Explore)).then(|| {
        let app = app.clone();
        div()
            .id("compose")
            .role(Role::Button)
            .aria_label("Post")
            .absolute()
            .right(px(16.))
            .bottom(relative(1.))
            .mb(px(16.))
            .size(px(56.))
            .rounded_full()
            .bg(palette.accent)
            .shadow_lg()
            .flex()
            .items_center()
            .justify_center()
            .cursor_pointer()
            .child(
                icon("plus")
                    .size(px(26.))
                    .stroke(2.4)
                    .color(palette.on_accent),
            )
            .on_click(move |_, window, cx| compose::open(&app, window, cx))
    });
    let drawer_app = app.clone();
    parallax::widgets::Scaffold::new("phone")
        .fixed()
        .drawer(move |_, window, cx| account(&drawer_app, window, cx))
        .drawer_width(px(300.))
        .bottom_bar(
            div()
                .map(|bar| match floats {
                    true => bar.absolute().bottom_0().left_0().right_0(),
                    false => bar.relative().flex_none(),
                })
                .child(bar)
                .children(fab),
        )
        .child(
            div()
                .relative()
                .flex_1()
                .min_h_0()
                .bg(palette.ground)
                .children(content),
        )
        .into_any_element()
}

/// Tablet and desktop: the side bar, the page in a centre column between hairlines, and the right column.
fn wide(
    app: &Entity<Paraphrase>,
    content: Option<AnyElement>,
    side: Side,
    aside: Option<f32>,
    window: &mut Window,
    cx: &mut App,
) -> AnyElement {
    let palette = Palette::of(cx);
    let spans = SPANS_ASIDE.contains(&app.read(cx).place);
    // X's columns: the centre is 600 (narrower only when the window is), or takes the right column's room too.
    let centre_width = match (aside, spans) {
        (Some(aside), true) => CENTRE + GAP + aside,
        (Some(_), false) | (None, _) => CENTRE,
    };
    let centre = div()
        .flex()
        .flex_col()
        .h_full()
        .flex_1()
        .min_w_0()
        .max_w(px(centre_width))
        .border_l_1()
        .border_r_1()
        .border_color(palette.hairline)
        .children(content);
    let aside = aside.filter(|_| !spans);
    // The group (side bar, centre, right column) at its own width in the middle of the window, so what is left over
    // splits evenly on both sides, as X web lays it out.
    let row = div()
        .flex_1()
        .min_h_0()
        .flex()
        .flex_row()
        .justify_center()
        .child(sidebar(app, side, window, cx))
        .child(centre)
        .children(aside.map(|width| {
            div()
                .w(px(GAP + width))
                .flex_none()
                .h_full()
                .pl(px(GAP))
                .child(crate::aside::aside(app, window, cx))
        }));
    let scaffold = parallax::widgets::Scaffold::new("wide").fixed();
    // The app's menus (commands.rs) where the OS has no menu bar for them (Linux): in the window's own title bar
    // when the Scaffold draws one (GNOME: at the start, as a header bar holds them), else as a row over the columns.
    // On macOS and Windows they are the OS's own and AppMenuBar draws nothing; a browser page has its browser's.
    #[cfg(not(target_family = "wasm"))]
    let (scaffold, row) = match parallax::widgets::WindowChrome::Native.draws_bar(window) {
        true => (
            scaffold.title_bar_child(parallax_system::AppMenuBar::new()),
            row,
        ),
        false => (
            scaffold,
            div()
                .flex_1()
                .min_h_0()
                .flex()
                .flex_col()
                .child(parallax_system::AppMenuBar::new())
                .child(row),
        ),
    };
    scaffold.child(row).into_any_element()
}

/// X web's side bar: the mark, the places, the Post button, the account chip.
fn sidebar(app: &Entity<Paraphrase>, side: Side, _: &mut Window, cx: &mut App) -> AnyElement {
    let palette = Palette::of(cx);
    let state = app.read(cx);
    let (shown, me) = (state.place, state.store.user(state.store.me));
    let labels = side == Side::Labels;
    let items = PLACES.iter().map(|r| {
        let on = r.place == shown;
        let place = r.place;
        let app = app.clone();
        div()
            .id(r.name)
            .role(Role::Tab)
            .aria_label(r.label)
            .aria_selected(on)
            .flex()
            .items_center()
            .gap(px(20.))
            .p(px(12.))
            .rounded_full()
            .cursor_pointer()
            .hover(|s| s.bg(palette.raised_hover))
            .child(
                Badge::new(
                    ("badge", place as usize),
                    BadgeContent::Count(unread(place, state)),
                    div().id(("glyph", place as usize)).child(
                        icon(r.icon)
                            .size(px(26.))
                            .stroke(if on { 2.6 } else { 1.8 })
                            .color(palette.text),
                    ),
                )
                .max(20)
                .part(BadgePart::Badge, |s| s.bg(palette.accent))
                .part(BadgePart::Label, |s| s.text_color(palette.on_accent))
                .accessibility_label(format!("{} unread", unread(place, state))),
            )
            .when(labels, |item| {
                item.pr(px(16.))
                    .child(Text::body(r.label).text_size(px(20.)).font_weight(if on {
                        FontWeight::BOLD
                    } else {
                        FontWeight::NORMAL
                    }))
            })
            .on_click(move |_, window, cx| app.update(cx, |app, cx| app.select(place, window, cx)))
    });
    let post = {
        let app = app.clone();
        div()
            .id("post")
            .role(Role::Button)
            .aria_label("Post")
            .flex_none()
            .mt(px(16.))
            .h(px(52.))
            .rounded_full()
            .bg(palette.accent)
            .flex()
            .items_center()
            .justify_center()
            .cursor_pointer()
            .hover(|s| s.opacity(0.9))
            .map(|b| match labels {
                true => b.w(px(234.)).child(
                    Text::body("Post")
                        .text_size(px(17.))
                        .font_weight(FontWeight::BOLD)
                        .text_color(palette.on_accent),
                ),
                false => b.w(px(52.)).child(
                    icon("plus")
                        .size(px(24.))
                        .stroke(2.4)
                        .color(palette.on_accent),
                ),
            })
            .on_click(move |_, window, cx| compose::open(&app, window, cx))
    };
    let chip = div()
        .id("account")
        .flex()
        .items_center()
        .gap(px(12.))
        .p(px(12.))
        .rounded_full()
        .hover(|s| s.bg(palette.raised_hover))
        .child(
            Avatar::new()
                .src(me.avatar.image.clone())
                .size(AvatarSize::Custom(px(40.)))
                .accessibility_label(me.name),
        )
        .when(labels, |chip| {
            chip.child(
                div()
                    .flex_1()
                    .min_w_0()
                    .flex()
                    .flex_col()
                    .child(Text::body(me.name).font_weight(FontWeight::BOLD).truncate())
                    .child(Text::muted(format!("@{}", me.handle)).truncate()),
            )
            .child(icon("ellipsis").size(px(18.)).color(palette.text))
        });
    // X's side bar: everything at the start of its column (hover pills hug their labels), centred when icons only.
    // Its rows keep their size; a window too short for them scrolls the bar, as X's does.
    div()
        .id("sidebar")
        .w(px(side.width()))
        .flex_none()
        .h_full()
        .overflow_y_scroll()
        .px(px(if labels { 12. } else { 8. }))
        .flex()
        .flex_col()
        .map(|c| match labels {
            true => c.items_start(),
            false => c.items_center(),
        })
        .child(
            div()
                .p(px(12.))
                .child(crate::screens::mark(&app.read(cx).store, px(30.), cx)),
        )
        .child(
            div()
                .id("places")
                .role(Role::TabList)
                .aria_label("Places")
                .flex()
                .flex_col()
                .map(|c| match labels {
                    true => c.items_start(),
                    false => c.items_center(),
                })
                .gap(px(2.))
                .children(items),
        )
        .child(post)
        .child(div().flex_1())
        .child(div().when(labels, |c| c.w_full()).pb(px(12.)).child(chip))
        .into_any_element()
}

/// Opens the account drawer (the avatar on a phone's home bar).
pub fn open_drawer(app: &Entity<Paraphrase>, window: &mut Window, cx: &mut App) {
    let app = app.clone();
    let opened = Modals::open(window, cx, move |dialog, window, _| {
        let app = app.clone();
        let safe = window.insets().safe_area;
        // As the Scaffold's own drawer (the leading-edge swipe): edge to edge, no close button.
        dialog
            .sheet(Placement::Left)
            .size(px(300.))
            .close_button(false)
            .part(DialogPart::Surface, move |s| {
                s.pl(safe.left).pr(safe.right).pb_0()
            })
            .accessibility_id("account-drawer")
            .content(move |_, window, cx| account(&app, window, cx))
    });
    if let Err(error) = opened {
        log::error!("paraphrase: cannot open the account drawer: {error}");
    }
}

/// The account drawer's destinations in X's order: (label, icon, where it goes; `None` is Paraphrase Pro's sheet).
/// To add one: a row.
const ACCOUNT: [(&str, &str, Option<Place>); 7] = [
    ("Profile", "user", Some(Place::Profile)),
    ("Paraphrase Pro", "badge-check", None),
    ("Bookmarks", "bookmark", Some(Place::Bookmarks)),
    ("Money", "wallet", Some(Place::Money)),
    ("Spaces", "audio-lines", Some(Place::Spaces)),
    ("Labs", "flask-conical", Some(Place::Labs)),
    ("Settings and support", "settings", Some(Place::Settings)),
];

/// What Paraphrase Pro adds: (icon, line). To add a perk: a row.
const PRO: [(&str, &str); 4] = [
    ("pencil", "Edit a post for an hour after posting"),
    ("badge-check", "The accent check beside your name"),
    ("video", "Videos up to three hours"),
    ("sparkles", "Longer answers from Prism"),
];

/// The account drawer (X's side drawer): who is signed in and their counts, the places a phone's tab bar has no room
/// for, and the appearance toggle at the bottom.
fn account(app: &Entity<Paraphrase>, window: &mut Window, cx: &mut App) -> AnyElement {
    let palette = Palette::of(cx);
    // The sheet's height less its top padding: the appearance toggle sits at the bottom, as X's.
    let insets = window.insets().safe_area;
    let height = window.viewport_size().height
        - insets.top
        - insets.bottom
        - cx.theme().size.overlay_padding;
    let store = app.read(cx).store.clone();
    let me = store.user(store.me);
    let count = |n: u32, label: &str| {
        div()
            .flex()
            .gap(px(4.))
            .child(Text::body(crate::data::count(n)).font_weight(FontWeight::BOLD))
            .child(Text::muted(label.to_string()))
    };
    let header = div()
        .px(px(24.))
        .pb(px(12.))
        .flex()
        .flex_col()
        .gap(px(12.))
        .child(
            div()
                .flex()
                .items_start()
                .justify_between()
                .child(
                    Avatar::new()
                        .src(me.avatar.image.clone())
                        .size(AvatarSize::Custom(px(40.)))
                        .accessibility_label(me.name),
                )
                .child(
                    div()
                        .id("accounts")
                        .role(Role::Button)
                        .aria_label("Add an account")
                        .size(px(32.))
                        .rounded_full()
                        .border_1()
                        .border_color(palette.hairline)
                        .flex()
                        .items_center()
                        .justify_center()
                        .child(icon("plus").size(px(16.)).color(palette.text)),
                ),
        )
        .child(
            div()
                .flex()
                .flex_col()
                .child(
                    Text::body(me.name)
                        .text_size(px(17.))
                        .font_weight(FontWeight::BOLD),
                )
                .child(Text::muted(format!("@{}", me.handle))),
        )
        .child(
            div()
                .flex()
                .gap(px(16.))
                .child(count(me.following, "Following"))
                .child(count(me.followers, "Followers")),
        );
    let places = {
        let app = app.clone();
        NavigationDrawer::new("account-places")
            .accessibility_label("Account")
            .items(ACCOUNT.iter().map(|(label, glyph, _)| {
                NavigationDrawerItem::new(*label)
                    .icon(icon(*glyph).size(px(24.)).color(palette.text))
            }))
            // X's rows: big bold labels, no pill.
            .part(NavigationDrawerPart::Root, |s| s.px(px(8.)))
            .part(NavigationDrawerPart::ItemLabel, |s| {
                s.text_size(px(20.))
                    .font_weight(FontWeight::BOLD)
                    .text_color(palette.text)
            })
            .part(NavigationDrawerPart::ItemIndicator, |s| s.invisible())
            .on_select(move |ix, window, cx| {
                Modals::close(window, cx).ok();
                match ACCOUNT[ix].2 {
                    Some(place) => open(&app, place, window, cx),
                    None => open_pro(window, cx),
                }
            })
    };
    let dark = cx.theme().appearance == Appearance::Dark;
    let toggle = {
        let app = app.clone();
        div()
            .id("appearance")
            .role(Role::Button)
            .aria_label(if dark {
                "Light appearance"
            } else {
                "Dark appearance"
            })
            .size(px(40.))
            .rounded_full()
            .flex()
            .items_center()
            .justify_center()
            .cursor_pointer()
            .hover(|s| s.bg(palette.raised_hover))
            .child(
                icon(if dark { "sun" } else { "moon" })
                    .size(px(22.))
                    .color(palette.text),
            )
            .on_click(move |_, window, cx| {
                app.update(cx, |app, cx| app.toggle_appearance(window, cx))
            })
    };
    div()
        .w_full()
        .min_h(height)
        .flex()
        .flex_col()
        .text_color(palette.text)
        .child(header)
        .child(places)
        .child(div().flex_1())
        .child(
            div()
                .px(px(16.))
                .py(px(12.))
                .border_t_1()
                .border_color(palette.hairline)
                .child(toggle),
        )
        .into_any_element()
}

/// Paraphrase Pro's sheet: what it adds (this demo has nothing to buy).
pub fn open_pro(window: &mut Window, cx: &mut App) {
    let opened = Modals::open(window, cx, |dialog, _, _| {
        dialog
            .title("Paraphrase Pro")
            .description("Everything on the house in this demo.")
            .accessibility_id("pro")
            .content(|_, _, cx| {
                let palette = Palette::of(cx);
                div()
                    .flex()
                    .flex_col()
                    .gap(px(14.))
                    .children(PRO.iter().map(|(glyph, line)| {
                        div()
                            .flex()
                            .items_center()
                            .gap(px(12.))
                            .child(icon(*glyph).size(px(20.)).color(palette.accent))
                            .child(Text::body(*line))
                    }))
            })
    });
    if let Err(error) = opened {
        log::error!("paraphrase: cannot open Paraphrase Pro: {error}");
    }
}
