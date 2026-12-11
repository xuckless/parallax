//! Home: "For you" and "Following" over the feed. On a phone the top bar (avatar for the account drawer, the mark,
//! settings) slides away as the feed scrolls and the tabs stay; the bottom tab bar hides with it. Pull to refresh
//! brings new posts and a "new posts" pill; the first load shows skeleton rows; more rows load near the end.
//! j / k (commands.rs) move `Paraphrase::cursor`: its post shows highlighted with an accent edge and scrolls into
//! view. Each row's "…" and long press open the post's menu (post.rs).
//!
//! The feed is a `VirtualList` of the app's own rows: only the rows on screen are built, laid out and painted, so a
//! frame costs the same 20 rows in as 2000 (an unbounded feed in a plain scroll view grows every frame's layout).
//! It never ends: past the last post it starts the posts over, a page at a time.

use std::rc::Rc;
use std::time::Duration;

use parallax::gpui::{
    AnyElement, App, AppContext as _, Context, Entity, FontWeight, InteractiveElement as _,
    IntoElement, ParentElement as _, Render, Role, StatefulInteractiveElement as _, Styled as _,
    Task, Window, div, prelude::FluentBuilder as _, px,
};
use parallax::icons::icon;
use parallax::widgets::{
    Avatar, AvatarGroup, AvatarSize, RowIndex, Skeleton, SkeletonShape, Text, VirtualList,
    VirtualListState,
};
use parallax_style::layout_id::LayoutIdExt as _;
use parallax_style::scroll::scroll_value;

use crate::data::PostId;
use crate::nav::{self, Route};
use crate::post;
use crate::state::Paraphrase;
use crate::theme::Palette;

/// Which feed shows.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Feed {
    ForYou,
    Following,
}

/// The tabs: (feed, label). To add a tab: a variant and a row.
const FEEDS: [(Feed, &str); 2] = [(Feed::ForYou, "For you"), (Feed::Following, "Following")];

/// Where the feed is.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Load {
    /// The first load: skeleton rows.
    Loading,
    /// Rows `shown` deep; `fresh` new ones arrived on top at the last refresh (the pill shows until read).
    Ready { shown: usize, fresh: usize },
}

/// How many rows a page adds.
const PAGE: usize = 20;
/// Skeleton rows while the feed first loads.
const SKELETONS: usize = 6;
/// The next page loads once a row this close to the last is built (on screen or just below it).
const AHEAD: usize = 5;
/// The phone's top bar and tab row, each X's 53 px.
const BAR: f32 = 53.;

/// The feed's rows between the header's room and the room under the last: skeletons while loading, else the rows
/// shown (none for a feed with no posts).
fn items(load: Load, posts: usize) -> usize {
    match load {
        Load::Loading => SKELETONS,
        Load::Ready { .. } if posts == 0 => 0,
        Load::Ready { shown, .. } => shown,
    }
}

pub struct Home {
    app: Entity<Paraphrase>,
    feed: Feed,
    load: Load,
    /// Refreshes so far: each brings the feed's next posts to the top.
    refreshes: usize,
    /// The cursor last scrolled to, so the feed scrolls once per j / k, not every frame.
    scrolled: Option<usize>,
    /// The feed's rows: the header's room, the skeletons or posts, room for the tab bar under the last.
    list: Entity<VirtualListState>,
}

impl Home {
    pub fn new(app: Entity<Paraphrase>, cx: &mut Context<Self>) -> Self {
        cx.observe(&app, |_, _, cx| cx.notify()).detach();
        // The first load: skeletons for a moment, as a network would.
        cx.spawn(async move |this, cx| {
            cx.background_executor()
                .timer(Duration::from_millis(900))
                .await;
            this.update(cx, |home, cx| {
                home.show(
                    Load::Ready {
                        shown: PAGE,
                        fresh: 0,
                    },
                    cx,
                )
            })
            .ok();
        })
        .detach();
        Home {
            app,
            feed: Feed::ForYou,
            load: Load::Loading,
            refreshes: 0,
            scrolled: None,
            list: cx.new(|cx| VirtualListState::new([SKELETONS + 2], cx)),
        }
    }

    /// The shown feed's post ids, newest first, the last refresh's arrivals on top.
    fn ids(&self, cx: &App) -> Vec<PostId> {
        let store = &self.app.read(cx).store;
        let mut ids = match self.feed {
            Feed::ForYou => store.for_you.clone(),
            Feed::Following => store.following.clone(),
        };
        let len = ids.len().max(1);
        ids.rotate_right((self.refreshes * 4) % len);
        ids
    }

    /// Shows `load` from the top: a new feed, a refresh.
    fn show(&mut self, load: Load, cx: &mut Context<Self>) {
        self.load = load;
        let rows = items(load, self.ids(cx).len()) + 2;
        self.list.update(cx, |list, cx| list.set_rows([rows], cx));
        cx.notify();
    }

