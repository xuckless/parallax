//! The homepage's "Write it once" sample, a whole app: between the markers is what site/home/src/parallax/site.tsx
//! shows (`CODE`), character for character. The `site_once` island runs its view.

// The sample is a whole app, so it has a `main` the library never calls.
#![allow(dead_code)]

// The homepage sample: start
use parallax::prelude::*;
use parallax::widgets::generic::{Button, Switch};

struct Hello {
    taps: u32,
    big: bool,
}

impl Render for Hello {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let size = if self.big { 20. } else { 16. };
        let text = match self.taps {
            0 => "Hello, World!".to_string(),
            n => format!("Hello ×{n}"),
        };
        div()
            .size_full().flex().flex_col().gap_4()
            .items_center().justify_center()
            .child(div().text_size(px(size)).whitespace_nowrap().child(text))
            .child(Switch::new("big", self.big).label("Big").width(120.).on_change(
                cx.listener(|this, on: &bool, _, cx| {
                    this.big = *on;
                    cx.notify();
                }),
            ))
            .child(Button::new("wave", "Say hello").on_click(cx.listener(|this, _, _, cx| {
                this.taps += 1;
                cx.notify();
            })))
    }
}

fn main() {
    let _ = parallax::run(|cx| {
        parallax::widgets::init(cx);
        let _ = cx.open_window(WindowOptions::default(), |_, cx| {
            cx.new(|_| Hello { taps: 0, big: false })
        });
    });
}
// The homepage sample: end

/// The `site_once` island: the sample's view, one per window.
pub(crate) fn island(window: &mut Window, cx: &mut App) -> AnyElement {
    window
        .use_keyed_state("site-once", cx, |_, _| Hello { taps: 0, big: false })
        .into_any_element()
}
