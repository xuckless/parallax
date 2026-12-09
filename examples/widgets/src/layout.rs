//! The layout page (`--page layout`, docs/widgets-layout.md): container-owned spacing. A Split whose left pane is a
//! VStack holding a scroll view that fills it (so the list scrolls instead of growing), and whose right pane shows
//! Sections, a Cluster that wraps, an HStack with a Spacer and a vertical Divider, and horizontal Dividers. Drag the
//! divider (mouse, finger or pen) or focus it and use the arrows, Home and End.

use parallax::gpui::{
    AnyElement, Context, IntoElement as _, ParentElement as _, Styled as _, Window, div, px,
};
use parallax::widgets::{
    ActiveTheme as _, Button, ButtonVariant, Cluster, ControlSize, Divider, HStack, Heading,
    ScrollView, Section, Space, Spacer, Split, Text, VStack,
};

use crate::Demo;

/// The chips the cluster wraps. Add a word to see another run.
const CHIPS: [&str; 12] = [
    "Inbox",
    "Drafts",
    "Sent",
    "Archive",
    "Spam",
    "Trash",
    "Work",
    "Family",
    "Travel",
    "Receipts",
    "Newsletters",
    "Later",
];

pub fn draw(_: &Demo, window: &mut Window, cx: &mut Context<Demo>) -> AnyElement {
    let colors = cx.theme().colors;
    let (group, page) = (Space::Group.px(window, cx), Space::Page.px(window, cx));

    // Left: a header over a list that takes the rest of the pane and scrolls (`fill`).
    let rows = (1..=60).map(|n| {
        div()
            .px(group)
            .py(Space::Related.px(window, cx))
            .child(Text::body(format!("Message {n}")))
    });
    let left = VStack::new(Space::Related)
        .size_full()
        .p(group)
        .child(Heading::h3("Mailbox"))
        .child(Text::muted(
            "VStack::fill gives the list the rest of the pane.",
        ))
        .fill(
            ScrollView::new("layout-list")
                .rounded(px(8.))
                .bg(colors.surface)
                .children(rows),
        );

    // Right: sections spaced Section apart, each with its own title → description → body gaps.
    let right = ScrollView::new("layout-right").size_full().child(
        VStack::new(Space::Section)
            .p(group)
            .child(
                Section::new("HStack, Spacer, Divider").child(
                    HStack::new(Space::Related)
                        .child(Text::body("Leading").truncate())
                        .child(Spacer::new())
                        .child(
                            Button::new("layout-cancel")
                                .size(ControlSize::Small)
                                .child("Cancel"),
                        )
                        .child(Divider::vertical())
                        .child(
                            Button::new("layout-save")
                                .variant(ButtonVariant::Primary)
                                .size(ControlSize::Small)
                                .child("Save"),
                        ),
                ),
            )
            .child(
                Section::new("Divider")
                    .description(
                        "One device pixel, taking no room: the stack's gap sits on both sides.",
                    )
                    .child(Text::body("Above"))
                    .child(Divider::horizontal())
                    .child(Text::body("Below"))
                    .child(Divider::horizontal().inset(group, px(0.)))
                    .child(Text::body("Under an inset divider")),
            )
            .child(
                Section::new("Cluster")
                    .description("A wrapping row: chips Related apart both ways (Flutter's Wrap).")
                    .child(Cluster::new(Space::Related).children(CHIPS.map(|chip| {
                        div()
                            .px(Space::Related.px(window, cx))
                            .py(Space::Inline.px(window, cx))
                            .rounded_full()
                            .bg(colors.muted)
                            .child(Text::body(chip))
                    }))),
            )
            .child(Section::new("No description").child(Text::body(
                "The heading's gap to the body is the only gap: no edge is padded twice.",
            ))),
    );

    div()
        .size_full()
        .p(page)
        .child(
            Split::horizontal("layout-split", left, right)
                .initial_fraction(0.42)
                .accessibility_label("Mailbox and details")
                .rounded(px(12.))
                .border_1()
                .border_color(colors.border)
                .overflow_hidden(),
        )
        .into_any_element()
}
