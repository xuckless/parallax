//! Notifications, like X's: tabs All / Verified / Mentions; a row per like, repost, follow (a coloured glyph, the
//! faces of who did it, what they did, the post muted under it) or a reply and mention (shown as the post). New rows
//! are tinted until "Mark all as read"; a swipe dismisses a row and the rest close up (`List::animated_layout`); the
//! rows stagger in. The tab bar's badge is `Paraphrase::unread_notifications` (the shell draws it).

use std::collections::HashSet;
use std::time::Duration;

use parallax::gpui::{
    AnyElement, App, Context, Entity, FontWeight, HighlightStyle, Hsla, IntoElement,
    ParentElement as _, Render, StatefulInteractiveElement as _, Styled as _, StyledText, Window,
    div, prelude::FluentBuilder as _, px,
};
use parallax::icons::icon;
use parallax::prelude::{AnimateListExt as _, Chain as _};
use parallax::widgets::{
    ActiveTheme as _, Avatar, AvatarGroup, AvatarSize, List, ListPart, ListRow, ListSection,
    ListStyle, ScrollView, Separators, SwipeAction, Text,
};
use parallax_style::aliases::{DURATION_300, EASE_OUT};
use parallax_style::choreo::{StaggerChildrenExt as _, stagger};

use crate::data::{Badge, Notification, NotificationKind, UNREAD_MINUTES, ago};
use crate::nav::{self, Route};
use crate::post;
use crate::state::{Paraphrase, toast};
use crate::theme::{Palette, typeset};

/// A tab's filter. To add a tab: a variant, a row and its arm in `keeps`.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Filter {
    All,
    Verified,
    Mentions,
}

const FILTERS: [(&str, Filter); 3] = [
    ("All", Filter::All),
    ("Verified", Filter::Verified),
    ("Mentions", Filter::Mentions),
];

/// What replies and mentions say (the screen's own canned lines). To add one: a row.
const SAYS: [&str; 6] = [
    "this is exactly what I needed today, thank you",
    "ok the springs on this are unreal",
    "how did you get it to feel this native??",
    "bookmarking this for the team",
    "can you share the type ramp you used?",
    "shipping this on Friday. wish me luck",
];

pub struct Notifications {
    pub app: Entity<Paraphrase>,
    tab: usize,
    /// Rows swiped away, by their index in `store.notifications`.
    dismissed: HashSet<usize>,
}

impl Notifications {
    pub fn new(app: Entity<Paraphrase>, cx: &mut Context<Self>) -> Self {
        cx.observe(&app, |_, _, cx| cx.notify()).detach();
        Notifications {
            app,
            tab: 0,
            dismissed: HashSet::new(),
        }
    }
}

/// Whether the tab `filter` shows `n`.
fn keeps(filter: Filter, n: &Notification, verified: bool) -> bool {
    match filter {
        Filter::All => true,
        Filter::Verified => verified,
        Filter::Mentions => matches!(
            n.kind,
            NotificationKind::Reply(_) | NotificationKind::Mention(_)
        ),
    }
}

/// A grouped notification's glyph, its colour and the verb. Replies and mentions draw as posts instead.
fn glyph(kind: NotificationKind, p: &Palette) -> Option<(&'static str, Hsla, &'static str)> {
    match kind {
        NotificationKind::Like(_) => Some(("heart", p.like, "liked your post")),
        NotificationKind::Repost(_) => Some(("repeat-2", p.repost, "reposted your post")),
        NotificationKind::Follow => Some(("user", p.accent, "followed you")),
        NotificationKind::Reply(_) | NotificationKind::Mention(_) => None,
    }
}

