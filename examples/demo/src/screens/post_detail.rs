//! A post's page, as X's: the thread it replies to above (avatars joined by a line), "Replying to @…", the post
//! large (full time and views, the action row with counts), the replies' sort (a Select: Relevant, Recent, Most
//! liked), the replies, and at the bottom the reply field (a TextField with the person's avatar and a Reply pill)
//! that posts into the thread.

use parallax::gpui::{
    AnyElement, AppContext as _, Context, Entity, FontWeight, InteractiveElement as _, IntoElement,
    ParentElement as _, Render, Role, SharedString, StatefulInteractiveElement as _, Styled as _,
    Window, div, prelude::FluentBuilder as _, px,
};
use parallax::icons::icon;
use parallax::widgets::generic::Select;
use parallax::widgets::text_field::{TextField, TextFieldEvent, TextFieldPart};
use parallax::widgets::{Avatar, AvatarSize, ScrollView, Text};

use crate::art::Encoding;
use crate::data::{PostId, Store};
use crate::post;
use crate::state::{Paraphrase, toast};
use crate::theme::Palette;

/// How the replies are ordered.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Sort {
    /// The author's own replies first, then by likes and replies together.
    Relevant,
    /// Newest first.
    Recent,
    /// Most liked first.
    Liked,
}

/// The sort's choices in the Select, in order. To add one: a variant, a row and its arm in `order`.
const SORTS: [(Sort, &str); 3] = [
    (Sort::Relevant, "Relevant"),
    (Sort::Recent, "Recent"),
    (Sort::Liked, "Most liked"),
];

/// `replies` of `author`'s post in `sort` order.
fn order(store: &Store, author: usize, replies: &[PostId], sort: Sort) -> Vec<PostId> {
    let mut ids = replies.to_vec();
    match sort {
        Sort::Relevant => ids.sort_by_key(|id| {
            let p = store.post(*id);
            (
                p.author != author,
                std::cmp::Reverse(p.counts.likes + 3 * p.counts.replies),
            )
        }),
        Sort::Recent => ids.sort_by_key(|id| store.post(*id).minutes),
        Sort::Liked => ids.sort_by_key(|id| std::cmp::Reverse(store.post(*id).counts.likes)),
    }
    ids
}

pub struct PostDetail {
    app: Entity<Paraphrase>,
    id: PostId,
    sort: Sort,
    /// The reply field, made at the first render (it needs the window to listen).
    field: Option<Entity<TextField>>,
    draft: SharedString,
}

impl PostDetail {
    pub fn new(app: Entity<Paraphrase>, id: PostId, cx: &mut Context<Self>) -> Self {
        cx.observe(&app, |_, _, cx| cx.notify()).detach();
        PostDetail {
            app,
            id,
            sort: Sort::Relevant,
            field: None,
            draft: SharedString::default(),
        }
    }

    fn field(&mut self, window: &mut Window, cx: &mut Context<Self>) -> Entity<TextField> {
        if let Some(field) = &self.field {
            return field.clone();
        }
        let palette = Palette::of(cx);
        let field = cx.new(|cx| {
            TextField::new("reply-field", cx)
                .placeholder("Post your reply")
                .part(TextFieldPart::Field, move |s| {
                    s.h(px(40.)).bg(palette.ground).border_color(palette.ground)
                })
        });
        cx.subscribe_in(
            &field,
            window,
            |page, field, event, window, cx| match event {
                TextFieldEvent::Change => {
                    page.draft = field.read(cx).text().to_string().into();
                    cx.notify();
                }
                TextFieldEvent::Submit => page.send(window, cx),
                // The event enum is non-exhaustive: selection, focus and blur change nothing here.
                _ => {}
            },
        )
        .detach();
        self.field = Some(field.clone());
        field
    }

    fn send(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let text = self.draft.trim().to_string();
        if text.is_empty() {
            return;
        }
        let to = self.id;
        self.app.update(cx, |app, cx| app.reply(to, &text, cx));
        self.draft = SharedString::default();
        if let Some(field) = &self.field {
            field.update(cx, |field, cx| field.set_text("", window, cx));
        }
        toast("Your reply was sent", window, cx);
    }

