//! Explore and search, like X's. The root: a search field with type-ahead (recent searches you can remove, people,
//! trends: a `Combobox`), tabs (For you, Trending, News, Sports, Entertainment) whose underline slides, and per tab
//! the spotlight carousel, trends, people to follow, topic cards and an expander for more. A search (`Route::Search`)
//! shows its query in a `SearchBar` over Top / Latest / People / Media results.

use std::time::Duration;

use parallax::gpui::{
    AnyElement, App, AppContext as _, Context, ElementId, Entity, FontWeight,
    InteractiveElement as _, IntoElement, ObjectFit, ParentElement as _, Render, Role,
    SharedString, StatefulInteractiveElement as _, Styled as _, StyledImage as _, Subscription,
    WeakEntity, Window, div, img, linear_color_stop, linear_gradient, prelude::FluentBuilder as _,
    px,
};
use parallax::icons::icon;
use parallax::motion::Spring;
use parallax::widgets::text_field::{TextField, TextFieldEvent, TextFieldPart};
use parallax::widgets::{
    ActiveTheme as _, AutoGrid, Avatar, AvatarSize, Carousel, CarouselDots, CarouselPart,
    CarouselState, Combobox, ComboboxEvent, ComboboxState, Disclosure, Expander, ExpanderPart,
    ScrollView, SearchBar, SearchBarPart, SelectItem, SelectPart, Space, State, TabItem, Tabs,
    TabsPart, Text,
};

use crate::aside::{person_row, trend_row};
use crate::data::{HEADLINES, Media, PostId, RECENT_SEARCHES, Store, UserId, count};
use crate::nav::{self, Route};
use crate::post;
use crate::state::Paraphrase;
use crate::theme::Palette;

/// What an Explore tab lists. To add a tab: a row in `SECTIONS` (a headline tab also needs rows in `HEADLINES`).
#[derive(Clone, Copy, PartialEq, Eq)]
enum Section {
    ForYou,
    Trending,
    /// `HEADLINES` rows whose tab is this name.
    Headlines(&'static str),
}

const SECTIONS: [(&str, Section); 5] = [
    ("For you", Section::ForYou),
    ("Trending", Section::Trending),
    ("News", Section::Headlines("News")),
    ("Sports", Section::Headlines("Sports")),
    ("Entertainment", Section::Headlines("Entertainment")),
];

/// A search's tabs. To add one: a variant and a row.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Results {
    Top,
    Latest,
    People,
    Media,
}

const RESULTS: [(&str, Results); 4] = [
    ("Top", Results::Top),
    ("Latest", Results::Latest),
    ("People", Results::People),
    ("Media", Results::Media),
];

/// The type-ahead's option groups, by the prefix of each option's value. To add a kind: a row and its arm in
/// `choose`.
const RECENT: &str = "Recent";
const PEOPLE: &str = "People";
const TRENDS: &str = "Trends";

/// The search field: made on the first render, which has the window the field needs.
enum Field {
    Unmade,
    /// Explore's root: the type-ahead.
    Typeahead(Entity<ComboboxState>),
    /// A search page: its query in a search bar.
    Query(Entity<TextField>),
}

/// The spotlight turns a page this often.
const SPOTLIGHT_TURN: Duration = Duration::from_secs(5);

pub struct Explore {
    pub app: Entity<Paraphrase>,
    pub query: Option<SharedString>,
    /// The selected tab: in `SECTIONS` on the root, in `RESULTS` on a search.
    tab: usize,
    field: Field,
    /// Recent searches, newest first; the type-ahead's "Recent" group.
    recent: Vec<SharedString>,
    spotlight: Entity<CarouselState>,
    /// The "Show more" trends.
    more: Disclosure,
    subscriptions: Vec<Subscription>,
}

