//! Profile, the person's own or someone else's, as X draws it: the banner under a collapsing header, the round
//! avatar overlapping it in a ring of the ground colour, name and check, handle and "Follows you", the bio, where
//! they are, their site and when they joined, the following and followers counts (a sheet of people), "Followed by"
//! faces, the buttons (Edit profile on your own; message, notifications, "…" and the Follow pill on others'), then
//! Posts / Replies / Highlights / Media / Likes under a sliding underline.
//!
//! The header is driven by the scroll offset (`scroll_value`): pulled down, the banner stretches and dims; scrolled
//! up, it shrinks to the top bar, the avatar shrinks and slides under it, and the bar's name and post count fade in.
//! The tab row sticks under the bar once it gets there.

use std::cell::Cell;
use std::rc::Rc;
use std::time::Duration;

use parallax::gpui::{
    AnyElement, App, AppContext as _, Context, ElementId, Entity, FontWeight, Hsla,
    InteractiveElement as _, IntoElement, ObjectFit, ParentElement as _, Render, Role,
    ScrollHandle, SharedString, StatefulInteractiveElement as _, Styled as _, StyledImage as _,
    Task, Window, canvas, div, img, prelude::FluentBuilder as _, px,
};
use parallax::icons::icon;
use parallax::widgets::generic::Tabs;
use parallax::widgets::{
    ActiveTheme as _, AutoGrid, Avatar, AvatarGroup, AvatarSize, Button, ButtonVariant,
    ControlSize, Dialog, DropdownMenu, MenuBuilder as _, MenuItem, Modals, ScrollView, Space, Text,
};
use parallax_style::layout_id::LayoutIdExt as _;
use parallax_style::scroll::scroll_value;

use crate::art::{self, Art, PHOTO_STYLES};
use crate::data::{Media, PostId, Store, UserId, count};
use crate::nav::{self, Route};
use crate::state::{Paraphrase, Reaction, toast};
use crate::theme::Palette;
use crate::{aside, post};

/// A profile's tab.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Tab {
    Posts,
    Replies,
    Highlights,
    Media,
    Likes,
}

/// The tabs: (tab, label). To add one: a variant, a row and its arm in `Profile::ids` (or `Profile::media`).
const TABS: [(Tab, &str); 5] = [
    (Tab::Posts, "Posts"),
    (Tab::Replies, "Replies"),
    (Tab::Highlights, "Highlights"),
    (Tab::Media, "Media"),
    (Tab::Likes, "Likes"),
];

/// X's top bar and tab row height.
const BAR: f32 = 53.;
/// The banner and avatar per frame: (phone, wider). The phone's banner is a third of the window's width (X's 3:1).
const AVATAR: [f32; 2] = [80., 134.];
const BANNER_WIDE: f32 = 200.;
/// The extra pictures a profile's Media tab shows after the ones from its posts.
const GALLERY: usize = 12;

pub struct Profile {
    pub app: Entity<Paraphrase>,
    pub user: UserId,
    tab: Tab,
    scroll: ScrollHandle,
    /// The head's height (avatar row to "Followed by"), measured as it paints: the tab row sticks under the bar once
    /// the scroll passes the banner and this.
    head: Rc<Cell<f32>>,
    /// Whether the person turned on this profile's post notifications (the bell).
    bell: bool,
    /// Refreshes so far: each brings the next posts to the top.
    refreshes: usize,
    /// The Media tab's pictures beyond the posts' own, made once.
    gallery: Vec<Art>,
}

impl Profile {
    pub fn new(app: Entity<Paraphrase>, user: UserId, cx: &mut Context<Self>) -> Self {
        cx.observe(&app, |_, _, cx| cx.notify()).detach();
        let gallery = (0..GALLERY)
            .map(|i| {
                let style = PHOTO_STYLES[(user + i) % PHOTO_STYLES.len()];
                Art::sized(style, (user * 97 + i * 13) as u64, 1., 240.)
            })
            .collect();
        Profile {
            app,
            user,
            tab: Tab::Posts,
            scroll: ScrollHandle::new(),
            head: Rc::new(Cell::new(0.)),
            bell: false,
            refreshes: 0,
            gallery,
        }
    }

