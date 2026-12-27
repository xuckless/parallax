//! A conversation, like X's: the person's card on top, bubbles grouped by sender (the accent for mine, raised for
//! theirs, the tail corner squared on a group's last), shared posts inside bubbles, times under groups and "Seen" under
//! the last of mine. New messages rise in (`Presence`); the other person types (bouncing dots) and answers a moment
//! after you send. Long-press or right-click a bubble for React, Reply, Copy and Delete; a reaction sits under its
//! bubble. The composer: + (attachments popover), GIF, emoji, the field, and send springing in once there is text.

use std::collections::{HashMap, HashSet};
use std::rc::Rc;
use std::time::Duration;

use parallax::gpui::StyledTransform as _;
use parallax::gpui::{
    AnyElement, App, AppContext as _, ClipboardItem, Context, ElementId, Entity, FontWeight,
    InteractiveElement as _, IntoElement, ObjectFit, ParentElement as _, Render, Role,
    ScrollHandle, SharedString, StatefulInteractiveElement as _, Styled as _, StyledImage as _,
    Task, WeakEntity, Window, div, img, prelude::FluentBuilder as _, px,
};
use parallax::icons::icon;
use parallax::motion::Spring;
use parallax::motion::chain::{Builder, Controlled as _, Effects, Presence};
use parallax::prelude::{AnimateExt as _, Chain as _};
use parallax::widgets::menu::MenuBuilder as _;
use parallax::widgets::text_field::{TextField, TextFieldEvent, TextFieldPart};
use parallax::widgets::{Button, ButtonVariant, ContextMenu, MenuItem, Popover, ScrollView, Text};
use parallax_style::aliases::{
    BOUNCE, DURATION_200, EASE_OUT, LoopExt as _, REST, Shift, TailwindAnimateExt as _,
};
use parallax_style::transition::{Props, TransitionExt as _};

use crate::data::{CHAT_REPLIES, ChatId, Media, PostId, SHARES, ago, count};
use crate::nav::{self, Route};
use crate::post;
use crate::state::{Paraphrase, toast};
use crate::theme::Palette;

/// The reactions a bubble's menu offers. To add one: a row.
const REACTIONS: [&str; 6] = ["❤️", "😂", "😮", "😢", "🔥", "👍"];

/// The + popover's attachments: (icon, label). To add one: a row.
const ATTACH: [(&str, &str); 4] = [
    ("image", "Photos"),
    ("camera", "Camera"),
    ("file", "File"),
    ("map-pin", "Location"),
];

/// How long the other person takes: they start typing after `TYPING_AFTER`, their answer lands `ANSWER_AFTER` later.
const TYPING_AFTER: Duration = Duration::from_millis(900);
const ANSWER_AFTER: Duration = Duration::from_millis(2600);

/// The other person: quiet, or typing (the dots show).
#[derive(Clone, Copy, PartialEq, Eq)]
enum Other {
    Quiet,
    Typing,
}

pub struct Chat {
    pub app: Entity<Paraphrase>,
    pub id: ChatId,
    draft: SharedString,
    /// The message field: made on the first render, which has the window its events need.
    field: Option<Entity<TextField>>,
    other: Other,
    /// Answers given so far (the next is `CHAT_REPLIES[answers]`).
    answers: usize,
    /// Reactions, by message index.
    reactions: HashMap<usize, &'static str>,
    /// Messages deleted for the viewer, by index.
    deleted: HashSet<usize>,
    /// The message the draft replies to.
    replying: Option<usize>,
    scroll: ScrollHandle,
    /// The other person's pending answer: dropped (cancelled) with the view.
    answer: Option<Task<()>>,
}

impl Chat {
    pub fn new(app: Entity<Paraphrase>, id: ChatId, cx: &mut Context<Self>) -> Self {
        cx.observe(&app, |_, _, cx| cx.notify()).detach();
        // Opening the conversation reads it; deferred, as `new` must not touch the app state.
        let reader = app.clone();
        cx.defer(move |cx| reader.update(cx, |app, cx| app.mark_chat_read(id, cx)));
        let scroll = ScrollHandle::new();
        scroll.scroll_to_bottom();
        let mut chat = Chat {
            app,
            id,
            draft: SharedString::default(),
            field: None,
            other: Other::Quiet,
            answers: 0,
            reactions: HashMap::new(),
            deleted: HashSet::new(),
            replying: None,
            scroll,
            answer: None,
        };
        // A conversation whose last word is the viewer's gets its answer while open.
        chat.answer = Some(chat.answer_later(cx));
        chat
    }

