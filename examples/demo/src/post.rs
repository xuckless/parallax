//! The post: the feed's row and the detail page's large form, at X's density. A 40 px avatar, the name with its
//! check, `@handle · 3h`, the text with accent tags, mentions and links, then the media grid, a quoted post, a poll
//! or a link card, and the action row (reply, repost, like, views, bookmark, share) whose like pops and turns pink.
//!
//! Tap the row: the post's page. Tap the avatar or a mention: the profile. Tap a tag: a search. Tap media: the
//! viewer. The "…" button and a long press (or right click) on the row open the post's menu; a long press lifts
//! the row as its preview. Share goes through the OS share sheet (parallax-system).
//!
//! Pictures are real AVIF / HDR files picked for the size they draw at (src/art.rs): avatars for the densest
//! screens, media for the feed column's width.

use std::ops::Range;

use parallax::gpui::{
    AnyElement, App, ClipboardItem, Corners, ElementId, Entity, FontWeight, HighlightStyle, Hsla,
    InteractiveElement as _, InteractiveText, IntoElement as _, ObjectFit, ParentElement as _,
    Pixels, Role, StatefulInteractiveElement as _, Styled as _, StyledImage as _, StyledText,
    Window, div, img, prelude::FluentBuilder as _, px, relative,
};
use parallax::icons::icon;
use parallax::motion::Spring;
use parallax::prelude::{AnimateExt as _, Chain as _, ImplicitExt as _};
use parallax::widgets::{
    ActiveTheme as _, Avatar, AvatarSize, Button, ButtonVariant, ContextMenu, DropdownMenu,
    MenuBuilder as _, MenuItem, PreviewOn, Text, TypeStyle,
};
use parallax_style::choreo::{KeyframesExt as _, keyframes};
use parallax_system::{Share, ShareOutcome};

use crate::art::{self, Encoding, Fit};
use crate::data::{Badge, Media, Post, PostId, count};
use crate::nav::{self, Route};
use crate::state::{Paraphrase, Reaction, toast};
use crate::theme::{Palette, typeset};

/// How big a post draws: a feed row or the detail page's head.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Size {
    Row,
    Detail,
}

/// What joins a row to the next: X draws a hairline between feed rows and a line from avatar to avatar down a
/// thread.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Join {
    Hairline,
    Thread,
}

/// A post as a feed row, hairline below.
pub fn row(app: &Entity<Paraphrase>, id: PostId, window: &mut Window, cx: &mut App) -> AnyElement {
    joined(app, id, Join::Hairline, window, cx)
}

/// A post above the one a page is about (the thread it replies to): its avatar's line runs down to the next.
pub fn parent(
    app: &Entity<Paraphrase>,
    id: PostId,
    window: &mut Window,
    cx: &mut App,
) -> AnyElement {
    joined(app, id, Join::Thread, window, cx)
}

fn joined(
    app: &Entity<Paraphrase>,
    id: PostId,
    join: Join,
    window: &mut Window,
    cx: &mut App,
) -> AnyElement {
    let palette = Palette::of(cx);
    let store = app.read(cx).store.clone();
    let post = store.post(id);
    let author = store.user(post.author);
    let open = {
        let app = app.clone();
        move |_: &parallax::gpui::ClickEvent, window: &mut Window, cx: &mut App| {
            nav::push(&app, Route::Post(id), window, cx)
        }
    };
    let body = div()
        .id(("post", id))
        .role(Role::Article)
        .aria_label(format!("{}: {}", author.name, post.text))
        .flex()
        .gap(px(8.))
        .px(px(16.))
        .pt(px(12.))
        .pb(px(4.))
        .when(join == Join::Hairline, |b| {
            b.border_b_1().border_color(palette.hairline)
        })
        .cursor_pointer()
        .hover(|s| s.bg(palette.raised))
        .on_click(open)
        .child(
            div()
                .flex_none()
                .flex()
                .flex_col()
                .items_center()
                .child(avatar(app, post.author, px(40.), cx))
                .when(join == Join::Thread, |c| {
                    c.child(
                        div()
                            .mt(px(4.))
                            .mb(px(-16.))
                            .w(px(2.))
                            .flex_1()
                            .bg(palette.hairline),
                    )
                }),
        )
        .child(
            div()
                .flex_1()
                .min_w_0()
                .flex()
                .flex_col()
                .child(byline(app, post, true, cx))
                .child(
                    div()
                        .mt(px(2.))
                        .child(rich(app, post, cx.theme().text.body, cx)),
                )
                .children(attachments(app, post, window, cx))
                .child(actions(app, id, Size::Row, palette.muted, window, cx)),
        );
    ContextMenu::new(("post-menu", id))
        .accessibility_label("Post actions")
        .preview_on(PreviewOn::TouchAndMouse)
        .items(menu(app, id, cx))
        .child(body.bg(palette.ground))
        .into_any_element()
}