    /// The bottom bar: the person's avatar, the field, the Reply pill (dim until there is text).
    fn composer(&mut self, window: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        let palette = Palette::of(cx);
        let store = self.app.read(cx).store.clone();
        let me = store.user(store.me);
        let ready = !self.draft.trim().is_empty();
        let field = self.field(window, cx);
        div()
            .flex_none()
            .px(px(16.))
            .py(px(8.))
            .flex()
            .items_center()
            .gap(px(8.))
            .bg(palette.ground)
            .border_t_1()
            .border_color(palette.hairline)
            .child(
                Avatar::new()
                    .src(me.avatar.at(Encoding::Avif, px(32.), window))
                    .size(AvatarSize::Custom(px(32.)))
                    .accessibility_label(me.name),
            )
            .child(div().flex_1().min_w_0().child(field))
            .child(
                div()
                    .id("reply-send")
                    .role(Role::Button)
                    .aria_label("Reply")
                    .h(px(34.))
                    .px(px(16.))
                    .rounded_full()
                    .flex()
                    .items_center()
                    .bg(palette.accent)
                    .opacity(if ready { 1. } else { 0.5 })
                    .when(ready, |b| b.cursor_pointer())
                    .child(
                        Text::body("Reply")
                            .font_weight(FontWeight::BOLD)
                            .text_color(palette.on_accent),
                    )
                    .on_click(cx.listener(|page, _, window, cx| page.send(window, cx))),
            )
            .into_any_element()
    }
}

impl Render for PostDetail {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let palette = Palette::of(cx);
        let store = self.app.read(cx).store.clone();
        let post = store.post(self.id);
        // The thread above: parents, oldest first.
        let mut above = Vec::new();
        let mut at = post.reply_to;
        while let Some(parent) = at.filter(|p| above.len() < 8 && !above.contains(p)) {
            above.push(parent);
            at = store.post(parent).reply_to;
        }
        above.reverse();
        let parents: Vec<AnyElement> = above
            .iter()
            .map(|id| post::parent(&self.app, *id, window, cx))
            .collect();
        let replying = post.reply_to.map(|to| {
            let handle = store.user(store.post(to).author).handle;
            div()
                .px(px(16.))
                .pt(px(12.))
                .flex()
                .gap(px(4.))
                .child(Text::muted("Replying to"))
                .child(Text::body(format!("@{handle}")).text_color(palette.accent))
        });
        let replies: Vec<AnyElement> = order(&store, post.author, &post.replies, self.sort)
            .into_iter()
            .map(|id| post::row(&self.app, id, window, cx))
            .collect();
        let chosen = SORTS.iter().position(|(s, _)| *s == self.sort);
        let sort = div()
            .flex()
            .items_center()
            .justify_between()
            .px(px(16.))
            .py(px(8.))
            .border_b_1()
            .border_color(palette.hairline)
            .child(
                Select::new("reply-sort", chosen, SORTS.map(|(_, label)| label))
                    .width(150.)
                    .on_change(cx.listener(|page, choice: &Option<usize>, _, cx| {
                        if let Some((sort, _)) = choice.and_then(|i| SORTS.get(i)) {
                            page.sort = *sort;
                            cx.notify();
                        }
                    })),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(2.))
                    .child(Text::muted("View quotes"))
                    .child(icon("chevron-right").size(px(16.)).color(palette.muted)),
            );
        let empty = post.replies.is_empty().then(|| {
            div()
                .px(px(32.))
                .py(px(40.))
                .flex()
                .flex_col()
                .items_center()
                .gap(px(4.))
                .child(Text::body("No replies yet").font_weight(FontWeight::BOLD))
                .child(Text::muted("Be the first to reply."))
        });
        div()
            .size_full()
            .flex()
            .flex_col()
            .bg(palette.ground)
            .child(super::header(
                &self.app,
                cx.entity_id(),
                "Post",
                None,
                None,
                window,
                cx,
            ))
            .child(
                ScrollView::new(("post-page", self.id))
                    .accessibility_label("Post and replies")
                    .flex_1()
                    .children(parents)
                    .children(replying)
                    .child(post::detail(&self.app, self.id, window, cx))
                    .child(sort)
                    .children(replies)
                    .children(empty)
                    .child(div().h(px(120.))),
            )
            .child(self.composer(window, cx))
    }
}