    /// Adds rows under the `from` shown so far, at least a page and to past `row`; the feed keeps its place.
    fn more(&mut self, from: usize, row: usize, cx: &mut Context<Self>) {
        if let Load::Ready { shown, fresh } = self.load
            && shown == from
            && !self.ids(cx).is_empty()
        {
            let added = (row + PAGE).saturating_sub(shown).max(PAGE);
            self.load = Load::Ready {
                shown: shown + added,
                fresh,
            };
            self.list.update(cx, |list, cx| list.push_rows(added, cx));
            cx.notify();
        }
    }

    fn refresh(&mut self, cx: &mut Context<Self>) -> Task<()> {
        cx.spawn(async move |this, cx| {
            cx.background_executor()
                .timer(Duration::from_millis(1200))
                .await;
            this.update(cx, |home, cx| {
                home.refreshes += 1;
                home.show(
                    Load::Ready {
                        shown: PAGE,
                        fresh: 4,
                    },
                    cx,
                );
            })
            .ok();
        })
    }

    /// The top bar: the person's avatar (the account drawer), the mark, settings.
    fn bar(&self, window: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        let palette = Palette::of(cx);
        let store = self.app.read(cx).store.clone();
        let me = store.user(store.me);
        let (drawer, settings) = (self.app.clone(), self.app.clone());
        let _ = window;
        div()
            .h(px(BAR))
            .px(px(16.))
            .flex()
            .items_center()
            .justify_between()
            .child(
                div()
                    .id("me")
                    .role(parallax::gpui::Role::Button)
                    .aria_label("Account")
                    .cursor_pointer()
                    .child(
                        Avatar::new()
                            .src(me.avatar.image.clone())
                            .size(AvatarSize::Custom(px(32.))),
                    )
                    .on_click(move |_, window, cx| nav::open_drawer(&drawer, window, cx)),
            )
            .child(super::mark(&store, px(28.), cx))
            .child(
                div()
                    .id("settings")
                    .role(parallax::gpui::Role::Button)
                    .aria_label("Settings")
                    .size(px(32.))
                    .flex()
                    .items_center()
                    .justify_center()
                    .cursor_pointer()
                    .child(icon("settings").size(px(22.)).color(palette.text))
                    .on_click(move |_, window, cx| {
                        nav::push(&settings, Route::Settings, window, cx)
                    }),
            )
            .into_any_element()
    }

    /// "For you" and "Following": the accent underline slides between them (a shared layout id).
    fn tabs(&self, cx: &mut Context<Self>) -> AnyElement {
        let palette = Palette::of(cx);
        let tabs = FEEDS.iter().map(|(feed, label)| {
            let on = *feed == self.feed;
            let feed = *feed;
            div()
                .id(*label)
                .role(Role::Tab)
                .aria_selected(on)
                .flex_1()
                .h(px(BAR))
                .flex()
                .justify_center()
                .cursor_pointer()
                // X: only the underline marks the shown feed; the other tab fills faintly under the pointer.
                .when(!on, |t| t.hover(|s| s.bg(palette.raised)))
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
                        .when(on, |t| {
                            t.child(
                                div()
                                    .absolute()
                                    .bottom_0()
                                    .left_0()
                                    .right_0()
                                    .h(px(4.))
                                    .rounded_full()
                                    .bg(palette.accent)
                                    .layout_id("home-feed-underline"),
                            )
                        }),
                )
                .on_click(cx.listener(move |home, _, _, cx| {
                    home.feed = feed;
                    match home.load {
                        Load::Ready { fresh, .. } => {
                            home.show(Load::Ready { shown: PAGE, fresh }, cx)
                        }
                        Load::Loading => cx.notify(),
                    }
                }))
        });
        div()
            .id("feeds")
            .role(Role::TabList)
            .aria_label("Feeds")
            .flex()
            .border_b_1()
            .border_color(palette.hairline)
            .children(tabs)
            .into_any_element()
    }

    /// A row standing in while the feed loads. A list's row is as wide as its content unless told otherwise.
    fn skeleton(i: usize) -> AnyElement {
        div()
            .w_full()
            .flex()
            .gap(px(8.))
            .px(px(16.))
            .py(px(12.))
            .child(
                Skeleton::new(("sk-avatar", i))
                    .shape(SkeletonShape::Circle)
                    .size(px(40.)),
            )
            .child(
                div()
                    .flex_1()
                    .flex()
                    .flex_col()
                    .gap(px(8.))
                    .child(Skeleton::new(("sk-name", i)).h(px(14.)).w(px(140.)))
                    .child(Skeleton::new(("sk-text", i)).shape(SkeletonShape::Text { lines: 3 }))
                    .when(i.is_multiple_of(2), |c| {
                        c.child(Skeleton::new(("sk-media", i)).h(px(180.)).rounded(px(16.)))
                    }),
            )
            .into_any_element()
    }

    /// The "new posts" pill: the arrivals' avatars; tap to read them.
    fn pill(&self, ids: &[PostId], fresh: usize, top: f32, cx: &mut Context<Self>) -> AnyElement {
        let palette = Palette::of(cx);
        let store = self.app.read(cx).store.clone();
        let faces = ids.iter().take(fresh.min(3)).map(|id| {
            let author = store.user(store.post(*id).author);
            Avatar::new().src(author.avatar.image.clone())
        });
        div()
            .absolute()
            .top(px(top + 12.))
            .left_0()
            .right_0()
            .flex()
            .justify_center()
            .child(
                div()
                    .id("new-posts")
                    .role(Role::Button)
                    .aria_label("Show new posts")
                    .flex()
                    .items_center()
                    .gap(px(6.))
                    .pl(px(12.))
                    .pr(px(14.))
                    .py(px(6.))
                    .rounded_full()
                    .bg(palette.accent)
                    .shadow_lg()
                    .cursor_pointer()
                    .child(
                        icon("arrow-up")
                            .size(px(16.))
                            .stroke(2.6)
                            .color(palette.on_accent),
                    )
                    .child(
                        AvatarGroup::new("new-faces")
                            .size(AvatarSize::Custom(px(22.)))
                            .children(faces),
                    )
                    .child(
                        Text::body("posted")
                            .font_weight(FontWeight::BOLD)
                            .text_color(palette.on_accent),
                    )
                    .on_click(cx.listener(move |home, _, _, cx| {
                        home.list.read(cx).scroll_to(RowIndex::new(0, 0));
                        if let Load::Ready { shown, .. } = home.load {
                            home.load = Load::Ready { shown, fresh: 0 };
                        }
                        cx.notify();
                    })),
            )
            .into_any_element()
    }
}