/// The detail page's head: the post large, its full time and views, and the action row with counts.
pub fn detail(
    app: &Entity<Paraphrase>,
    id: PostId,
    window: &mut Window,
    cx: &mut App,
) -> AnyElement {
    let palette = Palette::of(cx);
    let state = app.read(cx);
    let store = state.store.clone();
    let post = store.post(id);
    let author = store.user(post.author);
    let following = state.follows(post.author);
    let mine = post.author == store.me;
    let follow = (!mine).then(|| {
        let (app, user) = (app.clone(), post.author);
        div()
            .id("follow")
            .role(Role::Button)
            .aria_label(if following { "Following" } else { "Follow" })
            .px(px(16.))
            .h(px(32.))
            .rounded_full()
            .flex()
            .items_center()
            .cursor_pointer()
            .map(|b| match following {
                true => b.border_1().border_color(palette.hairline),
                false => b.bg(palette.text),
            })
            .child(
                Text::body(if following { "Following" } else { "Follow" })
                    .font_weight(FontWeight::BOLD)
                    .text_color(if following {
                        palette.text
                    } else {
                        palette.ground
                    }),
            )
            .on_click(move |_, _, cx| app.update(cx, |app, cx| app.toggle_follow(user, cx)))
    });
    // X's detail text: 17 px on 24 px lines, the body's weight.
    let big = TypeStyle::new(17., cx.theme().text.body.weight, 24. / 17.);
    div()
        .id(("detail", id))
        .role(Role::Article)
        .px(px(16.))
        .pt(px(12.))
        .flex()
        .flex_col()
        .child(
            div()
                .flex()
                .items_center()
                .gap(px(8.))
                .child(avatar(app, post.author, px(40.), cx))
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
                                    Text::body(author.name)
                                        .font_weight(FontWeight::BOLD)
                                        .truncate(),
                                )
                                .children(badge(author.badge, cx)),
                        )
                        .child(Text::muted(format!("@{}", author.handle)).truncate()),
                )
                .children(follow)
                .child(more(app, id, cx)),
        )
        .child(div().mt(px(12.)).child(rich(app, post, big, cx)))
        .children(attachments(app, post, window, cx))
        .child(
            div()
                .flex()
                .items_center()
                .gap(px(4.))
                .py(px(16.))
                .child(Text::muted(format!(
                    "{} · Dec 11, 2026 · ",
                    clock(post.minutes)
                )))
                .child(Text::body(count(post.counts.views)).font_weight(FontWeight::BOLD))
                .child(Text::muted("Views")),
        )
        .child(
            div()
                .border_t_1()
                .border_b_1()
                .border_color(palette.hairline)
                .child(actions(app, id, Size::Detail, palette.muted, window, cx)),
        )
        .into_any_element()
}

/// "4:20 PM" for a post `minutes` old, as if it is 11:00 PM now.
fn clock(minutes: u32) -> String {
    let at = (23 * 60 + 24 * 60 - minutes % (24 * 60)) % (24 * 60);
    let (h, m) = (at / 60, at % 60);
    let half = if h < 12 { "AM" } else { "PM" };
    format!("{}:{m:02} {half}", (h + 11) % 12 + 1)
}

/// The densest screen scale Paraphrase runs on (iPhones' 3×). Avatars are drawn without a window at hand, so their
/// file is picked for it: the 96 and 200 px renditions are small either way.
const DENSEST: f32 = 3.;

/// A person's avatar `size` round; tap it for their profile.
pub fn avatar(
    app: &Entity<Paraphrase>,
    user: usize,
    size: parallax::gpui::Pixels,
    cx: &App,
) -> AnyElement {
    let store = app.read(cx).store.clone();
    let person = store.user(user);
    let file = person
        .avatar
        .pick(Encoding::Avif, f32::from(size) * DENSEST)
        .unwrap_or_else(|| person.avatar.image.clone());
    let app = app.clone();
    div()
        .id(("avatar", user))
        .flex_none()
        .cursor_pointer()
        .child(
            Avatar::new()
                .src(file)
                .size(AvatarSize::Custom(size))
                .accessibility_label(person.name),
        )
        .on_click(move |_, window, cx| {
            cx.stop_propagation();
            nav::push(&app, Route::Profile(user), window, cx)
        })
        .into_any_element()
}