    /// The other person types for a moment, then answers (only if the last message is the viewer's).
    fn answer_later(&self, cx: &mut Context<Self>) -> Task<()> {
        cx.spawn(async move |this, cx| {
            cx.background_executor().timer(TYPING_AFTER).await;
            let owed = this
                .update(cx, |chat, cx| {
                    let owed = chat.owed(cx);
                    if owed {
                        chat.other = Other::Typing;
                        chat.scroll.scroll_to_bottom();
                        cx.notify();
                    }
                    owed
                })
                .unwrap_or(false);
            if !owed {
                return;
            }
            cx.background_executor().timer(ANSWER_AFTER).await;
            this.update(cx, |chat, cx| chat.receive(cx)).ok();
        })
    }

    /// Whether the viewer spoke last (so an answer is owed).
    fn owed(&self, cx: &App) -> bool {
        let store = &self.app.read(cx).store;
        store.chats[self.id.min(store.chats.len() - 1)]
            .messages
            .last()
            .is_some_and(|m| m.mine)
    }

    /// The other person's answer lands.
    fn receive(&mut self, cx: &mut Context<Self>) {
        let text = CHAT_REPLIES[self.answers % CHAT_REPLIES.len()];
        self.answers += 1;
        self.other = Other::Quiet;
        let id = self.id;
        self.app
            .update(cx, |app, cx| app.receive_message(id, text, cx));
        self.scroll.scroll_to_bottom();
        cx.notify();
    }

    fn send(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let text = self.draft.trim().to_string();
        if text.is_empty() {
            return;
        }
        let id = self.id;
        self.app
            .update(cx, |app, cx| app.send_message(id, &text, cx));
        self.set_draft("", window, cx);
        self.replying = None;
        self.scroll.scroll_to_bottom();
        self.answer = Some(self.answer_later(cx));
        cx.notify();
    }

    /// Puts `text` in the field (and the draft).
    fn set_draft(&mut self, text: &str, window: &mut Window, cx: &mut Context<Self>) {
        self.draft = SharedString::from(text.to_string());
        if let Some(field) = &self.field {
            field.update(cx, |field, cx| field.set_text(text, window, cx));
        }
        cx.notify();
    }

    /// Makes the message field on the first render: typing keeps the draft, Enter sends.
    fn make_field(&mut self, window: &mut Window, cx: &mut Context<Self>) -> Entity<TextField> {
        if let Some(field) = &self.field {
            return field.clone();
        }
        let palette = Palette::of(cx);
        let field = cx.new(|cx| {
            TextField::new("chat-field", cx)
                .placeholder("Start a new message")
                .part(TextFieldPart::Field, move |s| {
                    s.h(px(40.))
                        .rounded_full()
                        .bg(palette.raised)
                        .border_color(palette.raised)
                })
        });
        cx.subscribe_in(
            &field,
            window,
            |chat, field, event, window, cx| match event {
                TextFieldEvent::Change => {
                    chat.draft = field.read(cx).text().to_string().into();
                    cx.notify();
                }
                TextFieldEvent::Submit => chat.send(window, cx),
                // The event enum is non-exhaustive: selection, focus and blur change nothing here.
                _ => {}
            },
        )
        .detach();
        self.field = Some(field.clone());
        field
    }

    /// The conversation as bubbles: messages with the shared posts between them, grouped by sender.
    fn bubbles(&self, cx: &App) -> Vec<Bubble> {
        let store = &self.app.read(cx).store;
        let chat = &store.chats[self.id.min(store.chats.len() - 1)];
        let mut items: Vec<(bool, Body, u32)> = Vec::new();
        for (i, m) in chat.messages.iter().enumerate() {
            if !self.deleted.contains(&i) {
                items.push((m.mine, Body::Text(i, m.text), m.minutes));
            }
            let shares = SHARES
                .iter()
                .filter(|(c, after, _, _)| *c == self.id && *after == i);
            items.extend(shares.map(|(_, _, mine, post)| (*mine, Body::Share(*post), m.minutes)));
        }
        let last_mine = items.iter().rposition(|(mine, _, _)| *mine);
        let n = items.len();
        (0..n)
            .map(|k| {
                let (mine, body, minutes) = items[k];
                let first = k == 0 || items[k - 1].0 != mine;
                let last = k + 1 == n || items[k + 1].0 != mine;
                let index = match body {
                    Body::Text(i, _) => Some(i),
                    Body::Share(_) => None,
                };
                Bubble {
                    key: k,
                    mine,
                    body,
                    first,
                    last,
                    time: last.then(|| ago(minutes)),
                    seen: Some(k) == last_mine && mine,
                    reaction: index.and_then(|i| self.reactions.get(&i).copied()),
                }
            })
            .collect()
    }

