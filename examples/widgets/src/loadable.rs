//! The loadable page (`--page loadable`, docs/loadable.md): a list that takes a second and a half to load. The first load
//! fails; try again, reload with the list on screen, or add a row ahead of the answer.

use std::{cell::Cell, time::Duration};

use parallax::gpui::{
    AnyElement, App, AppContext as _, Context, IntoElement as _, ParentElement as _, Styled as _,
    Window, div,
};
use parallax::widgets::{Button, Heading, LoadableView, Loader, Space, Text, VStack};

use crate::Demo;

const TAKES: Duration = Duration::from_millis(1500);

/// What each load answers, over and over. To add a load: a row.
const ANSWERS: [Result<&[&str], &str>; 3] = [
    Err("You're offline."),
    Ok(&["Lisbon", "Kyoto", "Nairobi"]),
    Ok(&["Lisbon", "Kyoto", "Nairobi", "Oaxaca", "Hobart"]),
];

type Trips = Loader<Vec<&'static str>, &'static str>;

fn trips(cx: &mut Context<Trips>) -> Trips {
    let next = Cell::new(0);
    Loader::new(
        move |cx: &mut App| {
            let answer = ANSWERS[next.replace((next.get() + 1) % ANSWERS.len())];
            let taken = cx.background_executor().timer(TAKES);
            async move {
                taken.await;
                answer.map(<[_]>::to_vec)
            }
        },
        cx,
    )
}

pub fn draw(_: &Demo, window: &mut Window, cx: &mut Context<Demo>) -> AnyElement {
    let loader = window.use_keyed_state("trips", cx, |_, cx| cx.new(trips));
    let loader = loader.read(cx).clone();
    let (reload, add) = (loader.clone(), loader.clone());
    let status = match loader.read(cx).is_loading() {
        true => "Loading",
        false => "At rest",
    };
    VStack::new(Space::Group)
        .p(Space::Group.px(window, cx))
        .child(Heading::h1("Trips"))
        .child(
            LoadableView::new("trips-view", &loader, |trips: &Vec<_>, _, _| {
                VStack::new(Space::Related).children(trips.iter().map(|trip| Text::body(*trip)))
            })
            .error_message(|why| *why)
            .accessibility_label("Trips"),
        )
        .child(Text::caption(status))
        .child(
            div()
                .flex()
                .gap(Space::Related.px(window, cx))
                .child(
                    Button::new("trips-reload")
                        .accessibility_label("Reload")
                        .label("Reload")
                        .on_click(move |_, _, cx| reload.update(cx, Loader::reload)),
                )
                .child(
                    Button::new("trips-add")
                        .accessibility_label("Add Tbilisi")
                        .label("Add Tbilisi")
                        .on_click(move |_, _, cx| {
                            add.update(cx, |loader, cx| {
                                let mut trips = loader.value().cloned().unwrap_or_default();
                                trips.push("Tbilisi");
                                loader.set(trips, cx);
                            })
                        }),
                ),
        )
        .into_any_element()
}