/// The check beside a name, by kind: a filled disc with a tick.
pub fn badge(kind: Badge, cx: &App) -> Option<AnyElement> {
    let palette = Palette::of(cx);
    let colour = match kind {
        Badge::None => return None,
        Badge::Accent => palette.accent,
        Badge::Gold => palette.gold,
        Badge::Grey => palette.muted,
    };
    Some(
        div()
            .flex_none()
            .size(px(16.))
            .rounded_full()
            .bg(colour)
            .flex()
            .items_center()
            .justify_center()
            .child(
                icon("check")
                    .size(px(11.))
                    .stroke(3.4)
                    .color(palette.on_accent),
            )
            .into_any_element(),
    )
}

/// Name, check, `@handle · 3h` and (on a row) the "…" menu.
fn byline(app: &Entity<Paraphrase>, post: &Post, with_menu: bool, cx: &App) -> AnyElement {
    let store = app.read(cx).store.clone();
    let author = store.user(post.author);
    div()
        .flex()
        .items_center()
        .gap(px(4.))
        .child(
            div()
                .flex_1()
                .min_w_0()
                .flex()
                .items_center()
                .gap(px(2.))
                .child(
                    Text::body(author.name)
                        .font_weight(FontWeight::BOLD)
                        .truncate(),
                )
                .children(badge(author.badge, cx))
                .child(
                    Text::muted(format!(
                        "@{} · {}",
                        author.handle,
                        crate::data::ago(post.minutes)
                    ))
                    .ml(px(2.))
                    .min_w_0()
                    .truncate(),
                ),
        )
        .when(with_menu, |b| b.child(more(app, post.id, cx)))
        .into_any_element()
}

/// The "…" button: the post's menu.
fn more(app: &Entity<Paraphrase>, id: PostId, cx: &App) -> AnyElement {
    let palette = Palette::of(cx);
    div()
        .id(("more-wrap", id))
        // A press on the button never opens the post.
        .on_click(|_, _, cx| cx.stop_propagation())
        .child(
            DropdownMenu::new(("more", id))
                .accessibility_label("More")
                .trigger(
                    Button::new(("more-button", id))
                        .variant(ButtonVariant::Ghost)
                        .accessibility_label("More")
                        .icon(icon("ellipsis").size(px(18.)).color(palette.muted)),
                )
                .items(menu(app, id, cx)),
        )
        .into_any_element()
}

/// An entry of the post's menu. To add one: a variant, a row in `MENU` and its arms in `menu`.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Entry {
    NotInterested,
    Follow,
    Mute,
    Block,
    Report,
    CopyLink,
}

/// (entry, icon, whether it is destructive), in menu order; a `None` row is a separator.
const MENU: [Option<(Entry, &str, bool)>; 7] = [
    Some((Entry::NotInterested, "frown", false)),
    Some((Entry::Follow, "user-plus", false)),
    Some((Entry::Mute, "volume-x", false)),
    Some((Entry::Block, "ban", true)),
    Some((Entry::Report, "flag", true)),
    None,
    Some((Entry::CopyLink, "link", false)),
];

/// The post's public link.
pub fn link(app: &Entity<Paraphrase>, id: PostId, cx: &App) -> String {
    let store = &app.read(cx).store;
    let handle = store.user(store.post(id).author).handle;
    format!("https://paraphrase.example/{handle}/status/{id}")
}

