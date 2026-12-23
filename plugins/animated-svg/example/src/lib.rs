//! parallax-animated-svg's example (docs/animated-svg.md): four drawings in cards, styled by one sheet. Hover the bird's
//! card and its wing flaps: the drawing changes, and its other animations go on where they were.
//!
//! Desktop options: `--at 1.5` holds every drawing 1.5 seconds after its start.

use std::{sync::Arc, time::Duration};

use parallax::prelude::*;
use parallax_animated_svg::{Drawing, Error, Stylesheet, Surroundings, animated_svg};

const CSS: &str = include_str!("../drawings/style.css");

/// What each card shows: its name, what a screen reader says, and the markup. Add a row for another drawing.
const DRAWINGS: [(&str, &str, &str); 4] = [
    (
        "Bird",
        "A small bird walking",
        include_str!("../drawings/bird.svg"),
    ),
    (
        "Signature",
        "A signature being written",
        include_str!("../drawings/signature.svg"),
    ),
    (
        "Planet",
        "A moon going round a planet",
        include_str!("../drawings/orbit.svg"),
    ),
    ("Loader", "Loading", include_str!("../drawings/bars.svg")),
];

struct Card {
    drawing: Arc<Drawing>,
    hovered: Arc<Drawing>,
}

impl Card {
    fn read(svg: &str, sheet: &Stylesheet, cx: &App) -> Result<Self, Error> {
        let read = |card: &str| {
            let around = Surroundings::new(cx).inside(card)?;
            Drawing::parse(svg, sheet, &around).map(Arc::new)
        };
        Ok(Self {
            drawing: read(".card")?,
            hovered: read(".card:hover")?,
        })
    }
}

struct Demo {
    cards: Vec<Card>,
    hovered: Option<usize>,
    at: Option<Duration>,
}

impl Demo {
    fn new(at: Option<Duration>, cx: &App) -> Result<Self, Error> {
        let sheet = Stylesheet::parse(CSS);
        let cards: Vec<Card> = DRAWINGS
            .iter()
            .map(|(_, _, svg)| Card::read(svg, &sheet, cx))
            .collect::<Result<_, _>>()?;
        for ((name, ..), card) in DRAWINGS.iter().zip(&cards) {
            for what in card.drawing.skipped() {
                log::warn!("{name}: not drawn: {what}");
            }
        }
        Ok(Self {
            cards,
            hovered: None,
            at,
        })
    }
}

impl Render for Demo {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let cards = self.cards.iter().zip(DRAWINGS).enumerate();
        let cards = cards.map(|(i, (card, (name, label, _)))| {
            let drawing = match self.hovered == Some(i) {
                true => &card.hovered,
                false => &card.drawing,
            };
            let picture = animated_svg(name, drawing.clone())
                .label(label)
                .w(px(240.))
                .h(px(200.));
            div()
                .id(("card", i))
                .rounded(px(12.))
                .bg(rgb(0xffffff))
                .on_hover(cx.listener(move |demo, over: &bool, _, cx| {
                    demo.hovered = over.then_some(i);
                    cx.notify();
                }))
                .child(match self.at {
                    Some(time) => picture.at(time),
                    None => picture,
                })
        });
        div()
            .size_full()
            .flex()
            .flex_wrap()
            .content_center()
            .justify_center()
            .gap(px(16.))
            .bg(rgb(0xe8e9f3))
            .children(cards)
    }
}

fn open_window(at: Option<Duration>, cx: &mut App) {
    parallax::widgets::init(cx);
    let options = WindowOptions {
        window_bounds: Some(parallax::gpui::WindowBounds::centered(
            None,
            size(px(560.), px(480.)),
            cx,
        )),
        ..Default::default()
    };
    let demo = match Demo::new(at, cx) {
        Ok(demo) => demo,
        Err(error) => {
            log::error!("cannot read the drawings: {error}");
            cx.quit();
            return;
        }
    };
    let opened = cx.open_window(options, move |_, cx| cx.new(|_| demo));
    // The window opens asynchronously; the detached task keeps the request alive.
    cx.spawn(async move |cx| {
        if let Err(error) = opened.await {
            log::error!("cannot open the window: {error:#}");
            cx.update(|cx| cx.quit());
        }
    })
    .detach();
    cx.activate(true);
}

/// Desktop and iOS entry point (main.rs).
#[cfg(not(any(target_os = "android", target_family = "wasm")))]
pub fn main() -> Result<(), parallax::platform::Error> {
    env_logger::Builder::from_env(env_logger::Env::default().default_filter_or("warn")).init();
    let mut arguments = std::env::args()
        .skip_while(|argument| argument != "--at")
        .skip(1);
    let at = arguments
        .next()
        .and_then(|seconds| seconds.parse().ok())
        .and_then(|seconds| Duration::try_from_secs_f64(seconds).ok());
    parallax::run(move |cx| open_window(at, cx))
}

/// The window opens with Android's surface, so there is nothing to launch before it.
#[cfg(target_os = "android")]
fn launch(_: &mut App) {}

#[cfg(target_os = "android")]
fn open_android_window(cx: &mut App) {
    open_window(None, cx);
}

#[cfg(target_os = "android")]
parallax::android_main!(launch, open_android_window);

/// Web entry point. A browser gives GPUI no fonts: hello's Noto Sans (OFL).
#[cfg(target_family = "wasm")]
#[wasm_bindgen::prelude::wasm_bindgen(start)]
pub fn start() {
    parallax::platform::web_init();
    let started = parallax::run(|cx| {
        let font = include_bytes!("../../../../examples/hello/fonts/NotoSans-Regular.ttf");
        match cx.text_system().add_fonts(vec![font.as_slice().into()]) {
            Ok(()) => open_window(None, cx),
            Err(error) => log::error!("cannot load the embedded font: {error:#}"),
        }
    });
    if let Err(error) = started {
        log::error!("no web platform: {error}");
    }
}