    /// The person's card at the top of the conversation, as X's.
    fn card(&self, cx: &App) -> AnyElement {
        let palette = Palette::of(cx);
        let store = self.app.read(cx).store.clone();
        let who = store.user(store.chats[self.id.min(store.chats.len() - 1)].with);
        let app = self.app.clone();
        let user = who.id;
        div()
            .id("chat-card")
            .px(px(16.))
            .py(px(20.))
            .flex()
            .flex_col()
            .items_center()
            .gap(px(4.))
            .border_b_1()
            .border_color(palette.hairline)
            .cursor_pointer()
            .hover(|s| s.bg(palette.raised))
            .child(post::avatar(&self.app, who.id, px(64.), cx))
            .child(
                div()
                    .pt(px(4.))
                    .flex()
                    .items_center()
                    .gap(px(2.))
                    .child(Text::body(who.name).font_weight(FontWeight::BOLD))
                    .children(post::badge(who.badge, cx)),
            )
            .child(Text::muted(format!("@{}", who.handle)))
            .child(Text::body(who.bio).text_center().pt(px(4.)))
            .child(Text::caption(format!(
                "Joined {} · {} Followers",
                who.joined,
                count(who.followers)
            )))
            .on_click(move |_, window, cx| nav::push(&app, Route::Profile(user), window, cx))
            .into_any_element()
    }