/// The post's menu rows: what to do about it or its author; each answers with a toast.
fn menu(app: &Entity<Paraphrase>, id: PostId, cx: &App) -> Vec<MenuItem> {
    let state = app.read(cx);
    let author = state.store.post(id).author;
    let handle = state.store.user(author).handle;
    let following = state.follows(author);
    let mine = author == state.store.me;
    MENU.iter()
        .filter(|row| {
            !mine
                || !matches!(
                    row,
                    Some((Entry::Follow | Entry::Mute | Entry::Block, _, _))
                )
        })
        .map(|row| {
            let Some((entry, glyph, danger)) = *row else {
                return MenuItem::separator();
            };
            let label = match (entry, following) {
                (Entry::NotInterested, _) => "Not interested in this post".to_string(),
                (Entry::Follow, false) => format!("Follow @{handle}"),
                (Entry::Follow, true) => format!("Unfollow @{handle}"),
                (Entry::Mute, _) => format!("Mute @{handle}"),
                (Entry::Block, _) => format!("Block @{handle}"),
                (Entry::Report, _) => "Report post".to_string(),
                (Entry::CopyLink, _) => "Copy link".to_string(),
            };
            let app = app.clone();
            let item = MenuItem::new(label)
                .leading(move |_, cx| icon(glyph).size(px(18.)).color(Palette::of(cx).text))
                .on_select(move |window, cx| {
                    let said = match (entry, following) {
                        (Entry::NotInterested, _) => {
                            "Thanks. You'll see fewer posts like this.".to_string()
                        }
                        (Entry::Follow, _) => {
                            app.update(cx, |app, cx| app.toggle_follow(author, cx));
                            format!(
                                "You {} @{handle}",
                                if following { "unfollowed" } else { "followed" }
                            )
                        }
                        (Entry::Mute, _) => {
                            format!("You muted @{handle}. Their posts won't show here.")
                        }
                        (Entry::Block, _) => format!("You blocked @{handle}"),
                        (Entry::Report, _) => "Thanks for letting us know".to_string(),
                        (Entry::CopyLink, _) => {
                            cx.write_clipboard(
                                parallax::gpui::ClipboardKind::Standard,
                                ClipboardItem::new_string(link(&app, id, cx)),
                            );
                            "Copied to clipboard".to_string()
                        }
                    };
                    toast(said, window, cx);
                });
            match danger {
                true => item.danger(),
                false => item,
            }
        })
        .collect()
}

/// Shares the post through the OS share sheet; where there is none, its link is copied.
pub fn share(app: &Entity<Paraphrase>, id: PostId, window: &mut Window, cx: &mut App) {
    let url = link(app, id, cx);
    let text = app.read(cx).store.post(id).text;
    let task = parallax_system::share(window, cx, Share::new().url(url.clone()).text(text));
    window
        .spawn(cx, async move |cx| {
            let said = match task.await {
                Ok(ShareOutcome::Shared { .. }) => Some("Shared"),
                Ok(ShareOutcome::Copied) => Some("Link copied"),
                Ok(ShareOutcome::Dismissed) => None,
                // ShareOutcome may grow; an unknown answer says nothing.
                Ok(_) => None,
                Err(error) => {
                    log::info!("paraphrase: no share sheet ({error}); copying the link");
                    cx.update(|_, cx| {
                        cx.write_clipboard(
                            parallax::gpui::ClipboardKind::Standard,
                            ClipboardItem::new_string(url),
                        )
                    })
                    .ok();
                    Some("Link copied")
                }
            };
            if let Some(said) = said {
                cx.update(|window, cx| toast(said, window, cx)).ok();
            }
        })
        .detach();
}

/// What a word of post text is.
#[derive(Clone, Copy)]
enum Token {
    Tag,
    Mention,
    Link,
}

/// The text's tags, mentions and links, by byte range. Words are split on whitespace, trailing punctuation dropped.
fn tokens(text: &str) -> Vec<(Range<usize>, Token)> {
    let mut out = Vec::new();
    let mut start = None;
    for (i, ch) in text.char_indices().chain([(text.len(), ' ')]) {
        match (ch.is_whitespace(), start) {
            (false, None) => start = Some(i),
            (true, Some(s)) => {
                let word = text[s..i].trim_end_matches(['.', ',', '!', '?', ':', ';', ')']);
                let range = s..s + word.len();
                let kind = match word.chars().next() {
                    Some('#') if word.len() > 1 => Some(Token::Tag),
                    Some('@') if word.len() > 1 => Some(Token::Mention),
                    _ if word.contains('.')
                        && !word.ends_with('.')
                        && word.len() > 6
                        && !word.contains('`') =>
                    {
                        Some(Token::Link)
                    }
                    _ => None,
                };
                if let Some(kind) = kind {
                    out.push((range, kind));
                }
                start = None;
            }
            _ => {}
        }
    }
    out
}

/// The post's text in `role`, tags, mentions and links in the accent and tappable.
fn rich(app: &Entity<Paraphrase>, post: &Post, role: TypeStyle, cx: &App) -> AnyElement {
    rich_text(app, ("text", post.id), post.text, role, cx)
}