    /// The shown tab's posts, newest first (Posts: the pinned one on top).
    fn ids(&self, store: &Store, app: &Paraphrase) -> Vec<PostId> {
        let user = self.user;
        let top_level = |id: &PostId| store.post(*id).author == user;
        let mut ids: Vec<PostId> = match self.tab {
            Tab::Posts => {
                let mut ids: Vec<PostId> =
                    store.for_you.iter().copied().filter(top_level).collect();
                let len = ids.len().max(1);
                ids.rotate_right((self.refreshes * 2) % len);
                if let Some(pin) = pinned(store, user) {
                    ids.retain(|id| *id != pin);
                    ids.insert(0, pin);
                }
                ids
            }
            Tab::Replies => store
                .posts
                .iter()
                .filter(|p| p.author == user && p.reply_to.is_some())
                .map(|p| p.id)
                .collect(),
            Tab::Highlights => {
                let mut ids: Vec<PostId> =
                    store.for_you.iter().copied().filter(top_level).collect();
                ids.sort_by_key(|id| std::cmp::Reverse(store.post(*id).counts.likes));
                ids.truncate(5);
                ids
            }
            // Your own likes, else a stable handful of others' posts.
            Tab::Likes => match user == store.me {
                true => store
                    .for_you
                    .iter()
                    .copied()
                    .filter(|id| app.has(*id, Reaction::Like))
                    .collect(),
                false => Vec::new(),
            },
            Tab::Media => Vec::new(),
        };
        if self.tab == Tab::Replies {
            ids.sort_by_key(|id| store.post(*id).minutes);
        }
        ids
    }

    /// The Media tab: the posts' media as square thumbnails (tap for the viewer), then the gallery.
    fn media(&self, store: &Store, cx: &mut Context<Self>) -> AnyElement {
        let palette = Palette::of(cx);
        let user = self.user;
        let from_posts = store
            .for_you
            .iter()
            .filter(|id| store.post(**id).author == user)
            .flat_map(|id| {
                store
                    .post(*id)
                    .media
                    .iter()
                    .enumerate()
                    .map(|(i, m)| (*id, i, m.clone()))
            });
        let mut cells: Vec<AnyElement> = from_posts
            .map(|(post, index, media)| {
                let app = self.app.clone();
                let (picture, glyph): (AnyElement, Option<&str>) = match media {
                    Media::Image(picture) => (cover(picture.image.clone()), None),
                    Media::Hdr(picture, _) => (cover(picture.image.clone()), Some("sun")),
                    Media::Video(clip) => (cover(clip.poster.image.clone()), Some("play")),
                    Media::Motion(m) => (art::motion(("profile-loop", post * 8 + index), m), None),
                };
                thumb(
                    ("profile-media", post * 8 + index),
                    picture,
                    glyph,
                    &palette,
                )
                .on_click(move |_, window, cx| {
                    nav::push(&app, Route::Media { post, index }, window, cx)
                })
                .into_any_element()
            })
            .collect();
        cells.extend(self.gallery.iter().enumerate().map(|(i, art)| {
            thumb(
                ("profile-gallery", i),
                cover(art.image.clone()),
                None,
                &palette,
            )
            .into_any_element()
        }));
        div()
            .p(px(2.))
            .child(
                AutoGrid::min_col("profile-media", px(120.))
                    .gap(Space::Inline)
                    .children(cells),
            )
            .into_any_element()
    }

    fn refresh(&mut self, cx: &mut Context<Self>) -> Task<()> {
        cx.spawn(async move |this, cx| {
            cx.background_executor()
                .timer(Duration::from_millis(1000))
                .await;
            this.update(cx, |profile, cx| {
                profile.refreshes += 1;
                cx.notify();
            })
            .ok();
        })
    }

