//! The app-wide state: one `Paraphrase` entity holding the fake world, where the person is (the place and its page
//! stacks), what they reacted to and follow, and the theme choice. Screens hold an `Entity<Paraphrase>`, read it with
//! `app.read(cx)` and change it through the methods here; every screen observes it, so a like in the feed shows on
//! the detail page too.

use std::collections::HashSet;
use std::rc::Rc;

use std::sync::Arc;

use parallax::gpui::{
    App, AppContext as _, Context, Entity, EntityId, FocusHandle, Hsla, Image, ScrollHandle,
    SharedString, Styled as _, Subscription, Window, px,
};
use parallax::motion::navigator::Navigator;
use parallax::platform::behaviour::Behaviour;
use parallax::widgets::jiff::civil;
use parallax::widgets::{ActiveTheme as _, Appearance, TabStacks, Toast, Toasts};

use crate::art::Picture;
use crate::data::{ChatId, Counts, Media, Message, Poll, Post, PostId, Store, UserId};
use crate::nav::{self, PLACES, Place};
use crate::theme::{self, Mode, ThemeChoice};

/// A toggle a person sets on a post.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Reaction {
    Like,
    Repost,
    Bookmark,
}

/// The person's own profile, as Edit profile saves it. A picture left `None` keeps the one there.
pub struct ProfileEdit {
    pub name: String,
    pub bio: String,
    pub location: String,
    pub website: String,
    pub birthday: Option<civil::Date>,
    pub avatar: Option<Arc<Image>>,
    pub banner: Option<Arc<Image>>,
}

/// A profile banner's width over its height (X's 1500 × 500).
const BANNER_ASPECT: f32 = 3.;

/// Settings that are not the theme (Settings › Notifications, Data usage).
#[derive(Default)]
pub struct Prefs {
    /// Media load at their smallest rendition and videos never autoplay.
    pub data_saver: bool,
    /// The notification kinds the person turned off, by name (settings' `NOTIFY` table).
    pub notify_off: HashSet<&'static str>,
}

/// Text the person typed, kept for the rest of the run: the world's text is `&'static str` (generated rows), and what
/// the person writes lives as long as the world, so it is leaked once rather than every row made an owned string.
pub fn keep(text: &str) -> &'static str {
    Box::leak(text.to_owned().into_boxed_str())
}

/// The smallest and largest app text scale (Settings' slider, View › Zoom).
pub const TEXT_SCALES: (f32, f32) = (0.8, 1.6);

pub struct Paraphrase {
    /// The world. Shared with renders by cheap clones; a change copies it only while a render still holds one
    /// (`Rc::make_mut`).
    pub store: Rc<Store>,
    /// The shown place; its page stack is `stacks`' navigator at `place as usize`.
    pub place: Place,
    /// One page stack per place (PLACES order).
    pub stacks: Entity<TabStacks>,
    /// The window's own page stack: the shell (side bar or tab bar around `stacks`) at its root, and the pages that
    /// cover the whole window (media) pushed over it (nav::push).
    pub window_stack: Entity<Navigator>,
    /// The app's keyboard home, tracked on the shell inside `window_stack`: focus held inside a navigator is what it
    /// moves to a page pushed over it and gives back on pop (motion's `may_move_focus`).
    pub focus: FocusHandle,
    /// The home feed's scroll: the phone's top bar and tab bar hide as it scrolls.
    pub home_scroll: ScrollHandle,
    pub theme: ThemeChoice,
    pub behaviour: Behaviour,
    reactions: HashSet<(PostId, Reaction)>,
    /// Views pushed as routes (nav::push): their headers show a back arrow; a place's root view never does.
    pushed: HashSet<EntityId>,
    following: HashSet<UserId>,
    /// Whether the person has looked at Notifications this run: then the tab's badge is empty.
    notifications_read: bool,
    pub prefs: Prefs,
    /// The post the keyboard's j / k last moved to in the home feed (an index into the shown feed).
    pub cursor: Option<usize>,
    /// The person's birthday (seeded as 1994-03-14): Edit profile and Settings › Your data both set it. Not in the
    /// Store: generated people have none.
    pub birthday: Option<civil::Date>,
    /// Keeps the theme following the OS while the mode is System.
    system: Option<Subscription>,
}