impl Explore {
    pub fn new(app: Entity<Paraphrase>, cx: &mut Context<Self>) -> Self {
        cx.observe(&app, |_, _, cx| cx.notify()).detach();
        let spotlight = cx.new(CarouselState::new);
        // The spotlight turns on its own, as X's, until the view goes.
        cx.spawn(async move |this, cx| {
            loop {
                cx.background_executor().timer(SPOTLIGHT_TURN).await;
                let alive = this.update(cx, |explore, cx| {
                    let pages = explore.app.read(cx).store.social.spotlight.len().max(1);
                    explore.spotlight.update(cx, |state, cx| {
                        state.scroll_to((state.page() + 1) % pages, Spring::GENTLE, cx)
                    });
                });
                if alive.is_err() {
                    break;
                }
            }
        })
        .detach();
        Explore {
            app,
            query: None,
            tab: 0,
            field: Field::Unmade,
            recent: RECENT_SEARCHES
                .iter()
                .map(|s| SharedString::from(*s))
                .collect(),
            spotlight,
            more: Disclosure::Collapsed,
            subscriptions: Vec::new(),
        }
    }

    /// A search page for `query` (a tapped tag, a submitted search).
    pub fn search(app: Entity<Paraphrase>, query: SharedString, cx: &mut Context<Self>) -> Self {
        Explore {
            query: Some(query),
            ..Explore::new(app, cx)
        }
    }

    /// The type-ahead's options: recent searches, then people, then trends.
    fn options(&self, store: &Store) -> Vec<SelectItem> {
        let recent = self.recent.iter().enumerate().map(|(i, q)| {
            SelectItem::new(q.clone())
                .value(format!("recent:{i}"))
                .group(RECENT)
        });
        let people = store.users.iter().skip(1).map(|u| {
            SelectItem::new(u.name)
                .description(format!("@{}", u.handle))
                .value(format!("user:{}", u.id))
                .group(PEOPLE)
        });
        let trends = store.trends.iter().map(|t| {
            SelectItem::new(t.topic)
                .description(t.category)
                .value("trend")
                .group(TRENDS)
        });
        recent.chain(people).chain(trends).collect()
    }

    /// Makes the search field on the first render.
    fn make_field(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if !matches!(self.field, Field::Unmade) {
            return;
        }
        let app = self.app.clone();
        self.field = match self.query.clone() {
            Some(query) => {
                let field = cx.new(|cx| pill(TextField::new("search-query", cx), cx));
                field.update(cx, |f, cx| f.set_text(&query, window, cx));
                let submit = cx.subscribe_in(&field, window, move |_, field, event, window, cx| {
                    if let TextFieldEvent::Submit = event {
                        let text: SharedString = field.read(cx).text().to_string().into();
                        if !text.is_empty() {
                            nav::push(&app, Route::Search(text), window, cx);
                        }
                    }
                });
                self.subscriptions.push(submit);
                Field::Query(field)
            }
            None => {
                let items = self.options(&self.app.read(cx).store);
                let state = cx.new(|cx| {
                    ComboboxState::new(
                        items,
                        None,
                        |cx| pill(TextField::new("explore-search", cx), cx),
                        window,
                        cx,
                    )
                    .allows_custom_value(true)
                    // Empty: the recent searches; typed: anything whose name or line holds the text.
                    .with_filter(|item, text| match text.is_empty() {
                        true => item.group.as_deref() == Some(RECENT),
                        false => {
                            let text = text.to_lowercase();
                            item.label.to_lowercase().contains(&text)
                                || item
                                    .description
                                    .as_ref()
                                    .is_some_and(|d| d.to_lowercase().contains(&text))
                        }
                    })
                });
                let chosen = cx.subscribe_in(&state, window, |this, state, event, window, cx| {
                    if let ComboboxEvent::Change(Some(ix)) = event {
                        let item = state.read(cx).items().get(*ix).cloned();
                        if let Some(item) = item {
                            this.choose(&item, window, cx);
                        }
                    }
                });
                let field = state.read(cx).field().clone();
                let typed = state.clone();
                let submit =
                    cx.subscribe_in(&field, window, move |this, field, event, window, cx| {
                        let custom = typed.read(cx).selected_index().is_none();
                        if let (TextFieldEvent::Submit, true) = (event, custom) {
                            let text: SharedString =
                                field.read(cx).text().trim().to_string().into();
                            if !text.is_empty() {
                                this.remember(text.clone(), cx);
                                nav::push(&this.app, Route::Search(text), window, cx);
                            }
                        }
                    });
                self.subscriptions.extend([chosen, submit]);
                Field::Typeahead(state)
            }
        };
    }