impl Notifications {
    /// A like, repost or follow: the glyph column, the faces, "Name and 3 others liked your post", the post muted.
    fn grouped(
        &self,
        index: usize,
        n: &Notification,
        (glyph, tint, verb): (&'static str, Hsla, &'static str),
        cx: &App,
    ) -> AnyElement {
        let palette = Palette::of(cx);
        let store = self.app.read(cx).store.clone();
        let first = store.user(n.actors[0]);
        let others = n.actors.len() - 1;
        let who = match others {
            0 => format!("{} {verb}", first.name),
            1 => format!("{} and 1 other {verb}", first.name),
            n => format!("{} and {n} others {verb}", first.name),
        };
        let bold = HighlightStyle {
            font_weight: Some(FontWeight::BOLD),
            ..Default::default()
        };
        let line = StyledText::new(who).with_highlights([(0..first.name.len(), bold)]);
        let faces = n.actors.iter().map(|id| {
            let person = store.user(*id);
            Avatar::new()
                .src(person.avatar.image.clone())
                .accessibility_label(person.name)
        });
        let snippet = match n.kind {
            NotificationKind::Like(post) | NotificationKind::Repost(post) => {
                Some(store.post(post).text)
            }
            NotificationKind::Follow
            | NotificationKind::Reply(_)
            | NotificationKind::Mention(_) => None,
        };
        div()
            .flex()
            .gap(px(12.))
            .child(
                div()
                    .w(px(40.))
                    .flex_none()
                    .flex()
                    .justify_end()
                    .child(icon(glyph).size(px(28.)).stroke(2.6).color(tint)),
            )
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .flex()
                    .flex_col()
                    .gap(px(8.))
                    .child(
                        div().flex().child(
                            AvatarGroup::new(("faces", index))
                                .size(AvatarSize::Custom(px(32.)))
                                .limit(6)
                                .children(faces),
                        ),
                    )
                    .child(
                        typeset(div().text_color(palette.text), cx.theme().text.body, cx)
                            .child(line),
                    )
                    .children(snippet.map(|text| Text::muted(text).line_clamp(3))),
            )
            .into_any_element()
    }

    /// A reply or mention: drawn as the post it is, "Replying to @you" above the text.
    fn mention(&self, index: usize, n: &Notification, cx: &App) -> AnyElement {
        let store = self.app.read(cx).store.clone();
        let palette = Palette::of(cx);
        let who = store.user(n.actors[0]);
        let me = store.user(store.me);
        let reply = matches!(n.kind, NotificationKind::Reply(_));
        div()
            .flex()
            .gap(px(12.))
            .child(post::avatar(&self.app, who.id, px(40.), cx))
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
                            .gap(px(2.))
                            .child(
                                Text::body(who.name)
                                    .font_weight(FontWeight::BOLD)
                                    .truncate(),
                            )
                            .children(post::badge(who.badge, cx))
                            .child(
                                Text::muted(format!("@{} · {}", who.handle, ago(n.minutes)))
                                    .ml(px(2.))
                                    .min_w_0()
                                    .truncate(),
                            ),
                    )
                    .when(reply, |c| {
                        c.child(
                            div()
                                .flex()
                                .gap(px(4.))
                                .child(Text::muted("Replying to"))
                                .child(
                                    Text::body(format!("@{}", me.handle))
                                        .text_color(palette.accent),
                                ),
                        )
                    })
                    .child(Text::body(SAYS[index % SAYS.len()]))
                    .child(
                        div().pt(px(6.)).flex().gap(px(48.)).children(
                            [
                                "message-circle",
                                "repeat-2",
                                "heart",
                                "chart-no-axes-column",
                            ]
                            .map(|g| icon(g).size(px(18.)).color(palette.muted)),
                        ),
                    ),
            )
            .into_any_element()
    }
}