/// `text` in `role` with its tags, mentions and links in the accent, each tappable: a tag searches, a mention opens
/// the profile, a link says it opens. Posts and bios use it; `id` must be unique in the window.
pub fn rich_text(
    app: &Entity<Paraphrase>,
    id: impl Into<ElementId>,
    text: &'static str,
    role: TypeStyle,
    cx: &App,
) -> AnyElement {
    let palette = Palette::of(cx);
    let found = tokens(text);
    let highlights = found.iter().map(|(range, _)| {
        (
            range.clone(),
            HighlightStyle {
                color: Some(palette.accent),
                ..Default::default()
            },
        )
    });
    let styled = StyledText::new(text).with_highlights(highlights);
    let ranges: Vec<Range<usize>> = found.iter().map(|(r, _)| r.clone()).collect();
    let app = app.clone();
    let interactive = InteractiveText::new(id, styled).on_click(ranges, move |ix, window, cx| {
        let Some((range, kind)) = found.get(ix).cloned() else {
            return;
        };
        let word = &text[range];
        let store = app.read(cx).store.clone();
        let route = match kind {
            Token::Tag => Route::Search(word.to_string().into()),
            Token::Mention => {
                let handle = word.trim_start_matches('@');
                match store.users.iter().find(|u| u.handle == handle) {
                    Some(user) => Route::Profile(user.id),
                    None => Route::Search(word.to_string().into()),
                }
            }
            Token::Link => {
                toast(format!("Opening {word}"), window, cx);
                return;
            }
        };
        nav::push(&app, route, window, cx);
    });
    typeset(div().text_color(palette.text), role, cx)
        .child(interactive)
        .into_any_element()
}

/// The media grid, the quoted post, the poll and the link card, each with its gap above.
fn attachments(
    app: &Entity<Paraphrase>,
    post: &Post,
    window: &mut Window,
    cx: &mut App,
) -> Vec<AnyElement> {
    let mut out = Vec::new();
    if !post.media.is_empty() {
        out.push(grid(app, post.id, &post.media, window, cx));
    }
    if let Some(quoted) = post.quote {
        out.push(quote(app, quoted, cx));
    }
    if post.poll.is_some() {
        out.push(poll(post, window, cx));
    }
    if let Some(link) = &post.link {
        let palette = Palette::of(cx);
        out.push(
            div()
                .mt(px(12.))
                .flex()
                .flex_col()
                .gap(px(4.))
                .child(
                    div()
                        .relative()
                        .w_full()
                        .aspect_ratio(link.art.aspect)
                        .rounded(px(16.))
                        .overflow_hidden()
                        .border_1()
                        .border_color(palette.hairline)
                        .child(
                            img(link.art.image.clone())
                                .size_full()
                                .object_fit(ObjectFit::Cover),
                        )
                        .child(
                            div()
                                .absolute()
                                .left(px(12.))
                                .right(px(12.))
                                .bottom(px(12.))
                                .flex()
                                .child(
                                    div()
                                        .px(px(6.))
                                        .py(px(2.))
                                        .rounded(px(4.))
                                        .bg(palette.scrim)
                                        .child(
                                            Text::caption(link.title)
                                                .text_color(palette.on_media)
                                                .truncate(),
                                        ),
                                ),
                        ),
                )
                .child(Text::caption(format!("From {}", link.domain)))
                .into_any_element(),
        );
    }
    out
}

/// X's media grid: one item at its own aspect (clamped), two side by side, three as one tall and two stacked, four in
/// a square grid; 16 px corners, a hairline, 2 px gaps.
/// Which corners of the grid each tile owns (top left, top right, bottom left, bottom right), by tile count, tiles
/// in order: one fills; two side by side; three = one left, two stacked right; four = two columns of two.
const ROUND: [[[bool; 4]; 4]; 4] = [
    [[true; 4], [false; 4], [false; 4], [false; 4]],
    [
        [true, false, true, false],
        [false, true, false, true],
        [false; 4],
        [false; 4],
    ],
    [
        [true, false, true, false],
        [false, true, false, false],
        [false, false, false, true],
        [false; 4],
    ],
    [
        [true, false, false, false],
        [false, false, true, false],
        [false, true, false, false],
        [false, false, false, true],
    ],
];

/// The grid's corner radius inside its hairline border.
const GRID_RADIUS: f32 = 15.;
/// X's tallest single media item in the feed, logical px.
const MEDIA_MAX_HEIGHT: f32 = 510.;