    /// Goes where a type-ahead option leads: a person's profile, or a search.
    fn choose(&mut self, item: &SelectItem, window: &mut Window, cx: &mut Context<Self>) {
        let user = item
            .value
            .strip_prefix("user:")
            .and_then(|n| n.parse::<UserId>().ok());
        match user {
            Some(user) => nav::push(&self.app, Route::Profile(user), window, cx),
            None => {
                self.remember(item.label.clone(), cx);
                nav::push(&self.app, Route::Search(item.label.clone()), window, cx);
            }
        }
    }

    /// Puts `query` first among the recent searches.
    fn remember(&mut self, query: SharedString, cx: &mut Context<Self>) {
        self.recent.retain(|q| *q != query);
        self.recent.insert(0, query);
        self.recent.truncate(6);
        cx.notify();
    }

    /// Removes recent search `index` (its × in the type-ahead).
    fn forget(&mut self, index: usize, window: &mut Window, cx: &mut Context<Self>) {
        if index < self.recent.len() {
            self.recent.remove(index);
        }
        if let Field::Typeahead(state) = &self.field {
            let items = self.options(&self.app.read(cx).store);
            state.update(cx, |state, cx| state.set_items(items, window, cx));
        }
        cx.notify();
    }

    /// The type-ahead pill: X's rounded grey field; options with an avatar, a clock and ×, or a magnifier.
    fn typeahead(&self, state: &Entity<ComboboxState>, cx: &mut Context<Self>) -> AnyElement {
        let (app, this) = (self.app.clone(), cx.weak_entity());
        Combobox::new("explore-typeahead", state)
            .label("Search")
            .cleanable(true)
            .menu_max_height(px(420.))
            .part(SelectPart::Caret, |s| s.hidden())
            .part(SelectPart::GroupHeader, |s| {
                s.font_weight(FontWeight::EXTRA_BOLD)
            })
            .render_item(move |item, _, cx| option(&app, &this, item, cx))
            .into_any_element()
    }

    /// The top: (on a phone) the account avatar, the search field, settings. A search page has a back arrow.
    fn top(&mut self, window: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        let palette = Palette::of(cx);
        let compact = nav::compact(window);
        let pushed = self.app.read(cx).is_pushed(cx.entity_id());
        let (back, drawer, settings) = (self.app.clone(), self.app.clone(), self.app.clone());
        let lead = match (pushed, compact) {
            (true, _) => Some(
                round_button("explore-back", "arrow-left", "Back", cx)
                    .on_click(move |_, window, cx| nav::back(&back, window, cx))
                    .into_any_element(),
            ),
            (false, true) => {
                let store = self.app.read(cx).store.clone();
                let me = store.user(store.me);
                Some(
                    div()
                        .id("explore-me")
                        .role(Role::Button)
                        .aria_label("Account")
                        .cursor_pointer()
                        .child(
                            Avatar::new()
                                .src(me.avatar.image.clone())
                                .size(AvatarSize::Custom(px(32.))),
                        )
                        .on_click(move |_, window, cx| nav::open_drawer(&drawer, window, cx))
                        .into_any_element(),
                )
            }
            (false, false) => None,
        };
        let field = match &self.field {
            Field::Typeahead(state) => self.typeahead(&state.clone(), cx),
            Field::Query(field) => SearchBar::new("search-bar", field)
                .accessibility_label("Search")
                .part(SearchBarPart::Root, move |s| s.bg(palette.ground).px_0())
                // The pill has its own magnifier.
                .part(SearchBarPart::Leading, |s| s.hidden())
                .into_any_element(),
            Field::Unmade => div().into_any_element(),
        };
        let trailing = match self.query {
            Some(_) => round_button("search-more", "ellipsis", "More", cx).into_any_element(),
            None => round_button("explore-settings", "settings", "Settings", cx)
                .on_click(move |_, window, cx| nav::push(&settings, Route::Settings, window, cx))
                .into_any_element(),
        };
        div()
            .flex_none()
            .h(px(53.))
            .px(px(16.))
            .flex()
            .items_center()
            .gap(px(16.))
            .children(lead)
            .child(div().flex_1().min_w_0().child(field))
            .child(trailing)
            .into_any_element()
    }

