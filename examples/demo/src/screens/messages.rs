//! Messages, like X's: a search field, "Message requests" behind an expander, then the conversations (avatar, name,
//! handle and time, the last message, an unread dot). On a phone a conversation opens as a page (`Route::Chat`); with
//! a side bar the list and the open conversation sit side by side in a `Split`. The list "loads" behind a spinner
//! the first time, as a network would.

use std::time::Duration;

use parallax::gpui::{
    AnyElement, AppContext as _, Context, Entity, FontWeight, InteractiveElement as _, IntoElement,
    ParentElement as _, Render, Role, SharedString, StatefulInteractiveElement as _, Styled as _,
    Window, div, prelude::FluentBuilder as _, px, relative,
};
use parallax::widgets::generic::TextField;
use parallax::widgets::{Disclosure, Expander, ExpanderPart, ScrollView, Spinner, Split, Text};

use crate::data::{ChatId, REQUESTS, ago};
use crate::nav::{self, Route};
use crate::post;
use crate::screens::chat::Chat;
use crate::state::{Paraphrase, toast};
use crate::theme::Palette;

/// Where the list is: loading (the spinner), or shown.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Load {
    Loading,
    Ready,
}

/// How long the first load takes.
const LOAD: Duration = Duration::from_millis(700);

pub struct Messages {
    pub app: Entity<Paraphrase>,
    load: Load,
    query: SharedString,
    requests: Disclosure,
    /// The conversation beside the list when the window has a side bar (made when first shown).
    open: Option<Entity<Chat>>,
}

impl Messages {
    pub fn new(app: Entity<Paraphrase>, cx: &mut Context<Self>) -> Self {
        cx.observe(&app, |_, _, cx| cx.notify()).detach();
        cx.spawn(async move |this, cx| {
            cx.background_executor().timer(LOAD).await;
            this.update(cx, |messages, cx| {
                messages.load = Load::Ready;
                cx.notify();
            })
            .ok();
        })
        .detach();
        Messages {
            app,
            load: Load::Loading,
            query: SharedString::default(),
            requests: Disclosure::Collapsed,
            open: None,
        }
    }

    /// Opens conversation `id`: beside the list when split, else as a page.
    fn select(&mut self, id: ChatId, split: bool, window: &mut Window, cx: &mut Context<Self>) {
        match split {
            true => {
                let app = self.app.clone();
                self.open = Some(cx.new(|cx| Chat::new(app, id, cx)));
                cx.notify();
            }
            false => nav::push(&self.app, Route::Chat(id), window, cx),
        }
    }

