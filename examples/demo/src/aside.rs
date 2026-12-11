//! The right column on wide windows (X on the web): the search pill, "Subscribe to Pro", "What's happening", "Who to
//! follow" and the footer links. Its rows (a trend, a person with the follow button) are shared with Explore.

use parallax::gpui::{
    AnyElement, App, ElementId, Entity, FontWeight, Hsla, InteractiveElement as _,
    IntoElement as _, ObjectFit, ParentElement as _, Role, SharedString,
    StatefulInteractiveElement as _, Styled as _, StyledImage as _, Window, div, img,
    prelude::FluentBuilder as _, px,
};
use parallax::icons::icon;
use parallax::motion::Spring;
use parallax::widgets::{ActiveTheme as _, ScrollView, Scrollbars, Text};
use parallax_style::layout_id::LayoutIdExt as _;
use parallax_style::transition::{Props, TransitionExt as _};

use crate::data::{UserId, count};
use crate::nav::{self, Place, Route};
use crate::post;
use crate::state::{Paraphrase, toast};
use crate::theme::Palette;

/// How a follow button shows: X's black "Follow", the outlined "Following", and "Unfollow" in red while hovered.
#[derive(Clone, Copy, PartialEq, Eq)]
enum FollowLook {
    Follow,
    Following,
    Unfollow,
}

impl FollowLook {
    /// (following, hovered) → look. Hover changes nothing until the person follows.
    fn of(following: bool, hovered: bool) -> Self {
        match (following, hovered) {
            (false, _) => FollowLook::Follow,
            (true, false) => FollowLook::Following,
            (true, true) => FollowLook::Unfollow,
        }
    }

    /// (label, fill, text, border) from the palette and the theme's danger red. To restyle a look: its arm.
    fn paint(self, p: &Palette, red: Hsla) -> (&'static str, Hsla, Hsla, Hsla) {
        match self {
            FollowLook::Follow => ("Follow", p.text, p.ground, p.text),
            FollowLook::Following => ("Following", p.ground, p.text, p.hairline),
            FollowLook::Unfollow => ("Unfollow", red.opacity(0.1), red, red.opacity(0.4)),
        }
    }
}

/// X's follow pill: it morphs between Follow, Following and (hovered) Unfollow, its colours and width animating.
pub fn follow_button(
    app: &Entity<Paraphrase>,
    scope: &'static str,
    user: UserId,
    window: &mut Window,
    cx: &mut App,
) -> AnyElement {
    let palette = Palette::of(cx);
    let following = app.read(cx).follows(user);
    let hovered = window.use_keyed_state((scope, user), cx, |_, _| false);
    let look = FollowLook::of(following, *hovered.read(cx));
    let (label, fill, ink, border) = look.paint(&palette, cx.theme().colors.danger);
    let app = app.clone();
    let pill = div()
        .id(ElementId::NamedInteger(scope.into(), user as u64))
        .role(Role::Button)
        .aria_label(label)
        .flex_none()
        .h(px(32.))
        .px(px(16.))
        .rounded_full()
        .flex()
        .items_center()
        .justify_center()
        .cursor_pointer()
        .bg(fill)
        .border_1()
        .border_color(border)
        .child(
            Text::body(label)
                .font_weight(FontWeight::BOLD)
                .text_color(ink),
        )
        .on_hover(move |on, _, cx| {
            hovered.update(cx, |h, cx| {
                *h = *on;
                cx.notify();
            })
        })
        .on_click(move |_, window, cx| {
            cx.stop_propagation();
            app.update(cx, |app, cx| app.toggle_follow(user, cx));
            if !following {
                toast("Following", window, cx);
            }
        })
        .transition(Props::COLORS, Spring::SNAPPY);
    // The pill's width springs as its label changes.
    div()
        .flex_none()
        .morph_layout(ElementId::NamedInteger(
            format!("{scope}-w").into(),
            user as u64,
        ))
        .child(pill)
        .into_any_element()
}