    /// The composer: + (a popover of attachments), GIF, emoji, the field, and send (it springs in with text).
    fn composer(&mut self, window: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        let palette = Palette::of(cx);
        let has_text = !self.draft.trim().is_empty();
        let glyph = |id: &'static str, name: &'static str, label: &'static str| {
            div()
                .id(id)
                .role(Role::Button)
                .aria_label(label)
                .flex_none()
                .size(px(34.))
                .rounded_full()
                .flex()
                .items_center()
                .justify_center()
                .cursor_pointer()
                .hover(|s| s.bg(palette.accent.opacity(0.1)))
                .child(icon(name).size(px(20.)).color(palette.accent))
        };
        let attach = Popover::new("attach")
            .accessibility_label("Attach")
            .trigger(
                Button::new("attach-trigger")
                    .accessibility_label("Attach")
                    .variant(ButtonVariant::Ghost)
                    .icon(icon("plus").size(px(20.)).color(palette.accent)),
            )
            .content(move |_, _, cx| {
                let palette = Palette::of(cx);
                div().p(px(6.)).flex().flex_col().min_w(px(180.)).children(
                    ATTACH.iter().enumerate().map(|(i, (glyph, label))| {
                        div()
                            .id(("attach-row", i))
                            .role(Role::MenuItem)
                            .aria_label(*label)
                            .px(px(12.))
                            .py(px(10.))
                            .rounded(px(10.))
                            .flex()
                            .items_center()
                            .gap(px(12.))
                            .cursor_pointer()
                            .hover(|s| s.bg(palette.raised_hover))
                            .child(icon(*glyph).size(px(18.)).color(palette.accent))
                            .child(Text::body(*label))
                            .on_click(move |_, window, cx| {
                                toast(format!("{label}: none in this demo"), window, cx)
                            })
                    }),
                )
            });
        let gif = div()
            .id("gif")
            .role(Role::Button)
            .aria_label("GIF")
            .flex_none()
            .px(px(4.))
            .h(px(20.))
            .rounded(px(4.))
            .border_1()
            .border_color(palette.accent)
            .flex()
            .items_center()
            .cursor_pointer()
            .child(
                Text::caption("GIF")
                    .text_size(px(10.))
                    .font_weight(FontWeight::EXTRA_BOLD)
                    .text_color(palette.accent),
            )
            .on_click(|_, window, cx| toast("GIFs: none in this demo", window, cx));
        let emoji =
            glyph("emoji", "smile", "Emoji").on_click(cx.listener(|chat, _, window, cx| {
                let text = format!("{}🔥", chat.draft);
                chat.set_draft(&text, window, cx);
            }));
        let field = self.make_field(window, cx);
        // Send springs in over the mic once there is text (X's swap).
        let send = div()
            .id("send")
            .role(Role::Button)
            .aria_label("Send")
            .absolute()
            .inset_0()
            .rounded_full()
            .bg(palette.accent)
            .flex()
            .items_center()
            .justify_center()
            .cursor_pointer()
            .child(
                icon("arrow-up")
                    .size(px(18.))
                    .stroke(2.6)
                    .color(palette.on_accent),
            )
            .on_click(cx.listener(|chat, _, window, cx| chat.send(window, cx)))
            .opacity(if has_text { 1. } else { 0. })
            .scale(if has_text { 1. } else { 0.4 })
            .transition(Props::OPACITY | Props::TRANSFORM, Spring::SNAPPY);
        let replying = self.replying.and_then(|i| {
            let store = self.app.read(cx).store.clone();
            let chat = &store.chats[self.id.min(store.chats.len() - 1)];
            let m = chat.messages.get(i)?;
            let who = match m.mine {
                true => "yourself".to_string(),
                false => store.user(chat.with).name.to_string(),
            };
            Some(
                div()
                    .px(px(16.))
                    .pt(px(8.))
                    .flex()
                    .items_center()
                    .gap(px(8.))
                    .child(div().w(px(3.)).h(px(32.)).rounded_full().bg(palette.accent))
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .flex()
                            .flex_col()
                            .child(Text::caption(format!("Replying to {who}")))
                            .child(Text::body(m.text).truncate()),
                    )
                    .child(
                        div()
                            .id("cancel-reply")
                            .role(Role::Button)
                            .aria_label("Cancel reply")
                            .cursor_pointer()
                            .child(icon("x").size(px(18.)).color(palette.muted))
                            .on_click(cx.listener(|chat, _, _, cx| {
                                chat.replying = None;
                                cx.notify();
                            })),
                    ),
            )
        });
        div()
            .flex_none()
            .border_t_1()
            .border_color(palette.hairline)
            .bg(palette.ground)
            .children(replying)
            .child(
                div()
                    .px(px(12.))
                    .py(px(8.))
                    .flex()
                    .items_center()
                    .gap(px(4.))
                    .child(attach)
                    .child(div().px(px(4.)).child(gif))
                    .child(emoji)
                    .child(div().flex_1().min_w_0().child(field))
                    .child(
                        div()
                            .relative()
                            .flex_none()
                            .size(px(36.))
                            .flex()
                            .items_center()
                            .justify_center()
                            .child(icon("mic").size(px(20.)).color(palette.accent))
                            .child(send),
                    ),
            )
            .into_any_element()
    }
}