    /// The tab row: the accent underline slides to the chosen tab (a shared layout id). `live` is false for the
    /// placeholder that keeps the row's place while its sticky copy shows.
    fn tabs(&self, live: bool, cx: &mut Context<Self>) -> AnyElement {
        let palette = Palette::of(cx);
        let tabs = TABS.iter().map(|(tab, label)| {
            let on = *tab == self.tab;
            let tab = *tab;
            div()
                .id(*label)
                .role(Role::Tab)
                .aria_selected(on)
                .flex_1()
                .min_w(px(56.))
                .h(px(BAR))
                .px(px(8.))
                .flex()
                .justify_center()
                .cursor_pointer()
                .hover(|s| s.bg(palette.raised))
                .child(
                    div()
                        .relative()
                        .flex()
                        .items_center()
                        .child(
                            Text::body(*label)
                                .font_weight(if on {
                                    FontWeight::BOLD
                                } else {
                                    FontWeight::MEDIUM
                                })
                                .text_color(if on { palette.text } else { palette.muted }),
                        )
                        .when(on && live, |t| {
                            t.child(
                                div()
                                    .absolute()
                                    .bottom_0()
                                    .left_0()
                                    .right_0()
                                    .h(px(4.))
                                    .rounded_full()
                                    .bg(palette.accent)
                                    .layout_id(("profile-underline", self.user)),
                            )
                        }),
                )
                .on_click(cx.listener(move |profile, _, _, cx| {
                    profile.tab = tab;
                    cx.notify();
                }))
        });
        div()
            .id(if live {
                "profile-tabs"
            } else {
                "profile-tabs-place"
            })
            .role(Role::TabList)
            .aria_label("Profile")
            .flex()
            .bg(palette.ground)
            .border_b_1()
            .border_color(palette.hairline)
            .when(!live, |row| row.invisible())
            .children(tabs)
            .into_any_element()
    }

    /// Edit profile on your own profile; message, notifications, "…" and Follow on someone else's.
    fn buttons(&self, window: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        let palette = Palette::of(cx);
        let store = self.app.read(cx).store.clone();
        let user = self.user;
        let person = store.user(user);
        let round = |id: &'static str, glyph: &'static str, label: SharedString| {
            Button::new(id)
                .variant(ButtonVariant::Ghost)
                .size(ControlSize::Small)
                .accessibility_label(label)
                .w(px(36.))
                .h(px(36.))
                .rounded_full()
                .border_1()
                .border_color(palette.hairline)
                .child(icon(glyph).size(px(18.)).color(palette.text))
        };
        let row = div().flex().items_center().gap(px(8.));
        if user == store.me {
            let app = self.app.clone();
            return row
                .child(
                    Button::new("edit-profile")
                        .variant(ButtonVariant::Ghost)
                        .size(ControlSize::Small)
                        .h(px(36.))
                        .px(px(16.))
                        .rounded_full()
                        .border_1()
                        .border_color(palette.hairline)
                        .child(Text::body("Edit profile").font_weight(FontWeight::BOLD))
                        .on_click(move |_, window, cx| {
                            nav::push(&app, Route::EditProfile, window, cx)
                        }),
                )
                .into_any_element();
        }
        let chat = store.chats.iter().find(|c| c.with == user).map(|c| c.id);
        let message = {
            let app = self.app.clone();
            round("profile-message", "mail", "Message".into()).on_click(move |_, window, cx| {
                match chat {
                    Some(id) => nav::push(&app, Route::Chat(id), window, cx),
                    None => toast("Messages from people you follow show up here", window, cx),
                }
            })
        };
        let handle = person.handle;
        let bell = round(
            "profile-bell",
            if self.bell { "bell-ring" } else { "bell-plus" },
            "Notifications".into(),
        )
        .on_click(cx.listener(move |profile, _, window, cx| {
            profile.bell = !profile.bell;
            let text = match profile.bell {
                true => format!("You'll be notified when @{handle} posts"),
                false => format!("Notifications from @{handle} are off"),
            };
            toast(text, window, cx);
            cx.notify();
        }));
        // The "…" menu: (label, danger, toast). To add an item: a row.
        const MORE: [(&str, bool, &str); 5] = [
            ("Share profile", false, "Link to profile copied"),
            ("Add to Lists", false, "Added to your list"),
            ("Mute", false, "Muted"),
            ("Block", true, "Blocked"),
            ("Report", true, "Thanks, we'll take a look"),
        ];
        let items = MORE.iter().map(|(label, danger, said)| {
            let said = *said;
            let item = MenuItem::new(*label).on_select(move |window, cx| toast(said, window, cx));
            match danger {
                true => item.danger(),
                false => item,
            }
        });
        let more = DropdownMenu::new("profile-more")
            .accessibility_label("More")
            .trigger(round("profile-more-button", "ellipsis", "More".into()))
            .items(items);
        row.child(more)
            .child(message)
            .child(bell)
            .child(aside::follow_button(
                &self.app,
                "profile-follow",
                user,
                window,
                cx,
            ))
            .into_any_element()
    }