    /// The spotlight: wide pictures with their headline, swiped or turning by themselves, dots under them.
    fn spotlight(&self, cx: &mut Context<Self>) -> AnyElement {
        let palette = Palette::of(cx);
        let store = self.app.read(cx).store.clone();
        let pages = store.social.spotlight.iter().enumerate().map(|(i, spot)| {
            let (app, query) = (self.app.clone(), spot.query);
            div()
                .id(("spot", i))
                .role(Role::Link)
                .aria_label(spot.title)
                .relative()
                .size_full()
                .overflow_hidden()
                .cursor_pointer()
                .child(
                    img(spot.art.image.clone())
                        .size_full()
                        .object_fit(ObjectFit::Cover),
                )
                .child(
                    div()
                        .absolute()
                        .left_0()
                        .right_0()
                        .bottom_0()
                        .pt(px(48.))
                        .px(px(16.))
                        .pb(px(14.))
                        .bg(linear_gradient(
                            180.,
                            linear_color_stop(palette.scrim.opacity(0.), 0.),
                            linear_color_stop(palette.scrim.opacity(1.4), 1.),
                        ))
                        .flex()
                        .flex_col()
                        .gap(px(2.))
                        .child(Text::caption(spot.category).text_color(palette.on_media))
                        .child(
                            Text::body(spot.title)
                                .text_size(px(20.))
                                .font_weight(FontWeight::EXTRA_BOLD)
                                .line_height(px(24.))
                                .text_color(palette.on_media),
                        )
                        .child(
                            Text::caption(format!("{} posts", count(spot.posts)))
                                .text_color(palette.on_media.opacity(0.8)),
                        ),
                )
                .on_click(move |_, window, cx| {
                    nav::push(&app, Route::Search(query.into()), window, cx)
                })
        });
        div()
            .flex()
            .flex_col()
            .items_center()
            .gap(px(8.))
            .pb(px(12.))
            .border_b_1()
            .border_color(palette.hairline)
            .child(
                div().w_full().h(px(220.)).child(
                    Carousel::new("spotlight", &self.spotlight)
                        .accessibility_label("Spotlight")
                        .children(pages),
                ),
            )
            .child(
                CarouselDots::new(&self.spotlight)
                    .part(CarouselPart::Dot, move |s| s.bg(palette.text)),
            )
            .into_any_element()
    }