/// What a bubble holds: message `index`'s text, or a shared post.
#[derive(Clone, Copy)]
enum Body {
    Text(usize, &'static str),
    Share(PostId),
}

/// A bubble, decided from the conversation (`Chat::bubbles`) and drawn by `draw`.
#[derive(Clone)]
struct Bubble {
    /// Its place in the conversation: its Presence key.
    key: usize,
    mine: bool,
    body: Body,
    /// First and last of its sender's run (the run's last has the tail corner, the time and their avatar).
    first: bool,
    last: bool,
    time: Option<String>,
    seen: bool,
    reaction: Option<&'static str>,
}

impl Bubble {
    fn draw(
        &self,
        app: &Entity<Paraphrase>,
        chat: &WeakEntity<Chat>,
        id: ChatId,
        cx: &mut App,
    ) -> AnyElement {
        let palette = Palette::of(cx);
        let store = app.read(cx).store.clone();
        let with = store.chats[id.min(store.chats.len() - 1)].with;
        let (fill, ink) = match self.mine {
            true => (palette.accent, palette.on_accent),
            false => (palette.raised_hover, palette.text),
        };
        // X's grouped corners: round, but the sender's side squares off inside a run (top, unless first) and at the
        // bottom (inside a run, or the tail of its last).
        let (big, small) = (px(20.), px(4.));
        let top = if self.first { big } else { small };
        let shape = |d: parallax::gpui::Div| match self.mine {
            true => d
                .rounded_tl(big)
                .rounded_bl(big)
                .rounded_tr(top)
                .rounded_br(small),
            false => d
                .rounded_tr(big)
                .rounded_br(big)
                .rounded_tl(top)
                .rounded_bl(small),
        };
        let content = match self.body {
            Body::Text(_, text) => shape(div())
                .max_w(px(300.))
                .px(px(14.))
                .py(px(9.))
                .bg(fill)
                .child(Text::body(text).text_color(ink))
                .into_any_element(),
            Body::Share(post_id) => {
                let post = store.post(post_id);
                let author = store.user(post.author);
                let picture = post.media.first().map(|m| {
                    let frame = div()
                        .w_full()
                        .h(px(150.))
                        .overflow_hidden()
                        .bg(palette.raised);
                    match m {
                        Media::Image(picture) | Media::Hdr(picture, _) => frame.child(
                            img(picture.image.clone())
                                .size_full()
                                .object_fit(ObjectFit::Cover),
                        ),
                        Media::Video(crate::data::Clip { poster: art, .. }) => frame.child(
                            img(art.image.clone())
                                .size_full()
                                .object_fit(ObjectFit::Cover),
                        ),
                        Media::Motion(_) => frame,
                    }
                });
                let app = app.clone();
                shape(div())
                    .id(("share", self.key))
                    .role(Role::Link)
                    .aria_label("Shared post")
                    .w(px(260.))
                    .flex()
                    .flex_col()
                    .overflow_hidden()
                    .border_1()
                    .border_color(palette.hairline)
                    .bg(palette.ground)
                    .cursor_pointer()
                    .children(picture)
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
                                        img(author.avatar.image.clone())
                                            .size(px(20.))
                                            .rounded_full(),
                                    )
                                    .child(
                                        Text::body(author.name)
                                            .font_weight(FontWeight::BOLD)
                                            .truncate(),
                                    )
                                    .children(post::badge(author.badge, cx))
                                    .child(
                                        Text::muted(format!("@{}", author.handle))
                                            .min_w_0()
                                            .truncate(),
                                    ),
                            )
                            .child(Text::body(post.text).line_clamp(3)),
                    )
                    .on_click(move |_, window, cx| {
                        nav::push(&app, Route::Post(post_id), window, cx)
                    })
                    .into_any_element()
            }
        };
        let bubble = match self.body {
            Body::Text(index, text) => {
                let (react, reply, delete) = (chat.clone(), chat.clone(), chat.clone());
                let reacts = REACTIONS.iter().map(move |emoji| {
                    let chat = react.clone();
                    MenuItem::new(*emoji).on_select(move |_, cx| {
                        chat.update(cx, |chat, cx| {
                            chat.reactions.insert(index, emoji);
                            cx.notify();
                        })
                        .ok();
                    })
                });
                ContextMenu::new(("bubble-menu", self.key))
                    .accessibility_label("Message")
                    .child(content)
                    .items([
                        MenuItem::submenu("React", reacts.collect::<Vec<_>>()),
                        MenuItem::new("Reply").on_select(move |_, cx| {
                            reply
                                .update(cx, |chat, cx| {
                                    chat.replying = Some(index);
                                    cx.notify();
                                })
                                .ok();
                        }),
                        MenuItem::new("Copy message").on_select(move |window, cx| {
                            cx.write_clipboard(
                                parallax::gpui::ClipboardKind::Standard,
                                ClipboardItem::new_string(text.to_string()),
                            );
                            toast("Copied to clipboard", window, cx);
                        }),
                        MenuItem::separator(),
                        MenuItem::new("Delete for you")
                            .danger()
                            .on_select(move |_, cx| {
                                delete
                                    .update(cx, |chat, cx| {
                                        chat.deleted.insert(index);
                                        cx.notify();
                                    })
                                    .ok();
                            }),
                    ])
                    .into_any_element()
            }
            Body::Share(_) => content,
        };
        let reaction = self.reaction.map(|emoji| {
            div()
                .mt(px(-6.))
                .px(px(6.))
                .py(px(1.))
                .rounded_full()
                .bg(palette.raised_hover)
                .border_2()
                .border_color(palette.ground)
                .child(Text::body(emoji).text_size(px(13.)))
                .animate(("reaction", self.key))
                .animate_in(REST.zoom(40))
                .duration(DURATION_200)
                .curve(EASE_OUT)
        });
        let meta = match (self.seen, self.time.clone()) {
            (true, Some(time)) => Some(format!("{time} · Seen")),
            (true, None) => Some("Seen".to_string()),
            (false, time) => time,
        };
        // Their runs end with their avatar; inside a run a spacer keeps the bubbles in line.
        let face = (!self.mine).then(|| match self.last {
            true => post::avatar(app, with, px(32.), cx),
            false => div().size(px(32.)).flex_none().into_any_element(),
        });
        div()
            .px(px(16.))
            .pt(px(if self.first { 10. } else { 2. }))
            .flex()
            .items_end()
            .gap(px(8.))
            .when(self.mine, |r| r.justify_end())
            .children(face)
            .child(
                div()
                    .flex()
                    .flex_col()
                    .when(self.mine, |c| c.items_end())
                    .when(!self.mine, |c| c.items_start())
                    .child(bubble)
                    .children(reaction)
                    .children(meta.map(|m| Text::caption(m).pt(px(4.)))),
            )
            .into_any_element()
    }
}