fn grid(
    app: &Entity<Paraphrase>,
    post: PostId,
    media: &[Media],
    window: &mut Window,
    cx: &mut App,
) -> AnyElement {
    let palette = Palette::of(cx);
    let column_width = media_width(window);
    // Each tile's width: the column, halved when the grid has two columns.
    let width = column_width / if media.len() > 1 { 2. } else { 1. };
    // The item's own aspect (clamped), and the grid's: as wide as the column, never taller than X's 510, so a portrait
    // item sits letterboxed on black in the middle rather than narrowing the grid.
    let aspect = match media {
        [Media::Image(picture)] | [Media::Hdr(picture, _)] => picture.aspect.clamp(0.75, 16. / 9.),
        [Media::Video(_)] => 4. / 5.,
        [Media::Motion(_)] => 16. / 9.,
        _ => 16. / 9.,
    };
    let frame = aspect.max(f32::from(column_width) / MEDIA_MAX_HEIGHT);
    let fit = match media.len() == 1 && aspect < frame {
        true => Fit::Contain,
        false => Fit::Cover,
    };
    let mut tiles: Vec<AnyElement> = media
        .iter()
        .enumerate()
        .map(|(index, item)| {
            let app = app.clone();
            let owns = ROUND[media.len().clamp(1, 4) - 1][index.min(3)];
            let radius = |own: bool| if own { px(GRID_RADIUS) } else { px(0.) };
            let corners = Corners {
                top_left: radius(owns[0]),
                top_right: radius(owns[1]),
                bottom_left: radius(owns[2]),
                bottom_right: radius(owns[3]),
            };
            div()
                .id(("media", post * 8 + index))
                .relative()
                .flex_1()
                .min_w_0()
                .min_h_0()
                .overflow_hidden()
                .cursor_pointer()
                .child(cell(item, (post, index), width, corners, fit, window, cx))
                .on_click(move |_, window, cx| {
                    cx.stop_propagation();
                    nav::push(&app, Route::Media { post, index }, window, cx)
                })
                .into_any_element()
        })
        .collect();
    let column = |children: Vec<AnyElement>| {
        div()
            .flex_1()
            .min_w_0()
            .flex()
            .flex_col()
            .gap(px(2.))
            .children(children)
    };
    let body = match tiles.len() {
        0 | 1 => div().size_full().flex().children(tiles),
        2 => div().size_full().flex().gap(px(2.)).children(tiles),
        3 => {
            let right = tiles.split_off(1);
            div()
                .size_full()
                .flex()
                .gap(px(2.))
                .children(tiles)
                .child(column(right))
        }
        _ => {
            let right = tiles.split_off(2);
            div()
                .size_full()
                .flex()
                .gap(px(2.))
                .child(column(tiles))
                .child(column(right))
        }
    };
    div()
        .mt(px(12.))
        .w_full()
        .aspect_ratio(frame)
        .rounded(px(GRID_RADIUS + 1.))
        .overflow_hidden()
        .border_1()
        .border_color(palette.hairline)
        .bg(palette.letterbox)
        .child(body)
        .into_any_element()
}

/// The feed's media column (logical px): the window up to X's 600 px timeline, less the avatar's gutter.
pub fn media_width(window: &Window) -> Pixels {
    (window.viewport_size().width.min(px(600.)) - px(72.)).max(px(120.))
}

/// One media item filling a tile of the feed's column width.
pub fn tile(media: &Media, key: (PostId, usize), window: &mut Window, cx: &mut App) -> AnyElement {
    cell(
        media,
        key,
        media_width(window),
        Corners::default(),
        Fit::Cover,
        window,
        cx,
    )
}

/// One media item filling its tile, `width` wide: the photo, the HDR photo with its chip, the video player, the
/// motion loop with its GIF chip. `Fit::Contain` letterboxes a portrait item in the middle of its tile.
fn cell(
    media: &Media,
    key: (PostId, usize),
    width: Pixels,
    corners: Corners<Pixels>,
    fit: Fit,
    window: &mut Window,
    cx: &mut App,
) -> AnyElement {
    let palette = Palette::of(cx);
    let chip = |label: &'static str| {
        div()
            .absolute()
            .left(px(8.))
            .bottom(px(8.))
            .px(px(5.))
            .rounded(px(4.))
            .bg(palette.scrim)
            .child(
                Text::caption(label)
                    .font_weight(FontWeight::BOLD)
                    .text_color(palette.on_media),
            )
    };
    let id = ElementId::from(("tile", key.0 * 8 + key.1));
    match media {
        Media::Image(picture) => {
            art::picture(id, picture, Encoding::Avif, width, corners, fit, window, cx)
        }
        Media::Hdr(picture, encoding) => div()
            .relative()
            .size_full()
            .child(art::picture(
                id, picture, *encoding, width, corners, fit, window, cx,
            ))
            .child(chip("HDR"))
            .into_any_element(),
        Media::Video(clip) => match fit {
            Fit::Cover => crate::video::player(id, clip),
            // The clip's own 4:5 in the middle of the tile, as the viewer holds it.
            Fit::Contain => div()
                .size_full()
                .flex()
                .justify_center()
                .child(
                    div()
                        .h_full()
                        .aspect_ratio(4. / 5.)
                        .child(crate::video::player(id, clip)),
                )
                .into_any_element(),
        },
        Media::Motion(motion) => div()
            .relative()
            .size_full()
            .child(art::motion(id, *motion))
            .child(chip("GIF"))
            .into_any_element(),
    }
}