    /// One conversation row.
    fn row(&self, id: ChatId, split: bool, cx: &mut Context<Self>) -> AnyElement {
        let palette = Palette::of(cx);
        let store = self.app.read(cx).store.clone();
        let chat = &store.chats[id];
        let who = store.user(chat.with);
        let last = chat.messages.last();
        let preview = last.map_or(String::new(), |m| match m.mine {
            true => format!("You: {}", m.text),
            false => m.text.to_string(),
        });
        let when = last.map_or(String::new(), |m| ago(m.minutes));
        let shown = split && self.open.as_ref().is_some_and(|c| c.read(cx).id == id);
        div()
            .id(("conversation", id))
            .role(Role::Button)
            .aria_label(who.name)
            .px(px(16.))
            .py(px(12.))
            .flex()
            .gap(px(12.))
            .cursor_pointer()
            .hover(|s| s.bg(palette.raised))
            .when(shown, |r| {
                r.bg(palette.raised)
                    .border_r_2()
                    .border_color(palette.accent)
            })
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
                                    .flex_none()
                                    .max_w(relative(0.6))
                                    .truncate(),
                            )
                            .children(post::badge(who.badge, cx))
                            .child(
                                Text::muted(format!("@{} · {when}", who.handle))
                                    .ml(px(2.))
                                    .min_w_0()
                                    .truncate(),
                            ),
                    )
                    .child(
                        Text::body(preview)
                            .truncate()
                            .when(chat.unread, |t| t.font_weight(FontWeight::BOLD))
                            .when(!chat.unread, |t| t.text_color(palette.muted)),
                    ),
            )
            .when(chat.unread, |r| {
                r.child(
                    div()
                        .flex_none()
                        .self_center()
                        .size(px(10.))
                        .rounded_full()
                        .bg(palette.accent),
                )
            })
            .on_click(
                cx.listener(move |messages, _, window, cx| messages.select(id, split, window, cx)),
            )
            .into_any_element()
    }

    /// The list column: search, requests, conversations (or the spinner while loading).
    fn list(&self, split: bool, cx: &mut Context<Self>) -> AnyElement {
        let palette = Palette::of(cx);
        let store = self.app.read(cx).store.clone();
        let search = TextField::search("dm-search", self.query.clone())
            .placeholder("Search Direct Messages")
            .on_change(cx.listener(|messages, text: &SharedString, _, cx| {
                messages.query = text.clone();
                cx.notify();
            }));
        let q = self.query.to_lowercase();
        let ids: Vec<ChatId> = (0..store.chats.len())
            .filter(|id| {
                let who = store.user(store.chats[*id].with);
                q.is_empty()
                    || who.name.to_lowercase().contains(&q)
                    || who.handle.to_lowercase().contains(&q)
            })
            .collect();
        let rows: Vec<AnyElement> = ids.iter().map(|id| self.row(*id, split, cx)).collect();
        let requests = REQUESTS
            .iter()
            .enumerate()
            .map(|(i, (user, text, minutes))| {
                let who = store.user(*user);
                div()
                    .id(("request", i))
                    .px(px(16.))
                    .py(px(10.))
                    .flex()
                    .gap(px(12.))
                    .child(post::avatar(&self.app, who.id, px(40.), cx))
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .flex()
                            .flex_col()
                            .child(
                                div()
                                    .flex()
                                    .gap(px(4.))
                                    .child(
                                        Text::body(who.name)
                                            .font_weight(FontWeight::BOLD)
                                            .truncate(),
                                    )
                                    .child(Text::muted(format!("· {}", ago(*minutes)))),
                            )
                            .child(Text::muted(*text).line_clamp(2)),
                    )
                    .on_click(|_, window, cx| toast("Accept the request to reply", window, cx))
            });
        let this = cx.weak_entity();
        let expander = Expander::new("message-requests")
            .title("Message requests")
            .subtitle(format!("{} pending", REQUESTS.len()))
            .state(self.requests)
            .part(ExpanderPart::Header, |s| s.px(px(16.)))
            .on_change(move |state, _, cx| {
                this.update(cx, |messages, cx| {
                    messages.requests = state;
                    cx.notify();
                })
                .ok();
            })
            .children(requests);
        let body: Vec<AnyElement> = match self.load {
            Load::Loading => vec![
                div()
                    .py(px(48.))
                    .flex()
                    .justify_center()
                    .child(Spinner::new("messages-loading").accessibility_label("Loading messages"))
                    .into_any_element(),
            ],
            Load::Ready => rows,
        };
        ScrollView::new("messages-list")
            .accessibility_label("Conversations")
            .flex_1()
            .child(div().px(px(16.)).py(px(8.)).child(search))
            .child(
                div()
                    .border_b_1()
                    .border_color(palette.hairline)
                    .child(expander),
            )
            .children(body)
            .child(div().h(px(96.)))
            .into_any_element()
    }
}

impl Render for Messages {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let palette = Palette::of(cx);
        // With a side bar there is room for the conversation beside the list (X on the web).
        let split = !nav::compact(window);
        if split && self.open.is_none() {
            let app = self.app.clone();
            self.open = Some(cx.new(|cx| Chat::new(app, 0, cx)));
        }
        let unread = self.app.read(cx).unread_messages();
        let new_message =
            super::explore::round_button("new-message", "mail-plus", "New message", cx)
                .on_click(|_, window, cx| {
                    toast("New message: pick someone from a profile", window, cx)
                })
                .into_any_element();
        let list = div()
            .size_full()
            .flex()
            .flex_col()
            .child(super::header(
                &self.app,
                cx.entity_id(),
                "Messages",
                (unread > 0).then(|| format!("{unread} unread").into()),
                Some(new_message),
                window,
                cx,
            ))
            .child(self.list(split, cx));
        let page = div().size_full().bg(palette.ground);
        match (split, self.open.clone()) {
            (true, Some(chat)) => page.child(
                Split::horizontal(
                    "messages-split",
                    list,
                    div()
                        .size_full()
                        .border_l_1()
                        .border_color(palette.hairline)
                        .child(chat),
                )
                .accessibility_label("Messages")
                .initial_fraction(0.42)
                .min_sizes(px(260.), px(300.)),
            ),
            (true, None) | (false, _) => page.child(list),
        }
    }
}
