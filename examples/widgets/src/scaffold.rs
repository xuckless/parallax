//! The scaffold page (`--page scaffold`, docs/widgets-scaffold.md): a whole app shell. An app bar whose flexible title
//! collapses as the body scrolls, Sections in the scrolling body, a tab bar at the bottom, a drawer that opens from the
//! app bar's menu button or a finger swipe from the leading edge, and a text field near the bottom: on a phone the
//! keyboard pushes the body up and the field scrolls into view; a tap on the background puts the keyboard away.

use parallax::gpui::{
    AnyElement, Context, IntoElement as _, ParentElement as _, SharedString, Window,
};
use parallax::icons::icon;
use parallax::widgets::generic::TextField;
use parallax::widgets::{
    AppBar, FlexibleTitle, Modals, NavigationDrawer, NavigationDrawerItem, Scaffold, Section,
    TabBar, TabBarItem, Text,
};

use crate::Demo;

/// The tabs and the drawer's destinations: (label, icon). Add a row for another.
const PLACES: [(&str, &str); 4] = [
    ("Inbox", "mail"),
    ("Starred", "star"),
    ("Sent", "send"),
    ("Archive", "folder"),
];

/// What the page remembers: the tab, the drawer's destination, the note.
struct Page {
    tab: usize,
    place: usize,
    note: SharedString,
}

pub fn draw(_: &Demo, window: &mut Window, cx: &mut Context<Demo>) -> AnyElement {
    let page = window.use_keyed_state("scaffold-page", cx, |_, _| Page {
        tab: 0,
        place: 0,
        note: SharedString::default(),
    });
    let (tab, place, note) = {
        let page = page.read(cx);
        (page.tab, page.place, page.note.clone())
    };
    let (title, _) = PLACES[place];
    let sections = (1..=6).map(|day| {
        Section::new(format!("Day {day}"))
            .description("The body scrolls; the title shrinks into the bar.")
            .child(Text::body(
                "Swipe from the left edge with a finger to drag the drawer open, or tap the menu button.",
            ))
    });
    let drawer = {
        let page = page.clone();
        move |_, _: &mut Window, cx: &mut parallax::gpui::App| {
            let page = page.clone();
            NavigationDrawer::new("scaffold-nav")
                .accessibility_label("Mailboxes")
                .headline("Mail")
                .items(
                    PLACES
                        .iter()
                        .map(|(label, glyph)| NavigationDrawerItem::new(*label).icon(icon(*glyph))),
                )
                .selected(page.read(cx).place)
                .on_select(move |index, window, cx| {
                    page.update(cx, |page, cx| {
                        page.place = index;
                        cx.notify();
                    });
                    Modals::close(window, cx).ok();
                })
                .into_any_element()
        }
    };
    Scaffold::new("scaffold-demo")
        .app_bar(
            AppBar::new("scaffold-bar")
                .title(title)
                .flexible_title(FlexibleTitle::DEFAULT),
        )
        .drawer(drawer)
        .bottom_bar(
            TabBar::new("scaffold-tabs")
                .accessibility_label("Sections")
                .items(
                    PLACES
                        .iter()
                        .map(|(label, glyph)| TabBarItem::new(*label).icon(icon(*glyph))),
                )
                .selected(tab)
                .on_select({
                    let page = page.clone();
                    move |index, _, cx| {
                        page.update(cx, |page, cx| {
                            page.tab = index;
                            cx.notify();
                        })
                    }
                }),
        )
        .children(sections)
        .child(
            Section::new("Reply")
                .description(
                    "Near the bottom: the keyboard lifts the body and the field into view.",
                )
                .child(
                    TextField::new("scaffold-note", note)
                        .placeholder("Write a reply")
                        .on_change(move |text, _, cx| {
                            page.update(cx, |page, cx| {
                                page.note = text.clone();
                                cx.notify();
                            })
                        }),
                ),
        )
        .into_any_element()
}