    /// Avatar row, name, handle, bio, facts, counts and "Followed by".
    fn head(
        &self,
        avatar: f32,
        collapse: f32,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let palette = Palette::of(cx);
        let store = self.app.read(cx).store.clone();
        let person = store.user(self.user);
        // The avatar shrinks to 60 % as the banner collapses, toward the row's bottom edge.
        let size = scroll_value(&self.scroll, [0., collapse], [avatar, avatar * 0.6]);
        // The birthday is the person's own only (Edit profile, Settings); generated people have none.
        let born = match self.app.read(cx).birthday {
            Some(day) if self.user == store.me => format!("Born {}", day.strftime("%B %-d, %Y")),
            Some(_) | None => String::new(),
        };
        let facts = [
            ("map-pin", person.location.to_string(), false),
            ("link", person.website.to_string(), true),
            ("cake", born, false),
            ("calendar-days", format!("Joined {}", person.joined), false),
        ];
        let facts = facts
            .into_iter()
            .filter(|(_, text, _)| !text.is_empty())
            .map(|(glyph, text, link)| {
                div()
                    .flex()
                    .items_center()
                    .gap(px(4.))
                    .child(icon(glyph).size(px(16.)).color(palette.muted))
                    .child(match link {
                        true => Text::body(text)
                            .text_color(palette.accent)
                            .into_any_element(),
                        false => Text::muted(text).into_any_element(),
                    })
            });
        let counts = [
            (person.following, "Following", 2usize),
            (person.followers, "Followers", 1),
        ];
        let counts = counts.into_iter().map(|(n, label, tab)| {
            let app = self.app.clone();
            let user = self.user;
            div()
                .id(label)
                .role(Role::Button)
                .flex()
                .gap(px(4.))
                .cursor_pointer()
                .child(
                    Text::body(count(n))
                        .font_weight(FontWeight::BOLD)
                        .text_color(palette.text),
                )
                .child(Text::muted(label))
                .on_click(move |_, window, cx| people(&app, user, tab, window, cx))
        });
        let known = followed_by(&store, self.user);
        let followed_by = (self.user != store.me && !known.is_empty()).then(|| {
            let names: Vec<&str> = known
                .iter()
                .take(2)
                .map(|id| store.user(*id).name)
                .collect();
            let others = person.followers % 89 + 3;
            div()
                .mt(px(12.))
                .flex()
                .items_center()
                .gap(px(8.))
                .child(
                    AvatarGroup::new("followed-by")
                        .size(AvatarSize::Custom(px(20.)))
                        .limit(3)
                        .children(
                            known
                                .iter()
                                .map(|id| Avatar::new().src(store.user(*id).avatar.image.clone())),
                        ),
                )
                .child(
                    Text::caption(format!(
                        "Followed by {} and {others} others you follow",
                        names.join(", ")
                    ))
                    .flex_1()
                    .min_w_0(),
                )
        });
        let ring = palette.ground;
        div()
            .relative()
            .px(px(16.))
            .bg(palette.ground)
            .child(
                // Measures the head for the sticky tab row.
                canvas(
                    {
                        let head = self.head.clone();
                        move |bounds, _, _| head.set(f32::from(bounds.size.height))
                    },
                    |_, _, _, _| {},
                )
                .absolute()
                .inset_0(),
            )
            .child(
                div()
                    .relative()
                    .h(px(avatar / 2. + 12.))
                    .flex()
                    .justify_end()
                    .items_start()
                    .pt(px(12.))
                    .child(
                        div()
                            .absolute()
                            .left_0()
                            .bottom(px(4.))
                            .size(px(size))
                            .rounded_full()
                            .bg(ring)
                            .p(px(if avatar > 100. { 4. } else { 3. }))
                            .child(
                                Avatar::new()
                                    .src(person.avatar.image.clone())
                                    .size(AvatarSize::Custom(px(size - 8.)))
                                    .accessibility_label(person.name),
                            ),
                    )
                    .child(self.buttons(window, cx)),
            )
            .child(
                div()
                    .mt(px(8.))
                    .flex()
                    .items_center()
                    .gap(px(4.))
                    .child(
                        Text::body(person.name)
                            .text_size(px(20.))
                            .font_weight(FontWeight::EXTRA_BOLD)
                            .truncate(),
                    )
                    .children(post::badge(person.badge, cx)),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(6.))
                    .child(Text::muted(format!("@{}", person.handle)))
                    .when(person.follows_you && self.user != store.me, |c| {
                        c.child(
                            div()
                                .px(px(5.))
                                .py(px(1.))
                                .rounded(px(4.))
                                .bg(palette.raised_hover)
                                .child(Text::caption("Follows you").text_size(px(12.))),
                        )
                    }),
            )
            .child(div().mt(px(12.)).child(post::rich_text(
                &self.app,
                ("bio", self.user),
                person.bio,
                cx.theme().text.body,
                cx,
            )))
            .child(
                div()
                    .mt(px(12.))
                    .flex()
                    .flex_wrap()
                    .gap_x(px(12.))
                    .gap_y(px(4.))
                    .children(facts),
            )
            .child(div().mt(px(12.)).flex().gap(px(20.)).children(counts))
            .children(followed_by)
            .child(div().h(px(16.)))
            .into_any_element()
    }
}

