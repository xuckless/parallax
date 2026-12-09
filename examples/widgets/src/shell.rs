//! The shell page (`--page shell`, docs/widgets-navigation-shell.md): a four-destination app in a
//! `NavigationShell`. Resize the window across 600 and 840 px: a tab bar at the bottom, then a rail, then a sidebar.
//! Each destination's content scrolls on its own.

use parallax::gpui::{
    AnyElement, Context, IntoElement as _, ParentElement as _, Styled as _, Window, px,
};
use parallax::widgets::{
    AppBar, AutoGrid, Card, Heading, NavigationDestination, NavigationShell, ScrollView, Section,
    Space, Text, VStack,
};

use crate::Demo;

/// The destinations: (id, label, icon). Add a row for another.
const PLACES: [(&str, &str, &str); 4] = [
    ("inbox", "Inbox", "mail"),
    ("starred", "Starred", "star"),
    ("sent", "Sent", "send"),
    ("archive", "Archive", "folder"),
];

pub fn draw(_: &Demo, window: &mut Window, cx: &mut Context<Demo>) -> AnyElement {
    let place = window.use_keyed_state("shell-page", cx, |_, _| 0usize);
    let selected = *place.read(cx);
    let destinations =
        PLACES.iter().map(|&(id, label, glyph)| {
            NavigationDestination::new(id, label, glyph, move |window, cx| {
                let cards = (1..=12u64).map(move |n| {
                    Card::new((id, n))
                        .header(Heading::h3(format!("{label} {n}")))
                        .child(Text::body("Each destination scrolls its own content."))
                });
                ScrollView::new(id).size_full().child(
                    VStack::new(Space::Section)
                        .p(Space::Group.px(window, cx))
                        .child(Section::new(label).description(
                            "Under 600 px a tab bar, under 840 a rail, then a sidebar.",
                        ))
                        .child(AutoGrid::min_col((id, 0u64), px(240.)).children(cards)),
                )
            })
        });
    NavigationShell::new("shell", selected)
        .accessibility_label("Mailboxes")
        .app_bar(AppBar::new("shell-bar").title(PLACES[selected].1))
        .destinations(destinations)
        .on_change(move |chosen, _, cx| {
            place.update(cx, |place, cx| {
                *place = *chosen;
                cx.notify();
            })
        })
        .into_any_element()
}
