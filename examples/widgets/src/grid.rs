//! The grid page (`--page grid`, docs/widgets-grid.md): eight cards in an `AutoGrid` whose columns are at least
//! 240 px. Resize the window: four columns on a wide one, then three, two and one as it narrows.

use parallax::gpui::{
    AnyElement, Context, IntoElement as _, ParentElement as _, Styled as _, Window, px,
};
use parallax::widgets::{AutoGrid, Card, Heading, ScrollView, Space, Text, VStack};

use crate::Demo;

/// The cards: (title, line). Add a row for another card.
const CARDS: [(&str, &str); 8] = [
    ("Lisbon", "Three days by the sea."),
    ("Kyoto", "Temples, gardens and a slow train."),
    ("Nairobi", "A morning in the national park."),
    ("Reykjavík", "Hot springs under a winter sky."),
    ("Oaxaca", "Markets, mole and mezcal."),
    ("Hobart", "A ferry to the museum on the river."),
    ("Tbilisi", "Sulphur baths in the old town."),
    ("Valparaíso", "Funiculars up the painted hills."),
];

pub fn draw(_: &Demo, window: &mut Window, cx: &mut Context<Demo>) -> AnyElement {
    let cards = CARDS.iter().enumerate().map(|(ix, (title, line))| {
        Card::new(("grid-card", ix))
            .header(Heading::h3(*title))
            .child(Text::body(*line))
    });
    ScrollView::new("grid-page")
        .size_full()
        .child(
            VStack::new(Space::Section)
                .p(Space::Group.px(window, cx))
                .child(Heading::h1("Trips"))
                .child(Text::muted(
                    "AutoGrid::min_col(px(240.)): as many equal columns as fit, at least one.",
                ))
                .child(AutoGrid::min_col("grid-cards", px(240.)).children(cards)),
        )
        .into_any_element()
}