    /// "For you": the spotlight, trends with more behind an expander, people to follow, topic cards.
    fn for_you(&self, window: &mut Window, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let palette = Palette::of(cx);
        let store = self.app.read(cx).store.clone();
        let app = &self.app;
        let trends: Vec<AnyElement> = store
            .trends
            .iter()
            .take(5)
            .enumerate()
            .map(|(i, t)| {
                trend_row(
                    app,
                    ("explore-trend", i),
                    None,
                    t.category,
                    t.topic,
                    t.posts,
                    cx,
                )
            })
            .collect();
        let later: Vec<AnyElement> = store
            .trends
            .iter()
            .enumerate()
            .skip(5)
            .map(|(i, t)| {
                trend_row(
                    app,
                    ("explore-trend", i),
                    None,
                    t.category,
                    t.topic,
                    t.posts,
                    cx,
                )
            })
            .collect();
        let this = cx.weak_entity();
        let expander = Expander::new("explore-more")
            .title("Show more")
            .state(self.more)
            .part(ExpanderPart::Title, move |s| s.text_color(palette.accent))
            .part(ExpanderPart::Arrow, move |s| s.text_color(palette.accent))
            .part(ExpanderPart::Header, |s| s.px(px(16.)))
            .on_change(move |state, _, cx| {
                this.update(cx, |this, cx| {
                    this.more = state;
                    cx.notify();
                })
                .ok();
            })
            .children(later);
        let people: Vec<AnyElement> = store
            .who_to_follow(3)
            .into_iter()
            .map(|id| person_row(app, "explore-follow", id, true, window, cx))
            .collect();
        let topics = store.social.topics.iter().enumerate().map(|(i, topic)| {
            let (app, name) = (self.app.clone(), topic.name);
            div()
                .id(("topic", i))
                .role(Role::Link)
                .aria_label(topic.name)
                .relative()
                .h(px(96.))
                .rounded(px(16.))
                .overflow_hidden()
                .cursor_pointer()
                .child(
                    img(topic.art.image.clone())
                        .size_full()
                        .rounded(px(16.))
                        .object_fit(ObjectFit::Cover),
                )
                .child(
                    div()
                        .absolute()
                        .inset_0()
                        .rounded(px(16.))
                        .bg(palette.scrim.opacity(0.35))
                        .p(px(12.))
                        .flex()
                        .items_end()
                        .child(
                            Text::body(topic.name)
                                .font_weight(FontWeight::EXTRA_BOLD)
                                .text_color(palette.on_media),
                        ),
                )
                .on_click(move |_, window, cx| {
                    nav::push(&app, Route::Search(name.into()), window, cx)
                })
                .into_any_element()
        });
        vec![
            self.spotlight(cx),
            heading("Trends for you"),
            div().flex().flex_col().children(trends).into_any_element(),
            div()
                .pb(px(4.))
                .border_b_1()
                .border_color(palette.hairline)
                .child(expander)
                .into_any_element(),
            heading("Who to follow"),
            div()
                .flex()
                .flex_col()
                .border_b_1()
                .border_color(palette.hairline)
                .children(people)
                .into_any_element(),
            heading("Explore topics"),
            div()
                .px(px(16.))
                .pb(px(16.))
                .child(
                    AutoGrid::min_col("topics", px(150.))
                        .gap(Space::Tight)
                        .children(topics),
                )
                .into_any_element(),
        ]
    }