/// A quoted post: a bordered card with a small byline, the text and its first picture.
fn quote(app: &Entity<Paraphrase>, id: PostId, cx: &App) -> AnyElement {
    let palette = Palette::of(cx);
    let store = app.read(cx).store.clone();
    let post = store.post(id);
    let author = store.user(post.author);
    let open = app.clone();
    let thumb = post.media.iter().find_map(|m| match m {
        Media::Image(picture) | Media::Hdr(picture, _) => Some(picture.image.clone()),
        Media::Video(clip) => Some(clip.poster.image.clone()),
        Media::Motion(_) => None,
    });
    div()
        .id(("quote", id))
        .mt(px(12.))
        .rounded(px(16.))
        .border_1()
        .border_color(palette.hairline)
        .overflow_hidden()
        .cursor_pointer()
        .hover(|s| s.bg(palette.raised_hover))
        .on_click(move |_, window, cx| {
            cx.stop_propagation();
            nav::push(&open, Route::Post(id), window, cx)
        })
        .child(
            div()
                .p(px(12.))
                .flex()
                .flex_col()
                .gap(px(4.))
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(4.))
                        .child(
                            img(author
                                .avatar
                                .pick(Encoding::Avif, 20. * DENSEST)
                                .unwrap_or_else(|| author.avatar.image.clone()))
                            .size(px(20.))
                            .rounded_full(),
                        )
                        .child(
                            Text::body(author.name)
                                .font_weight(FontWeight::BOLD)
                                .truncate(),
                        )
                        .children(badge(author.badge, cx))
                        .child(
                            Text::muted(format!(
                                "@{} · {}",
                                author.handle,
                                crate::data::ago(post.minutes)
                            ))
                            .min_w_0()
                            .truncate(),
                        ),
                )
                .child(Text::body(post.text)),
        )
        .children(thumb.map(|image| {
            img(image)
                .w_full()
                .aspect_ratio(16. / 9.)
                .object_fit(ObjectFit::Cover)
        }))
        .into_any_element()
}

/// The poll's results: a bar per option (the leader in the accent), its share, and the votes and status.
fn poll(post: &Post, window: &mut Window, cx: &mut App) -> AnyElement {
    let palette = Palette::of(cx);
    let Some(poll) = &post.poll else {
        return div().into_any_element();
    };
    let total: u32 = poll.options.iter().map(|(_, v)| v).sum::<u32>().max(1);
    let lead = poll.options.iter().map(|(_, v)| *v).max().unwrap_or(0);
    let rows = poll.options.iter().enumerate().map(|(i, (label, votes))| {
        let share = *votes as f32 / total as f32;
        let shown = window.animated(("poll", post.id * 8 + i), share, Spring::GENTLE, cx);
        let leads = *votes == lead;
        div()
            .relative()
            .h(px(32.))
            .flex()
            .items_center()
            .justify_between()
            .px(px(12.))
            .child(
                div()
                    .absolute()
                    .left_0()
                    .top_0()
                    .bottom_0()
                    .w(relative(shown.max(0.01)))
                    .rounded(px(6.))
                    .bg(if leads {
                        palette.accent.opacity(0.35)
                    } else {
                        palette.raised_hover
                    }),
            )
            .child(Text::body(*label).font_weight(if leads {
                FontWeight::BOLD
            } else {
                FontWeight::NORMAL
            }))
            .child(
                Text::body(format!("{:.0}%", share * 100.)).font_weight(if leads {
                    FontWeight::BOLD
                } else {
                    FontWeight::NORMAL
                }),
            )
    });
    div()
        .mt(px(12.))
        .flex()
        .flex_col()
        .gap(px(6.))
        .children(rows)
        .child(Text::caption(format!(
            "{} votes · {}",
            count(total),
            poll.status
        )))
        .into_any_element()
}

/// One action of the row: (what it is, icon, accessible name). To add an action: a row and its arm in `actions`.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Action {
    Reply,
    Repost,
    Like,
    Views,
    Bookmark,
    Share,
}