/// A person's pinned post: their most liked.
fn pinned(store: &Store, user: UserId) -> Option<PostId> {
    store
        .for_you
        .iter()
        .copied()
        .filter(|id| store.post(*id).author == user)
        .max_by_key(|id| store.post(*id).counts.likes)
}

/// Up to three people the viewer follows who follow `user`: a stable pick from the user's id.
fn followed_by(store: &Store, user: UserId) -> Vec<UserId> {
    let others = store.users.len() - 1;
    (0..3)
        .map(|k| 1 + (user * 5 + k * 11) % others)
        .filter(|id| *id != user && *id != store.me)
        .collect()
}

/// A picture filling its cell.
fn cover(image: impl Into<parallax::gpui::ImageSource>) -> AnyElement {
    img(image)
        .size_full()
        .object_fit(ObjectFit::Cover)
        .into_any_element()
}

/// A square thumbnail of the Media tab, with a glyph in the corner for video and HDR.
fn thumb(
    id: impl Into<ElementId>,
    picture: AnyElement,
    glyph: Option<&'static str>,
    palette: &Palette,
) -> parallax::gpui::Stateful<parallax::gpui::Div> {
    div()
        .id(id)
        .relative()
        .w_full()
        .aspect_ratio(1.)
        .overflow_hidden()
        .cursor_pointer()
        .bg(palette.raised)
        .child(picture)
        .children(glyph.map(|g| {
            div()
                .absolute()
                .left(px(6.))
                .bottom(px(6.))
                .size(px(22.))
                .rounded_full()
                .bg(palette.scrim)
                .flex()
                .items_center()
                .justify_center()
                .child(icon(g).size(px(12.)).color(palette.on_media))
        }))
}

/// A round button on the banner (back, search, more): a glyph on a scrim disc.
fn on_banner(
    id: &'static str,
    glyph: &'static str,
    label: &'static str,
    palette: &Palette,
) -> parallax::gpui::Stateful<parallax::gpui::Div> {
    div()
        .id(id)
        .role(Role::Button)
        .aria_label(label)
        .flex_none()
        .size(px(34.))
        .rounded_full()
        .bg(palette.scrim)
        .flex()
        .items_center()
        .justify_center()
        .cursor_pointer()
        .child(
            icon(glyph)
                .size(px(18.))
                .stroke(2.2)
                .color(palette.on_media),
        )
}