    /// The tab's rows.
    fn section(
        &self,
        section: Section,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Vec<AnyElement> {
        let store = self.app.read(cx).store.clone();
        let app = &self.app;
        match section {
            Section::ForYou => self.for_you(window, cx),
            Section::Trending => {
                let mut ranked: Vec<usize> = (0..store.trends.len()).collect();
                ranked.sort_by_key(|i| std::cmp::Reverse(store.trends[*i].posts));
                ranked
                    .iter()
                    .enumerate()
                    .map(|(rank, i)| {
                        let t = &store.trends[*i];
                        trend_row(
                            app,
                            ("ranked", *i),
                            Some(rank + 1),
                            t.category,
                            t.topic,
                            t.posts,
                            cx,
                        )
                    })
                    .collect()
            }
            Section::Headlines(tab) => HEADLINES
                .iter()
                .enumerate()
                .filter(|(_, row)| row.0 == tab)
                .map(|(i, (_, category, title, posts))| {
                    headline(app, i, category, title, *posts, cx)
                })
                .collect(),
        }
    }

    /// A search's rows for the shown tab.
    fn results(&self, query: &str, window: &mut Window, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let store = self.app.read(cx).store.clone();
        let (posts, people) = matches(&store, query);
        let app = &self.app;
        let (_, results) = RESULTS[self.tab.min(RESULTS.len() - 1)];
        match results {
            Results::Top | Results::Latest => {
                let mut posts = posts;
                match results {
                    Results::Top => {
                        posts.sort_by_key(|id| std::cmp::Reverse(store.post(*id).counts.likes))
                    }
                    Results::Latest | Results::People | Results::Media => {
                        posts.sort_by_key(|id| store.post(*id).minutes)
                    }
                }
                let lead: Vec<AnyElement> = match results {
                    Results::Top if !people.is_empty() => {
                        let mut lead = vec![heading("People")];
                        lead.extend(
                            people
                                .iter()
                                .take(2)
                                .map(|id| person_row(app, "search-top", *id, false, window, cx)),
                        );
                        lead.push(divider(cx));
                        lead
                    }
                    Results::Top | Results::Latest | Results::People | Results::Media => Vec::new(),
                };
                let rows = posts
                    .iter()
                    .map(|id| post::row(app, *id, window, cx))
                    .collect::<Vec<_>>();
                match rows.is_empty() && lead.is_empty() {
                    true => vec![empty(query)],
                    false => lead.into_iter().chain(rows).collect(),
                }
            }
            Results::People => match people.is_empty() {
                true => vec![empty(query)],
                false => people
                    .iter()
                    .map(|id| person_row(app, "search-people", *id, true, window, cx))
                    .collect(),
            },
            Results::Media => {
                let tiles: Vec<AnyElement> = posts
                    .iter()
                    .flat_map(|id| {
                        let post = store.post(*id);
                        post.media
                            .iter()
                            .enumerate()
                            .map(move |(i, m)| (post.id, i, m.clone()))
                    })
                    .map(|(id, i, media)| media_tile(app, id, i, &media, window, cx))
                    .collect();
                match tiles.is_empty() {
                    true => vec![empty(query)],
                    false => vec![
                        div()
                            .p(px(2.))
                            .child(
                                AutoGrid::min_col("search-media", px(120.))
                                    .gap(Space::Inline)
                                    .children(tiles),
                            )
                            .into_any_element(),
                    ],
                }
            }
        }
    }
}

impl Render for Explore {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        self.make_field(window, cx);
        let palette = Palette::of(cx);
        let labels: Vec<&'static str> = match self.query {
            Some(_) => RESULTS.iter().map(|(l, _)| *l).collect(),
            None => SECTIONS.iter().map(|(l, _)| *l).collect(),
        };
        let rows = match self.query.clone() {
            Some(query) => self.results(&query, window, cx),
            None => {
                let (_, section) = SECTIONS[self.tab.min(SECTIONS.len() - 1)];
                self.section(section, window, cx)
            }
        };
        div()
            .size_full()
            .flex()
            .flex_col()
            .bg(palette.ground)
            .child(self.top(window, cx))
            .child({
                let this = cx.weak_entity();
                strip(
                    "explore-tabs",
                    match self.query {
                        Some(_) => "Results",
                        None => "Explore",
                    },
                    &labels,
                    self.tab,
                    move |ix, _, cx| {
                        this.update(cx, |this, cx| {
                            this.tab = ix;
                            cx.notify();
                        })
                        .ok();
                    },
                    cx,
                )
            })
            .child(
                ScrollView::new(("explore-body", self.tab))
                    .accessibility_label(match self.query {
                        Some(_) => "Search results",
                        None => "Explore",
                    })
                    .flex_1()
                    .children(rows)
                    .child(div().h(px(96.))),
            )
    }
}

