//! Bookmarks: the posts the person saved, newest first, in folders (a tab strip). Swipe a row to remove it (the rest
//! close up); "Clear all" asks first in a dialog, as X does. With nothing saved, X's note says what bookmarks are.

use parallax::gpui::{
    AnyElement, Context, Entity, FontWeight, Hsla, InteractiveElement as _, IntoElement,
    ParentElement as _, Render, Role, StatefulInteractiveElement as _, Styled as _, Window, div,
    px,
};
use parallax::icons::icon;
use parallax::widgets::{
    ActiveTheme as _, Dialog, List, ListPart, ListRow, ListSection, ListStyle, Modals, ScrollView,
    Separators, SwipeAction, Text,
};

use crate::data::PostId;
use crate::post;
use crate::state::{Paraphrase, Reaction, toast};
use crate::theme::Palette;

/// A folder: everything, or the posts it holds (a fake rule: the post's id modulo the folder count). To add a
/// folder: a row (and bump `KEPT`).
#[derive(Clone, Copy, PartialEq, Eq)]
enum Folder {
    All,
    Kept(usize),
}

const FOLDERS: [(&str, Folder); 4] = [
    ("All", Folder::All),
    ("Read later", Folder::Kept(0)),
    ("Design", Folder::Kept(1)),
    ("Rust", Folder::Kept(2)),
];
/// How many `Folder::Kept` rows there are.
const KEPT: usize = 3;

impl Folder {
    fn holds(self, post: PostId) -> bool {
        match self {
            Folder::All => true,
            Folder::Kept(n) => post % KEPT == n,
        }
    }
}

pub struct Bookmarks {
    pub app: Entity<Paraphrase>,
    folder: usize,
}

impl Bookmarks {
    pub fn new(app: Entity<Paraphrase>, cx: &mut Context<Self>) -> Self {
        cx.observe(&app, |_, _, cx| cx.notify()).detach();
        Bookmarks { app, folder: 0 }
    }
}

/// Asks before clearing every bookmark: X's dialog, Clear in red, Cancel outlined.
fn confirm_clear(app: Entity<Paraphrase>, window: &mut Window, cx: &mut parallax::gpui::App) {
    let opened = Modals::open(window, cx, move |dialog: Dialog, _, cx| {
        let palette = Palette::of(cx);
        let danger = cx.theme().colors.danger;
        let app = app.clone();
        let button =
            move |id: &'static str, label: &'static str, fill: Hsla, ink: Hsla, clear: bool| {
                let app = app.clone();
                div()
                    .id(id)
                    .role(Role::Button)
                    .aria_label(label)
                    .h(px(44.))
                    .w_full()
                    .rounded_full()
                    .bg(fill)
                    .border_1()
                    .border_color(palette.hairline)
                    .flex()
                    .items_center()
                    .justify_center()
                    .cursor_pointer()
                    .child(
                        Text::body(label)
                            .font_weight(FontWeight::BOLD)
                            .text_color(ink),
                    )
                    .on_click(move |_, window, cx| {
                        Modals::close(window, cx).ok();
                        if clear {
                            app.update(cx, |app, cx| {
                                for id in app.bookmarks() {
                                    app.toggle(id, Reaction::Bookmark, cx);
                                }
                            });
                            toast("Bookmarks cleared", window, cx);
                        }
                    })
            };
        dialog
            .alert()
            .width(px(320.))
            .title("Clear all Bookmarks?")
            .description("This can't be undone and you'll remove all the posts you've added to your Bookmarks.")
            .content(move |_, _, _| {
                div()
                    .flex()
                    .flex_col()
                    .gap(px(10.))
                    .child(button("clear-yes", "Clear", danger, palette.on_accent, true))
                    .child(button("clear-no", "Cancel", palette.ground, palette.text, false))
            })
    });
    if let Err(error) = opened {
        log::error!("paraphrase: cannot ask about clearing bookmarks: {error}");
    }
}

impl Render for Bookmarks {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let palette = Palette::of(cx);
        let state = self.app.read(cx);
        let handle = format!("@{}", state.store.user(state.store.me).handle);
        let (_, folder) = FOLDERS[self.folder.min(FOLDERS.len() - 1)];
        let ids: Vec<PostId> = state
            .bookmarks()
            .into_iter()
            .filter(|id| folder.holds(*id))
            .collect();
        let rows: Vec<ListRow> = ids
            .iter()
            .map(|id| {
                let (app, id) = (self.app.clone(), *id);
                ListRow::new(("bookmark", id))
                    .accessibility_label("Bookmarked post")
                    .content(post::row(&self.app, id, window, cx))
                    .part(ListPart::Row, |s| s.p(px(0.)))
                    .trailing_actions([SwipeAction::new("Remove", move |window, cx| {
                        app.update(cx, |app, cx| app.toggle(id, Reaction::Bookmark, cx));
                        toast("Removed from your Bookmarks", window, cx);
                    })
                    .destructive()])
                    .full_swipe(true)
            })
            .collect();
        let empty = rows.is_empty().then(|| {
            div()
                .px(px(32.))
                .py(px(48.))
                .flex()
                .flex_col()
                .gap(px(8.))
                .child(
                    div()
                        .size(px(64.))
                        .mb(px(8.))
                        .rounded_full()
                        .bg(palette.accent.opacity(0.12))
                        .flex()
                        .items_center()
                        .justify_center()
                        .child(icon("bookmark").size(px(30.)).color(palette.accent)),
                )
                .child(
                    Text::body("Save posts for later")
                        .text_size(px(31.))
                        .font_weight(FontWeight::EXTRA_BOLD)
                        .line_height(px(36.)),
                )
                .child(Text::muted(
                    "Bookmark posts to easily find them again in the future. Only you can see them.",
                ))
        });
        let clear = {
            let app = self.app.clone();
            super::explore::round_button("bookmarks-clear", "trash-2", "Clear all Bookmarks", cx)
                .on_click(move |_, window, cx| confirm_clear(app.clone(), window, cx))
                .into_any_element()
        };
        let tabs = {
            let this = cx.weak_entity();
            super::explore::strip(
                "bookmark-folders",
                "Folders",
                &FOLDERS.map(|(label, _)| label),
                self.folder,
                move |ix, _, cx| {
                    this.update(cx, |this, cx| {
                        this.folder = ix;
                        cx.notify();
                    })
                    .ok();
                },
                cx,
            )
        };
        let list: AnyElement = List::new("bookmark-list")
            .list_style(ListStyle::Plain)
            .separators(Separators::None)
            .animated_layout(true)
            .section(ListSection::new("bookmark-rows").rows(rows))
            .into_any_element();
        div()
            .size_full()
            .flex()
            .flex_col()
            .bg(palette.ground)
            .child(super::header(
                &self.app,
                cx.entity_id(),
                "Bookmarks",
                Some(handle.into()),
                Some(clear),
                window,
                cx,
            ))
            .child(tabs)
            .child(
                ScrollView::new(("bookmarks", self.folder))
                    .accessibility_label("Bookmarks")
                    .flex_1()
                    .children(empty)
                    .child(list)
                    .child(div().h(px(96.))),
            )
    }
}