/// The people sheet: Followers you know, Followers and Following in tabs, each a list of people with the follow
/// pill. `tab` opens on (1: Followers, 2: Following).
fn people(app: &Entity<Paraphrase>, user: UserId, tab: usize, window: &mut Window, cx: &mut App) {
    let app = app.clone();
    let shown = cx.new(|_| tab);
    let opened = Modals::open(window, cx, move |dialog: Dialog, window, cx| {
        let (app, shown) = (app.clone(), shown.clone());
        let store = app.read(cx).store.clone();
        let person = store.user(user);
        super::compose::present(dialog, window, cx)
            .title(person.name)
            .description(format!("@{}", person.handle))
            .content(move |_, window, cx| {
                let at = *shown.read(cx);
                let n = store.users.len();
                // Who shows per tab: a stable slice of the world.
                let ids: Vec<UserId> = match at {
                    0 => followed_by(&store, user),
                    1 => (1..n)
                        .filter(|id| !(id + user).is_multiple_of(3) && *id != user)
                        .collect(),
                    _ => (1..n)
                        .filter(|id| (id * 7 + user).is_multiple_of(4) && *id != user)
                        .collect(),
                };
                let rows: Vec<AnyElement> = ids
                    .into_iter()
                    .map(|id| aside::person_row(&app, "people", id, true, window, cx))
                    .collect();
                let set = shown.clone();
                div()
                    .flex()
                    .flex_col()
                    .gap(px(8.))
                    .child(
                        Tabs::new(
                            "people-tabs",
                            at,
                            ["Followers you know", "Followers", "Following"],
                        )
                        .on_change(move |ix, _, cx| {
                            set.update(cx, |t, cx| {
                                *t = *ix;
                                cx.notify();
                            })
                        }),
                    )
                    .child(ScrollView::new("people-list").h(px(520.)).children(rows))
            })
    });
    if let Err(error) = opened {
        log::error!("paraphrase: cannot open the people sheet: {error}");
    }
}