/// X's tab strip (Explore, Notifications, Bookmarks): bold labels sharing the width, the chosen one in the text
/// colour with the accent underline sliding under it; the row scrolls when it overflows.
pub fn strip(
    id: &'static str,
    label: &'static str,
    labels: &[&'static str],
    selected: usize,
    on_change: impl Fn(usize, &mut Window, &mut App) + 'static,
    cx: &App,
) -> AnyElement {
    let palette = Palette::of(cx);
    Tabs::new(id)
        .accessibility_label(label)
        .tabs(labels.iter().map(|l| TabItem::new(*l)))
        .selected(selected)
        .part(TabsPart::List, move |s| {
            s.border_b_1().border_color(palette.hairline)
        })
        .part(TabsPart::Tab, move |s| {
            s.h(px(53.))
                .px(px(16.))
                .flex_grow(1.)
                .font_weight(FontWeight::BOLD)
                .text_color(palette.muted)
        })
        .part_state(TabsPart::Tab, State::Selected, move |s| {
            s.text_color(palette.text)
        })
        .part(TabsPart::Indicator, move |s| {
            s.h(px(4.)).rounded_full().bg(palette.accent)
        })
        .on_change(on_change)
        .into_any_element()
}

/// X's search pill: a grey rounded field filling its column, a magnifier before the text.
fn pill(field: TextField, cx: &App) -> TextField {
    let palette = Palette::of(cx);
    field
        .placeholder("Search")
        .leading(move |_, _| {
            icon("search")
                .size(px(18.))
                .color(palette.muted)
                .into_any_element()
        })
        .part(TextFieldPart::Field, move |s| {
            s.w_full()
                .h(px(40.))
                .rounded_full()
                .bg(palette.raised)
                .border_color(palette.raised)
        })
        .part(TextFieldPart::Leading, |s| s.pl(px(14.)).pr(px(6.)))
        .part_state(TextFieldPart::Field, State::Focused, move |s| {
            s.bg(palette.ground).border_color(palette.accent)
        })
}

/// A round icon button, X's 36 px.
pub fn round_button(
    id: &'static str,
    glyph: &'static str,
    label: &'static str,
    cx: &App,
) -> parallax::gpui::Stateful<parallax::gpui::Div> {
    let palette = Palette::of(cx);
    div()
        .id(id)
        .role(Role::Button)
        .aria_label(label)
        .flex_none()
        .size(px(36.))
        .rounded_full()
        .flex()
        .items_center()
        .justify_center()
        .cursor_pointer()
        .hover(|s| s.bg(palette.raised_hover))
        .child(icon(glyph).size(px(20.)).color(palette.text))
}

/// A section title, X's 20 px extra bold.
fn heading(title: &'static str) -> AnyElement {
    div()
        .px(px(16.))
        .pt(px(12.))
        .pb(px(4.))
        .child(
            Text::body(title)
                .text_size(px(20.))
                .font_weight(FontWeight::EXTRA_BOLD),
        )
        .into_any_element()
}

fn divider(cx: &App) -> AnyElement {
    div()
        .h(px(1.))
        .bg(Palette::of(cx).hairline)
        .into_any_element()
}

/// A headline row: category, the headline, its post count, a picture at the end.
fn headline(
    app: &Entity<Paraphrase>,
    index: usize,
    category: &'static str,
    title: &'static str,
    posts: u32,
    cx: &App,
) -> AnyElement {
    let palette = Palette::of(cx);
    let store = app.read(cx).store.clone();
    let art = &store.social.topics[index % store.social.topics.len()].art;
    let live = category.ends_with("LIVE");
    let app = app.clone();
    div()
        .id(("headline", index))
        .role(Role::Link)
        .aria_label(title)
        .px(px(16.))
        .py(px(12.))
        .flex()
        .gap(px(12.))
        .cursor_pointer()
        .hover(|s| s.bg(palette.raised))
        .child(
            div()
                .flex_1()
                .min_w_0()
                .flex()
                .flex_col()
                .gap(px(2.))
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(6.))
                        .when(live, |c| {
                            c.child(div().size(px(8.)).rounded_full().bg(palette.like))
                        })
                        .child(Text::caption(category)),
                )
                .child(Text::body(title).font_weight(FontWeight::BOLD))
                .child(Text::caption(format!("{} posts", count(posts)))),
        )
        .child(
            img(art.image.clone())
                .flex_none()
                .size(px(68.))
                .rounded(px(12.))
                .object_fit(ObjectFit::Cover),
        )
        .on_click(move |_, window, cx| nav::push(&app, Route::Search(title.into()), window, cx))
        .into_any_element()
}

/// A media tile in the search's Media grid: square, opening the post.
fn media_tile(
    app: &Entity<Paraphrase>,
    post: PostId,
    index: usize,
    media: &Media,
    window: &mut Window,
    cx: &mut App,
) -> AnyElement {
    let app = app.clone();
    div()
        .id(("media-tile", post * 8 + index))
        .role(Role::Link)
        .aria_label("Open post")
        .h(px(140.))
        .overflow_hidden()
        .cursor_pointer()
        .child(post::tile(media, (post, index), window, cx))
        .on_click(move |_, window, cx| nav::push(&app, Route::Post(post), window, cx))
        .into_any_element()
}