impl Paraphrase {
    /// The state, its theme set and one page stack per place, opened at `place`.
    pub fn new(
        choice: ThemeChoice,
        behaviour: Behaviour,
        place: Place,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let system = theme::apply(choice, behaviour, window, cx);
        let app = cx.entity();
        let stacks = cx.new(|cx| {
            let roots: Vec<_> = PLACES
                .iter()
                .map(|row| nav::root(row.place, &app, cx))
                .collect();
            TabStacks::new(roots, cx)
        });
        cx.observe(&stacks, |_, _, cx| cx.notify()).detach();
        let focus = cx.focus_handle();
        let window_stack = cx.new(|cx| Navigator::new([nav::window_root(&app, &focus)], cx));
        let mut state = Paraphrase {
            store: Rc::new(Store::new()),
            place: Place::Home,
            stacks,
            window_stack,
            focus,
            home_scroll: ScrollHandle::new(),
            theme: choice,
            behaviour,
            reactions: HashSet::new(),
            pushed: HashSet::new(),
            following: HashSet::new(),
            notifications_read: false,
            prefs: Prefs::default(),
            cursor: None,
            birthday: Some(civil::date(1994, 3, 14)),
            system,
        };
        state.select(place, window, cx);
        state
    }

    /// Shows `place`'s page stack (pops it to its root when it already shows, as a tab bar does).
    pub fn select(&mut self, place: Place, window: &mut Window, cx: &mut Context<Self>) {
        self.place = place;
        self.stacks
            .update(cx, |stacks, cx| stacks.select(place as usize, window, cx));
        cx.notify();
    }

    /// Whether the view `page` was pushed as a route (so its header has a back arrow).
    pub fn is_pushed(&self, page: EntityId) -> bool {
        self.pushed.contains(&page)
    }

    pub fn mark_pushed(&mut self, page: EntityId) {
        self.pushed.insert(page);
    }

    /// Whether the person set `reaction` on `post`.
    pub fn has(&self, post: PostId, reaction: Reaction) -> bool {
        self.reactions.contains(&(post, reaction))
    }

    pub fn toggle(&mut self, post: PostId, reaction: Reaction, cx: &mut Context<Self>) {
        if !self.reactions.remove(&(post, reaction)) {
            self.reactions.insert((post, reaction));
        }
        cx.notify();
    }

    /// A post's count for `reaction` with the person's own included.
    pub fn count(&self, post: PostId, reaction: Reaction) -> u32 {
        let counts = &self.store.post(post).counts;
        let base = match reaction {
            Reaction::Like => counts.likes,
            Reaction::Repost => counts.reposts,
            Reaction::Bookmark => counts.bookmarks,
        };
        base + u32::from(self.has(post, reaction))
    }

    /// Bookmarked posts, newest first.
    pub fn bookmarks(&self) -> Vec<PostId> {
        let mut ids: Vec<PostId> = self
            .reactions
            .iter()
            .filter(|(_, r)| *r == Reaction::Bookmark)
            .map(|(id, _)| *id)
            .collect();
        ids.sort_by_key(|id| self.store.post(*id).minutes);
        ids
    }

    pub fn follows(&self, user: UserId) -> bool {
        self.following.contains(&user)
    }

    pub fn toggle_follow(&mut self, user: UserId, cx: &mut Context<Self>) {
        if !self.following.remove(&user) {
            self.following.insert(user);
        }
        cx.notify();
    }

    /// Draws the app in `choice` from now on.
    pub fn set_theme(&mut self, choice: ThemeChoice, window: &mut Window, cx: &mut Context<Self>) {
        self.theme = choice;
        self.system = theme::apply(choice, self.behaviour, window, cx);
        cx.notify();
    }

    /// Light if the app shows dark, dark if light (the drawer's toggle, View › Toggle Appearance).
    pub fn toggle_appearance(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let mode = match cx.theme().appearance {
            Appearance::Dark => Mode::Light,
            Appearance::Light => Mode::Dark,
        };
        self.set_theme(ThemeChoice { mode, ..self.theme }, window, cx);
    }

    /// Scales every text role by `scale` (clamped to `TEXT_SCALES`), on top of the OS's text size.
    pub fn set_text_scale(&mut self, scale: f32, window: &mut Window, cx: &mut Context<Self>) {
        let text_scale = scale.clamp(TEXT_SCALES.0, TEXT_SCALES.1);
        self.set_theme(
            ThemeChoice {
                text_scale,
                ..self.theme
            },
            window,
            cx,
        );
    }

    /// Paints the accent in `accent` (`None`: the look's own).
    pub fn set_accent(
        &mut self,
        accent: Option<Hsla>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.set_theme(
            ThemeChoice {
                accent,
                ..self.theme
            },
            window,
            cx,
        );
    }

    /// Publishes the person's post at the top of Home (For you and Following); its id.
    pub fn post_new(
        &mut self,
        text: &str,
        media: Vec<Media>,
        poll: Option<Poll>,
        cx: &mut Context<Self>,
    ) -> PostId {
        let id = self.add_post(text, media, poll, None);
        let store = Rc::make_mut(&mut self.store);
        store.for_you.insert(0, id);
        store.following.insert(0, id);
        cx.notify();
        id
    }