/// X's typing indicator: three dots bouncing one after another in a grey bubble, the person's avatar beside it.
fn typing(app: &Entity<Paraphrase>, with: usize, cx: &mut App) -> AnyElement {
    let palette = Palette::of(cx);
    let dots = (0..3usize).map(|i| {
        div()
            .size(px(7.))
            .rounded_full()
            .bg(palette.muted)
            .animate(("typing-dot", i))
            .animate_delay(Duration::from_millis(i as u64 * 160))
            .animate_loop(&BOUNCE)
    });
    div()
        .px(px(16.))
        .pt(px(10.))
        .flex()
        .items_end()
        .gap(px(8.))
        .child(post::avatar(app, with, px(32.), cx))
        .child(
            div()
                .h(px(36.))
                .px(px(14.))
                .rounded(px(20.))
                .rounded_bl(px(4.))
                .bg(palette.raised_hover)
                .flex()
                .items_center()
                .gap(px(4.))
                .children(dots),
        )
        .into_any_element()
}

impl Render for Chat {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let palette = Palette::of(cx);
        let store = self.app.read(cx).store.clone();
        let chat = &store.chats[self.id.min(store.chats.len() - 1)];
        let who = store.user(chat.with);
        let with = who.id;
        let (app, this, id) = (self.app.clone(), cx.weak_entity(), self.id);
        let mut children: Vec<(ElementId, Builder)> = self
            .bubbles(cx)
            .into_iter()
            .map(|bubble| {
                let (app, this) = (app.clone(), this.clone());
                let key = ElementId::NamedInteger("bubble".into(), bubble.key as u64);
                let build: Builder = Rc::new(move |_, cx| bubble.draw(&app, &this, id, cx));
                (key, build)
            })
            .collect();
        if self.other == Other::Typing {
            let app = app.clone();
            let build: Builder = Rc::new(move |_, cx| typing(&app, with, cx));
            children.push(("typing".into(), build));
        }
        // New bubbles rise in from below; the typing bubble fades out as the answer replaces it.
        let conversation = Presence::new(("conversation", self.id), div().flex().flex_col())
            .entering(
                Effects::new()
                    .animate_in(REST.fade(0).zoom(92).bottom(Shift::Spacing(4.)))
                    .duration(Duration::from_millis(260))
                    .curve(EASE_OUT),
            )
            .exiting(Effects::new().animate_out(REST.fade(0)))
            .children(children);
        let info = super::explore::round_button("chat-info", "info", "Conversation info", cx)
            .into_any_element();
        let _ = window;
        div()
            .size_full()
            .flex()
            .flex_col()
            .bg(palette.ground)
            .child(super::header(
                &self.app,
                cx.entity_id(),
                who.name,
                Some(format!("@{}", who.handle).into()),
                Some(info),
                window,
                cx,
            ))
            .child(
                ScrollView::new(("chat-scroll", self.id))
                    .accessibility_label("Conversation")
                    .track_scroll(&self.scroll)
                    .flex_1()
                    .child(self.card(cx))
                    .child(
                        div()
                            .pt(px(12.))
                            .flex()
                            .justify_center()
                            .child(Text::caption("Today")),
                    )
                    .child(conversation)
                    .child(div().h(px(16.))),
            )
            .child(self.composer(window, cx))
    }
}
