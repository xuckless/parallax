//! The glass page: a colourful scrolling feed with the tab bar, a toolbar and a floating button drawn over it, so
//! one can see whether the OS's glass samples GPUI's content (Apple's 26 and later does; elsewhere the chrome is
//! drawn under, as its kind says).

use parallax::gpui::{
    AnyElement, Context, Hsla, InteractiveElement as _, IntoElement, ParentElement as _,
    ScrollHandle, SharedString, StatefulInteractiveElement as _, Styled as _, Window, div, hsla,
    linear_color_stop, linear_gradient, point, px,
};
use parallax::icons::lookup;
use parallax_inlay::Inlay;
use parallax_inlay_chrome as chrome;

use crate::Demo;

/// The tab bar's room under it for a home indicator.
const HOME_INDICATOR: f64 = 20.;

/// The selected tab, the feed's scroll and the last toolbar press.
#[derive(Default)]
pub struct State {
    tab: SharedString,
    scroll: ScrollHandle,
    pressed: SharedString,
}

/// A Lucide icon as the chrome kinds take it: `symbol` is Apple's own name, `path` the stroked drawing elsewhere.
fn icon(name: &str, symbol: &str) -> chrome::Icon {
    let path = lookup(name).map_or_else(String::new, |icon| icon.paths.join(" "));
    chrome::Icon {
        symbol: symbol.into(),
        path: path.into(),
    }
}

fn item(id: &str, title: &str, name: &str, symbol: &str) -> chrome::BarItem {
    chrome::BarItem {
        id: id.into(),
        title: title.into(),
        icon: Some(icon(name, symbol)),
        badge: None,
        enabled: true,
    }
}

pub fn draw(demo: &mut Demo, _: &mut Window, cx: &mut Context<Demo>) -> AnyElement {
    let me = cx.entity();
    let state = &demo.glass;
    let tab: SharedString = match state.tab.is_empty() {
        true => "home".into(),
        false => state.tab.clone(),
    };
    // Cards in saturated colours, so whatever the glass samples shows.
    let cards = (0..24).map(|index| {
        let hue = index as f32 * 0.071 % 1.;
        let (from, to): (Hsla, Hsla) = (
            hsla(hue, 0.9, 0.55, 1.),
            hsla((hue + 0.15) % 1., 0.9, 0.45, 1.),
        );
        div()
            .h(px(120.))
            .mx(px(12.))
            .mb(px(12.))
            .rounded(px(16.))
            .p(px(16.))
            .text_color(hsla(0., 0., 1., 1.))
            .bg(linear_gradient(
                135.,
                linear_color_stop(from, 0.),
                linear_color_stop(to, 1.),
            ))
            .child(format!("Card {}", index + 1))
    });
    let tabs = Inlay::new(
        "glass-tabs",
        chrome::TabBar::new(
            vec![
                item("home", "Home", "house", "house"),
                item("search", "Search", "search", "magnifyingglass"),
                item("inbox", "Inbox", "inbox", "tray"),
            ],
            tab,
        )
        .bottom_inset(HOME_INDICATOR),
    )
    .absolute()
    .left_0()
    .right_0()
    .bottom_0()
    .on_event({
        let me = me.clone();
        move |event, _, cx| {
            me.update(cx, |demo, cx| {
                match event {
                    chrome::TabBarEvent::Selected(id) => demo.glass.tab = id.clone().into(),
                    // The same tab again: back to the top.
                    chrome::TabBarEvent::Reselected(_) => {
                        demo.glass.scroll.set_offset(point(px(0.), px(0.)));
                    }
                    _ => {}
                }
                cx.notify();
            });
        }
    });
    let toolbar = Inlay::new(
        "glass-toolbar",
        chrome::Toolbar::new(vec![
            chrome::BarGroup {
                items: vec![
                    item(
                        "filter",
                        "Filter",
                        "list-filter",
                        "line.3.horizontal.decrease",
                    ),
                    item("sort", "Sort", "arrow-up-down", "arrow.up.arrow.down"),
                ],
                prominent: false,
            },
            chrome::BarGroup {
                items: vec![item("done", "Done", "check", "checkmark")],
                prominent: true,
            },
        ]),
    )
    .absolute()
    .top(px(8.))
    .right(px(12.))
    .on_event({
        let me = me.clone();
        move |event, _, cx| {
            me.update(cx, |demo, cx| {
                match event {
                    chrome::ToolbarEvent::Pressed(id) => demo.glass.pressed = id.clone().into(),
                    _ => {}
                }
                cx.notify();
            });
        }
    });
    let button = Inlay::new(
        "glass-fab",
        chrome::FloatingButton::new(icon("plus", "plus")).label("New".into()),
    )
    .absolute()
    .right(px(16.))
    .bottom(px(96.))
    .on_event(move |event, _, cx| {
        me.update(cx, |demo, cx| {
            match event {
                chrome::FloatingButtonEvent::Pressed => demo.glass.pressed = "new".into(),
                _ => {}
            }
            cx.notify();
        });
    });
    div()
        .size_full()
        .relative()
        .child(
            div()
                .id("feed")
                .size_full()
                .overflow_y_scroll()
                .track_scroll(&state.scroll)
                .pt(px(56.))
                .pb(px(120.))
                .child(div().px(px(16.)).pb(px(8.)).child(format!(
                    "Last press: {}",
                    if state.pressed.is_empty() {
                        "none"
                    } else {
                        &state.pressed
                    }
                )))
                .children(cards),
        )
        .child(toolbar)
        .child(button)
        .child(tabs)
        .into_any_element()
}