/// Nothing found, as X says it.
fn empty(query: &str) -> AnyElement {
    div()
        .px(px(32.))
        .py(px(48.))
        .flex()
        .flex_col()
        .gap(px(8.))
        .child(
            Text::body(format!("No results for \"{query}\""))
                .text_size(px(31.))
                .font_weight(FontWeight::EXTRA_BOLD)
                .line_height(px(36.)),
        )
        .child(Text::muted(
            "Try searching for something else, or check your spelling.",
        ))
        .into_any_element()
}

/// Posts and people matching `query` (any case; a leading # or @ is optional).
fn matches(store: &Store, query: &str) -> (Vec<PostId>, Vec<UserId>) {
    let q = query.trim().trim_start_matches(['#', '@']).to_lowercase();
    let posts = store
        .for_you
        .iter()
        .copied()
        .filter(|id| store.post(*id).text.to_lowercase().contains(&q))
        .collect();
    let people = store
        .users
        .iter()
        .skip(1)
        .filter(|u| {
            [u.name, u.handle, u.bio]
                .iter()
                .any(|s| s.to_lowercase().contains(&q))
        })
        .map(|u| u.id)
        .collect();
    (posts, people)
}

/// A type-ahead option: a person with their avatar and handle, a recent search with a clock and ×, a trend.
fn option(
    app: &Entity<Paraphrase>,
    this: &WeakEntity<Explore>,
    item: &SelectItem,
    cx: &mut App,
) -> AnyElement {
    let palette = Palette::of(cx);
    let theme_muted = cx.theme().colors.muted_foreground;
    let user = item
        .value
        .strip_prefix("user:")
        .and_then(|n| n.parse::<UserId>().ok());
    let recent = item
        .value
        .strip_prefix("recent:")
        .and_then(|n| n.parse::<usize>().ok());
    let row = div().w_full().flex().items_center().gap(px(12.)).py(px(4.));
    match (user, recent) {
        (Some(user), _) => {
            let store = app.read(cx).store.clone();
            let person = store.user(user);
            row.child(
                Avatar::new()
                    .src(person.avatar.image.clone())
                    .size(AvatarSize::Custom(px(40.))),
            )
            .child(
                div()
                    .min_w_0()
                    .flex()
                    .flex_col()
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(2.))
                            .child(
                                Text::body(person.name)
                                    .font_weight(FontWeight::BOLD)
                                    .truncate(),
                            )
                            .children(post::badge(person.badge, cx)),
                    )
                    .child(Text::muted(format!("@{}", person.handle)).truncate()),
            )
            .into_any_element()
        }
        (None, Some(index)) => {
            let this = this.clone();
            row.child(icon("clock").size(px(20.)).color(theme_muted))
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .child(Text::body(item.label.clone()).truncate()),
                )
                .child(
                    div()
                        .id(ElementId::NamedInteger("forget".into(), index as u64))
                        .role(Role::Button)
                        .aria_label("Remove")
                        .size(px(28.))
                        .rounded_full()
                        .flex()
                        .items_center()
                        .justify_center()
                        .hover(|s| s.bg(palette.raised_hover))
                        .child(icon("x").size(px(16.)).color(palette.accent))
                        .on_click(move |_, window, cx| {
                            cx.stop_propagation();
                            this.update(cx, |this, cx| this.forget(index, window, cx))
                                .ok();
                        }),
                )
                .into_any_element()
        }
        (None, None) => row
            .child(icon("search").size(px(20.)).color(theme_muted))
            .child(
                div()
                    .min_w_0()
                    .flex()
                    .flex_col()
                    .child(
                        Text::body(item.label.clone())
                            .font_weight(FontWeight::BOLD)
                            .truncate(),
                    )
                    .children(
                        item.description
                            .clone()
                            .map(|d| Text::caption(d).truncate()),
                    ),
            )
            .into_any_element(),
    }
}