impl Render for Profile {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let palette = Palette::of(cx);
        let state = self.app.read(cx);
        let store = state.store.clone();
        let pushed = state.is_pushed(cx.entity_id());
        let person = store.user(self.user);
        let compact = nav::compact(window);
        let (banner, avatar) = match compact {
            true => (
                (f32::from(window.viewport_size().width) / 3.).max(110.),
                AVATAR[0],
            ),
            false => (BANNER_WIDE, AVATAR[1]),
        };
        let collapse = banner - BAR;
        let offset = f32::from(self.scroll.offset().y);
        // Pulled down past the top: the banner stretches and dims with it.
        let pull = offset.max(0.);
        let scrolled = (-offset).max(0.);
        let banner_h = (banner - scrolled).max(BAR) + pull;
        let dim = (pull / 160.).min(0.45);
        // The bar takes over from the banner once it has collapsed (the same picture, the same size: no seam).
        let collapsed = scroll_value(&self.scroll, [collapse - 1., collapse], [0f32, 1.]);
        let head_h = self.head.get();
        let title = scroll_value(&self.scroll, [collapse + 70., collapse + 110.], [0f32, 1.]);
        let sticky = head_h > 0. && scrolled > collapse + head_h;
        let posts = store
            .for_you
            .iter()
            .filter(|id| store.post(**id).author == self.user)
            .count() as u32;
        let total = posts * 37 + person.followers % 1900;
        let ids = self.ids(&store, state);
        let pin = pinned(&store, self.user);
        let body: Vec<AnyElement> = match (self.tab, ids.is_empty()) {
            (Tab::Media, _) => vec![self.media(&store, cx)],
            (Tab::Likes, true) if self.user != store.me => vec![empty(
                "Likes are private",
                "Only the person can see what they like.",
                &palette,
            )],
            (_, true) => vec![empty(
                "Nothing here yet",
                "When there is, it'll show up here.",
                &palette,
            )],
            (tab, false) => ids
                .iter()
                .map(|id| {
                    let row = post::row(&self.app, *id, window, cx);
                    match tab == Tab::Posts && Some(*id) == pin {
                        true => div()
                            .flex()
                            .flex_col()
                            .child(
                                div()
                                    .pl(px(44.))
                                    .pt(px(10.))
                                    .mb(px(-4.))
                                    .flex()
                                    .items_center()
                                    .gap(px(12.))
                                    .child(icon("pin").size(px(14.)).color(palette.muted))
                                    .child(Text::caption("Pinned").font_weight(FontWeight::BOLD)),
                            )
                            .child(row)
                            .into_any_element(),
                        false => row,
                    }
                })
                .collect(),
        };
        let refresher = cx.entity();
        let page = ScrollView::new(("profile", self.user))
            .accessibility_label(format!("{}'s profile", person.name))
            .track_scroll(&self.scroll)
            .size_full()
            .on_refresh(move |_, cx| refresher.update(cx, |p, cx| p.refresh(cx)))
            .child(div().h(px(banner)))
            .child(self.head(avatar, collapse, window, cx))
            .child(self.tabs(!sticky, cx))
            .child(
                div()
                    .bg(palette.ground)
                    .children(body)
                    .child(div().h(px(120.))),
            );
        let picture = |h: f32| {
            div()
                .absolute()
                .top_0()
                .left_0()
                .right_0()
                .h(px(h))
                .overflow_hidden()
                .bg(palette.raised)
                .child(
                    img(person.banner.image.clone())
                        .size_full()
                        .object_fit(ObjectFit::Cover),
                )
        };
        let back = pushed.then(|| {
            let app = self.app.clone();
            on_banner("back", "arrow-left", "Back", &palette)
                .on_click(move |_, window, cx| nav::back(&app, window, cx))
        });
        let search = {
            let app = self.app.clone();
            let query: SharedString = format!("from:@{}", person.handle).into();
            on_banner("profile-search", "search", "Search posts", &palette).on_click(
                move |_, window, cx| nav::push(&app, Route::Search(query.clone()), window, cx),
            )
        };
        let bar = div()
            .absolute()
            .top_0()
            .left_0()
            .right_0()
            .h(px(BAR))
            .child(
                picture(BAR)
                    .opacity(collapsed)
                    .child(div().absolute().inset_0().bg(Hsla {
                        a: 0.45,
                        ..palette.scrim
                    })),
            )
            .child(
                div()
                    .absolute()
                    .inset_0()
                    .px(px(12.))
                    .flex()
                    .items_center()
                    .gap(px(16.))
                    .children(back)
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .flex()
                            .flex_col()
                            .opacity(title)
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .gap(px(4.))
                                    .child(
                                        Text::body(person.name)
                                            .text_size(px(17.))
                                            .font_weight(FontWeight::EXTRA_BOLD)
                                            .text_color(palette.on_media)
                                            .truncate(),
                                    )
                                    .children(post::badge(person.badge, cx)),
                            )
                            .child(
                                Text::caption(format!("{} posts", count(total)))
                                    .text_color(palette.on_media),
                            ),
                    )
                    .child(search),
            );
        div()
            .relative()
            .size_full()
            .overflow_hidden()
            .bg(palette.ground)
            .child(
                picture(banner_h).child(div().absolute().inset_0().bg(palette.ground.opacity(dim))),
            )
            .child(page)
            .when(sticky, |p| {
                p.child(
                    div()
                        .absolute()
                        .top(px(BAR))
                        .left_0()
                        .right_0()
                        .child(self.tabs(true, cx)),
                )
            })
            .child(bar)
    }
}

/// A tab with nothing to show: a big title and a line under it.
fn empty(title: &'static str, line: &'static str, palette: &Palette) -> AnyElement {
    div()
        .px(px(32.))
        .py(px(40.))
        .flex()
        .flex_col()
        .gap(px(8.))
        .child(
            Text::body(title)
                .text_size(px(31.))
                .font_weight(FontWeight::EXTRA_BOLD)
                .text_color(palette.text),
        )
        .child(Text::muted(line))
        .into_any_element()
}