impl Render for Home {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let palette = Palette::of(cx);
        let compact = nav::compact(window);
        let scroll = self.app.read(cx).home_scroll.clone();
        let ids: Rc<[PostId]> = self.ids(cx).into();
        // The header's height over the feed, and how far the phone's top bar has slid away.
        let (head, slide) = match compact {
            true => (BAR * 2., scroll_value(&scroll, [0., BAR], [0., -BAR])),
            false => (BAR, 0.),
        };
        // The cursor counts For you's posts; its row here, if this feed shows it.
        let state = self.app.read(cx);
        let cursor = state.cursor;
        let marked = cursor
            .and_then(|at| state.store.for_you.get(at).copied())
            .and_then(|id| ids.iter().position(|i| *i == id));
        if let (Some(row), true) = (marked, cursor != self.scrolled) {
            self.scrolled = cursor;
            if let Load::Ready { shown, .. } = self.load
                && row >= shown
            {
                self.more(shown, row, cx);
            }
            // Row 0 is the header's room.
            self.list.read(cx).scroll_to(RowIndex::new(0, row + 1));
        }
        // Row 0 is the header's room, then the skeletons or the posts (over and over), then room for the tab bar.
        let load = self.load;
        let (app, this, rows) = (self.app.clone(), cx.entity(), ids.clone());
        let item = move |ix: RowIndex, window: &mut Window, cx: &mut App| -> AnyElement {
            let shown = items(load, rows.len());
            let at = ix.row.wrapping_sub(1);
            match (ix.row, load) {
                (0, _) => div().h(px(head)).into_any_element(),
                (_, _) if at >= shown => div().h(px(96.)).into_any_element(),
                (_, Load::Loading) => Self::skeleton(at),
                (_, Load::Ready { .. }) => {
                    if at + AHEAD >= shown {
                        let this = this.clone();
                        cx.defer(move |cx| this.update(cx, |home, cx| home.more(shown, 0, cx)));
                    }
                    let Some(&id) = rows.get(at % rows.len().max(1)) else {
                        return div().into_any_element();
                    };
                    let row = post::row(&app, id, window, cx);
                    match Some(at) == marked {
                        false => row,
                        true => div()
                            .w_full()
                            .relative()
                            .child(row)
                            .child(
                                div()
                                    .absolute()
                                    .inset_0()
                                    .border_l_4()
                                    .border_color(palette.accent)
                                    .bg(palette.accent.opacity(0.07)),
                            )
                            .into_any_element(),
                    }
                }
            }
        };
        let refresher = cx.entity();
        let feed = VirtualList::new("home-feed", &self.list)
            .accessibility_label("Home timeline")
            .track_scroll(&scroll)
            .size_full()
            // The list's keyboard ring would inset the rows; the feed draws edge to edge, as X's.
            .border_0()
            .on_refresh(move |_, cx| refresher.update(cx, |home, cx| home.refresh(cx)))
            .item(item);
        let pill = match self.load {
            Load::Ready { fresh, .. } if fresh > 0 => {
                Some(self.pill(&ids, fresh, head + slide, cx))
            }
            Load::Ready { .. } | Load::Loading => None,
        };
        let header = div()
            .absolute()
            .top(px(slide))
            .left_0()
            .right_0()
            .bg(palette.ground.opacity(0.96))
            .when(compact, |h| h.child(self.bar(window, cx)))
            .child(self.tabs(cx));
        div()
            .relative()
            .size_full()
            .overflow_hidden()
            .bg(palette.ground)
            .child(feed)
            .child(header)
            .children(pill)
    }
}