const ACTIONS: [(Action, &str, &str); 6] = [
    (Action::Reply, "message-circle", "Reply"),
    (Action::Repost, "repeat-2", "Repost"),
    (Action::Like, "heart", "Like"),
    (Action::Views, "chart-no-axes-column", "Views"),
    (Action::Bookmark, "bookmark", "Bookmark"),
    (Action::Share, "share", "Share"),
];

/// The action row: icons with counts in `rest` (muted in a feed, white over the media viewer's photo); a like turns
/// pink and pops, a repost turns green, a bookmark the accent.
pub fn actions(
    app: &Entity<Paraphrase>,
    id: PostId,
    size: Size,
    rest: Hsla,
    window: &mut Window,
    cx: &mut App,
) -> AnyElement {
    let palette = Palette::of(cx);
    let state = app.read(cx);
    let views = state.store.post(id).counts.views;
    let replies = state.store.post(id).counts.replies;
    let glyph = match size {
        Size::Row => px(18.75),
        Size::Detail => px(22.),
    };
    let reaction = |action: Action| match action {
        Action::Repost => Some(Reaction::Repost),
        Action::Like => Some(Reaction::Like),
        Action::Bookmark => Some(Reaction::Bookmark),
        Action::Reply | Action::Views | Action::Share => None,
    };
    // (on, count) per action, read before the row is built (the counts animate through the window).
    let facts: Vec<(bool, u32)> = ACTIONS
        .iter()
        .map(|(action, _, _)| {
            let on = reaction(*action).is_some_and(|r| state.has(id, r));
            let number = match action {
                Action::Reply => replies,
                Action::Views => views,
                Action::Repost | Action::Like => {
                    reaction(*action).map_or(0, |r| state.count(id, r))
                }
                Action::Bookmark | Action::Share => 0,
            };
            (on, number)
        })
        .collect();
    let items: Vec<AnyElement> = ACTIONS
        .iter()
        .zip(facts)
        .map(|((action, name, label), (on, number))| {
            let tint = match (action, on) {
                (Action::Like, true) => palette.like,
                (Action::Repost, true) => palette.repost,
                (Action::Bookmark, true) => palette.accent,
                _ => rest,
            };
            let shown = window.animated(
                ("count", id * 8 + *action as usize),
                number as f32,
                Spring::SNAPPY,
                cx,
            );
            let glyph_el = icon(*name)
                .size(glyph)
                .stroke(if on { 2.4 } else { 1.8 })
                .color(tint);
            // The like pops when it turns on (a new chain id replays it).
            let glyph_el = match (action, on) {
                (Action::Like, true) => glyph_el
                    .animate(("like-pop", id))
                    .scale_keyframes(keyframes([(0., 1.), (0.35, 1.35), (0.7, 0.92), (1., 1.)]))
                    .duration(std::time::Duration::from_millis(420))
                    .into_any_element(),
                _ => glyph_el.into_any_element(),
            };
            let app = app.clone();
            let action = *action;
            div()
                .id(("action", id * 8 + action as usize))
                .role(Role::Button)
                .aria_label(*label)
                .flex()
                .items_center()
                .gap(px(2.))
                .cursor_pointer()
                .child(
                    div()
                        .size(px(34.))
                        .rounded_full()
                        .flex()
                        .items_center()
                        .justify_center()
                        .hover(move |s| s.bg(tint.opacity(0.1)))
                        .child(glyph_el),
                )
                .when(number > 0, |b| {
                    b.child(
                        Text::caption(count(shown.round() as u32))
                            .tabular()
                            .text_color(tint),
                    )
                })
                .on_click(move |_, window, cx| {
                    cx.stop_propagation();
                    match (action, reaction(action)) {
                        (_, Some(r)) => app.update(cx, |app, cx| app.toggle(id, r, cx)),
                        (Action::Reply, None) => nav::push(&app, Route::Post(id), window, cx),
                        (Action::Share, None) => share(&app, id, window, cx),
                        (Action::Views, None) | (_, None) => {}
                    }
                })
                .into_any_element()
        })
        .collect();
    let mut items = items.into_iter();
    let main: Vec<AnyElement> = items.by_ref().take(4).collect();
    div()
        .flex()
        .items_center()
        .justify_between()
        .ml(px(-8.))
        .py(px(match size {
            Size::Row => 0.,
            Size::Detail => 4.,
        }))
        .children(main)
        .child(div().flex().items_center().children(items))
        .into_any_element()
}