impl Render for Notifications {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let palette = Palette::of(cx);
        let state = self.app.read(cx);
        let store = state.store.clone();
        let unread = state.unread_notifications() > 0;
        let (_, filter) = FILTERS[self.tab.min(FILTERS.len() - 1)];
        let shown: Vec<usize> = store
            .notifications
            .iter()
            .enumerate()
            .filter(|(i, n)| {
                let verified = store.user(n.actors[0]).badge != Badge::None;
                !self.dismissed.contains(i) && keeps(filter, n, verified)
            })
            .map(|(i, _)| i)
            .collect();
        let contents: Vec<AnyElement> = shown
            .iter()
            .map(|i| {
                let n = &store.notifications[*i];
                match glyph(n.kind, &palette) {
                    Some(look) => self.grouped(*i, n, look, cx),
                    None => self.mention(*i, n, cx),
                }
            })
            .collect();
        // The rows rise in one after another, each tab afresh.
        let contents = contents
            .animate_list(("notifications-in", self.tab), Duration::ZERO)
            .fade_in()
            .slide_y(0.25, 0.)
            .duration(DURATION_300)
            .curve(EASE_OUT)
            .stagger_children(stagger(Duration::from_millis(35)));
        let this = cx.weak_entity();
        let rows = shown.iter().zip(contents).map(|(i, content)| {
            let (i, n) = (*i, &store.notifications[*i]);
            let fresh = unread && n.minutes < UNREAD_MINUTES;
            let (app, this) = (self.app.clone(), this.clone());
            let target = match n.kind {
                NotificationKind::Like(p)
                | NotificationKind::Repost(p)
                | NotificationKind::Reply(p)
                | NotificationKind::Mention(p) => Route::Post(p),
                NotificationKind::Follow => Route::Profile(n.actors[0]),
            };
            ListRow::new(("notification", i))
                .accessibility_label(match n.kind {
                    NotificationKind::Like(_) => "Like",
                    NotificationKind::Repost(_) => "Repost",
                    NotificationKind::Follow => "Follow",
                    NotificationKind::Reply(_) => "Reply",
                    NotificationKind::Mention(_) => "Mention",
                })
                .content(content)
                .part(ListPart::Row, move |s| {
                    s.px(px(16.))
                        .py(px(12.))
                        .when(fresh, |s| s.bg(palette.accent.opacity(0.035)))
                })
                .trailing_actions([SwipeAction::new("Dismiss", move |_, cx| {
                    this.update(cx, |this, cx| {
                        this.dismissed.insert(i);
                        cx.notify();
                    })
                    .ok();
                })
                .destructive()])
                .full_swipe(true)
                .on_click(move |_, window, cx| nav::push(&app, target.clone(), window, cx))
        });
        let tabs = {
            let this = cx.weak_entity();
            super::explore::strip(
                "notification-tabs",
                "Notifications",
                &FILTERS.map(|(label, _)| label),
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
        };
        let read_all = {
            let app = self.app.clone();
            super::explore::round_button("mark-read", "check-check", "Mark all as read", cx)
                .on_click(move |_, window, cx| {
                    app.update(cx, |app, cx| app.mark_notifications_read(cx));
                    toast("All caught up", window, cx);
                })
                .into_any_element()
        };
        let empty = shown.is_empty().then(|| {
            div()
                .px(px(32.))
                .py(px(48.))
                .flex()
                .flex_col()
                .gap(px(8.))
                .child(
                    Text::body("Nothing to see here — yet")
                        .text_size(px(31.))
                        .font_weight(FontWeight::EXTRA_BOLD)
                        .line_height(px(36.)),
                )
                .child(Text::muted(
                    "Likes, mentions, reposts and a whole lot more: when it comes from a verified account, you'll find it here.",
                ))
        });
        div()
            .size_full()
            .flex()
            .flex_col()
            .bg(palette.ground)
            .child(super::header(
                &self.app,
                cx.entity_id(),
                "Notifications",
                None,
                Some(read_all),
                window,
                cx,
            ))
            .child(tabs)
            .child(
                ScrollView::new(("notifications", self.tab))
                    .accessibility_label("Notifications")
                    .flex_1()
                    .children(empty)
                    .child(
                        List::new("notification-list")
                            .list_style(ListStyle::Plain)
                            .separators(Separators::Full)
                            .animated_layout(true)
                            .part(ListPart::Separator, move |s| s.bg(palette.hairline))
                            .section(ListSection::new("notification-rows").rows(rows)),
                    )
                    .child(div().h(px(96.))),
            )
    }
}