    /// Publishes the person's reply to `to`, last in its thread; its id.
    pub fn reply(&mut self, to: PostId, text: &str, cx: &mut Context<Self>) -> PostId {
        let id = self.add_post(text, Vec::new(), None, Some(to));
        let parent = &mut Rc::make_mut(&mut self.store).posts[to];
        parent.replies.push(id);
        parent.counts.replies += 1;
        cx.notify();
        id
    }

    /// A post by the person, now, in the world's list (not yet in a feed or thread).
    fn add_post(
        &mut self,
        text: &str,
        media: Vec<Media>,
        poll: Option<Poll>,
        reply_to: Option<PostId>,
    ) -> PostId {
        let store = Rc::make_mut(&mut self.store);
        let id = store.posts.len();
        store.posts.push(Post {
            id,
            author: store.me,
            text: keep(text),
            minutes: 0,
            counts: Counts {
                replies: 0,
                reposts: 0,
                likes: 0,
                views: 0,
                bookmarks: 0,
            },
            media,
            quote: None,
            poll,
            link: None,
            reply_to,
            replies: Vec::new(),
        });
        id
    }

    /// The Notifications tab's badge: what came in recently, until the person looks.
    pub fn unread_notifications(&self) -> usize {
        match self.notifications_read {
            true => 0,
            false => self.store.unread_notifications(),
        }
    }

    /// The person looked at Notifications: the badge empties.
    pub fn mark_notifications_read(&mut self, cx: &mut Context<Self>) {
        self.notifications_read = true;
        cx.notify();
    }

    /// The Messages tab's badge: conversations with something unread.
    pub fn unread_messages(&self) -> usize {
        self.store.chats.iter().filter(|chat| chat.unread).count()
    }

    /// The person opened `chat`: it is read.
    pub fn mark_chat_read(&mut self, chat: ChatId, cx: &mut Context<Self>) {
        Rc::make_mut(&mut self.store).chats[chat].unread = false;
        cx.notify();
    }

    /// Sends `text` in `chat` as the person, now (the chat is read).
    pub fn send_message(&mut self, chat: ChatId, text: &str, cx: &mut Context<Self>) {
        let chat = &mut Rc::make_mut(&mut self.store).chats[chat];
        chat.messages.push(Message {
            mine: true,
            text: keep(text),
            minutes: 0,
        });
        chat.unread = false;
        cx.notify();
    }

    /// The other side's message arriving in `chat`; the open chat marks itself read, so this leaves `unread` alone.
    pub fn receive_message(&mut self, chat: ChatId, text: &str, cx: &mut Context<Self>) {
        Rc::make_mut(&mut self.store).chats[chat]
            .messages
            .push(Message {
                mine: false,
                text: keep(text),
                minutes: 0,
            });
        cx.notify();
    }

    /// Saves the person's profile.
    pub fn update_profile(&mut self, edit: ProfileEdit, cx: &mut Context<Self>) {
        let store = Rc::make_mut(&mut self.store);
        let me = &mut store.users[store.me];
        me.name = keep(&edit.name);
        me.bio = keep(&edit.bio);
        me.location = keep(&edit.location);
        me.website = keep(&edit.website);
        if let Some(image) = edit.avatar {
            me.avatar = Picture::upload(image, 1.);
        }
        if let Some(image) = edit.banner {
            me.banner = Picture::upload(image, BANNER_ASPECT);
        }
        self.birthday = edit.birthday;
        cx.notify();
    }
}

/// Shows a short toast ("Posted", "Copied to clipboard") at the window's toast place. Its text is its id, so the
/// same message again (following two people in a row) refreshes the one showing instead of stacking a twin.
pub fn toast(text: impl Into<SharedString>, window: &mut Window, cx: &mut App) {
    let text = text.into();
    show_toast(Toast::new(text.clone()).id(text), window, cx);
}

/// Shows `toast` at the window's toast place.
pub fn show_toast(toast: Toast, window: &mut Window, cx: &mut App) {
    let shown = place_toasts(window, cx).and_then(|()| Toasts::show(window, cx, toast));
    if let Err(error) = shown {
        log::error!("paraphrase: cannot show a toast: {error}");
    }
}

/// Puts the window's toasts at its toast place: on a phone above the tab bar rather than over it. The width picks
/// the frame, so lib.rs runs this again whenever the window resizes, moving a toast that is showing.
pub fn place_toasts(window: &mut Window, cx: &mut App) -> Result<(), parallax::widgets::Error> {
    let lift = match nav::compact(window) {
        true => cx.theme().size.nav.tab_bar_height,
        false => px(0.),
    };
    Toasts::configure(window, cx, |config| config.mb(lift))
}