/// A person to follow: avatar, name and check, handle (and "Follows you"), their bio when `bio`, the follow pill.
pub fn person_row(
    app: &Entity<Paraphrase>,
    scope: &'static str,
    user: UserId,
    bio: bool,
    window: &mut Window,
    cx: &mut App,
) -> AnyElement {
    let palette = Palette::of(cx);
    let store = app.read(cx).store.clone();
    let person = store.user(user);
    let open = app.clone();
    div()
        .id(ElementId::NamedInteger(
            format!("{scope}-row").into(),
            user as u64,
        ))
        .px(px(16.))
        .py(px(12.))
        .flex()
        .gap(px(10.))
        .cursor_pointer()
        .hover(|s| s.bg(palette.raised))
        .child(post::avatar(app, user, px(40.), cx))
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
                        .gap(px(8.))
                        .child(
                            div()
                                .flex_1()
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
                                .child(
                                    div()
                                        .flex()
                                        .items_center()
                                        .gap(px(4.))
                                        .child(
                                            Text::muted(format!("@{}", person.handle)).truncate(),
                                        )
                                        .when(person.follows_you, |c| {
                                            c.child(
                                                div()
                                                    .flex_none()
                                                    .px(px(4.))
                                                    .rounded(px(4.))
                                                    .bg(palette.raised_hover)
                                                    .child(
                                                        Text::caption("Follows you")
                                                            .text_size(px(11.)),
                                                    ),
                                            )
                                        }),
                                ),
                        )
                        .child(follow_button(app, scope, user, window, cx)),
                )
                .when(bio, |c| c.child(Text::body(person.bio).pt(px(2.)))),
        )
        .on_click(move |_, window, cx| nav::push(&open, Route::Profile(user), window, cx))
        .into_any_element()
}

/// A trend as X lists it: "1 · Technology · Trending", the topic bold, the post count, a "…" on the right.
pub fn trend_row(
    app: &Entity<Paraphrase>,
    id: impl Into<ElementId>,
    rank: Option<usize>,
    category: &str,
    topic: &'static str,
    posts: u32,
    cx: &App,
) -> AnyElement {
    let palette = Palette::of(cx);
    let app = app.clone();
    let category = match rank {
        Some(n) => format!("{n} · {category}"),
        None => category.to_string(),
    };
    div()
        .id(id)
        .role(Role::Link)
        .aria_label(topic)
        .px(px(16.))
        .py(px(12.))
        .flex()
        .items_start()
        .cursor_pointer()
        .hover(|s| s.bg(palette.raised))
        .child(
            div()
                .flex_1()
                .min_w_0()
                .flex()
                .flex_col()
                .gap(px(2.))
                .child(Text::caption(category).truncate())
                .child(Text::body(topic).font_weight(FontWeight::BOLD).truncate())
                .child(Text::caption(format!("{} posts", count(posts)))),
        )
        .child(icon("ellipsis").size(px(18.)).color(palette.muted))
        .on_click(move |_, window, cx| nav::push(&app, Route::Search(topic.into()), window, cx))
        .into_any_element()
}

/// The footer's links, as X's: small, muted, wrapping. To add a link: a row.
const FOOTER: [&str; 7] = [
    "Terms of Service",
    "Privacy Policy",
    "Cookie Policy",
    "Accessibility",
    "Ads info",
    "More ···",
    "© 2026 Paraphrase · Made with Parallax",
];

pub fn aside(app: &Entity<Paraphrase>, window: &mut Window, cx: &mut App) -> AnyElement {
    let palette = Palette::of(cx);
    let store = app.read(cx).store.clone();
    let card = |title: &'static str| {
        div()
            .rounded(px(16.))
            .border_1()
            .border_color(palette.hairline)
            .overflow_hidden()
            .flex()
            .flex_col()
            .child(
                div().px(px(16.)).py(px(12.)).child(
                    Text::body(title)
                        .text_size(px(20.))
                        .font_weight(FontWeight::EXTRA_BOLD),
                ),
            )
    };
    let more = |id: &'static str, place: Place| {
        let app = app.clone();
        div()
            .id(id)
            .role(Role::Link)
            .px(px(16.))
            .py(px(16.))
            .cursor_pointer()
            .hover(|s| s.bg(palette.raised))
            .child(Text::body("Show more").text_color(palette.accent))
            .on_click(move |_, window, cx| nav::open(&app, place, window, cx))
    };
    // X leads "What's happening" with a live event and its picture.
    let live = store.social.spotlight.first().map(|spot| {
        let app = app.clone();
        div()
            .id("aside-live")
            .role(Role::Link)
            .aria_label(spot.title)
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
                    .child(Text::caption(spot.category))
                    .child(Text::body(spot.title).font_weight(FontWeight::BOLD)),
            )
            .child(
                img(spot.art.image.clone())
                    .flex_none()
                    .w(px(80.))
                    .h(px(80.))
                    .rounded(px(12.))
                    .object_fit(ObjectFit::Cover),
            )
            .on_click(move |_, window, cx| nav::open(&app, Place::Explore, window, cx))
    });
    let trends: Vec<AnyElement> = store
        .trends
        .iter()
        .take(4)
        .enumerate()
        .map(|(i, t)| {
            trend_row(
                app,
                ("aside-trend", i),
                None,
                t.category,
                t.topic,
                t.posts,
                cx,
            )
        })
        .collect();
    let people: Vec<AnyElement> = store
        .who_to_follow(3)
        .into_iter()
        .map(|id| person_row(app, "aside-follow", id, false, window, cx))
        .collect();
    let search = {
        let app = app.clone();
        div()
            .id("aside-search")
            .role(Role::SearchInput)
            .aria_label("Search")
            .h(px(42.))
            .px(px(16.))
            .rounded_full()
            .bg(palette.raised)
            .border_1()
            .border_color(palette.raised)
            .flex()
            .items_center()
            .gap(px(12.))
            .cursor_pointer()
            .hover(|s| s.border_color(palette.accent))
            .child(icon("search").size(px(18.)).color(palette.muted))
            .child(Text::muted("Search"))
            .on_click(move |_, window, cx| nav::open(&app, Place::Explore, window, cx))
    };
    let pro = {
        let app = app.clone();
        div()
            .rounded(px(16.))
            .border_1()
            .border_color(palette.hairline)
            .px(px(16.))
            .py(px(12.))
            .flex()
            .flex_col()
            .gap(px(8.))
            .child(
                Text::body("Subscribe to Pro")
                    .text_size(px(20.))
                    .font_weight(FontWeight::EXTRA_BOLD),
            )
            .child(Text::body(
                "Subscribe to unlock new features and, if eligible, earn a share of what your posts make.",
            ))
            .child(
                div()
                    .id("aside-pro")
                    .role(Role::Button)
                    .aria_label("Subscribe")
                    .self_start()
                    .h(px(36.))
                    .px(px(16.))
                    .rounded_full()
                    .bg(palette.accent)
                    .flex()
                    .items_center()
                    .cursor_pointer()
                    .hover(|s| s.opacity(0.9))
                    .child(
                        Text::body("Subscribe")
                            .font_weight(FontWeight::BOLD)
                            .text_color(palette.on_accent),
                    )
                    .on_click(move |_, window, cx| nav::open(&app, Place::Money, window, cx)),
            )
    };
    let footer = FOOTER.iter().enumerate().map(|(i, label)| {
        div()
            .id(("footer", i))
            .role(Role::Link)
            .cursor_pointer()
            .hover(|s| s.underline())
            .child(Text::caption(SharedString::from(*label)).text_size(px(13.)))
    });
    ScrollView::new("aside")
        .accessibility_label("What's happening")
        .scrollbar(Scrollbars::Hidden)
        .size_full()
        .child(
            div()
                .pb(px(32.))
                .flex()
                .flex_col()
                .gap(px(16.))
                // X's search row is as tall as the feed's tab row (53), the pill in its middle, so the two read as one
                // top line.
                .child(
                    div()
                        .h(px(53.))
                        .flex()
                        .items_center()
                        .child(search.flex_1()),
                )
                .child(pro)
                .child(
                    card("What's happening")
                        .children(live)
                        .children(trends)
                        .child(more("trends-more", Place::Explore)),
                )
                .child(
                    card("Who to follow")
                        .children(people)
                        .child(more("people-more", Place::Explore)),
                )
                .child(
                    div()
                        .px(px(16.))
                        .flex()
                        .flex_wrap()
                        .gap_x(px(12.))
                        .gap_y(px(4.))
                        .children(footer),
                ),
        )
        .into_any_element()
}
