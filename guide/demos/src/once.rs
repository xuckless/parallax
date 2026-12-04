//! The homepage's "Write it once" sample, a whole app: between the markers is what site/home/src/parallax/site.tsx
//! shows (`CODE`), character for character. The `site_once` island runs its view.

// The sample is a whole app, so it has a `main` the library never calls.
#![allow(dead_code)]

// The homepage sample: start
use parallax::prelude::*;
use parallax::widgets::button::elastic::*;
use parallax::widgets::{ElasticSwitch, ElasticSwitchState};

struct Hello {
    taps: u32,
    big: Entity<ElasticSwitchState>,
    wave: Entity<ElasticButtonState>,
}

impl Hello {
    fn new(cx: &mut Context<Self>) -> Self {
        let big = cx.new(|cx| ElasticSwitchState::new(false, cx));
        let wave = cx.new(|cx| ElasticButtonState::new(Icon::Plus, cx));
        cx.observe(&big, |_, _, cx| cx.notify()).detach();
        cx.subscribe(&wave, |this, _, _: &ButtonClicked, cx| {
            this.taps += 1;
            cx.notify();
        })
        .detach();
        Self { taps: 0, big, wave }
    }
}

impl Render for Hello {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let size = if self.big.read(cx).on() { 20. } else { 16. };
        let text = match self.taps {
            0 => "Hello, World!".to_string(),
            n => format!("Hello ×{n}"),
        };
        div()
            .size_full().flex().flex_col().gap_4()
            .items_center().justify_center()
            .child(div().text_size(px(size)).whitespace_nowrap().child(text))
            .child(ElasticSwitch::new(&self.big).label("Big").width(120.))
            .child(ElasticButton::new(&self.wave, "Say hello"))
    }
}

fn main() {
    let _ = parallax::run(|cx| {
        parallax::widgets::init(cx);
        let _ = cx.open_window(WindowOptions::default(), |_, cx| cx.new(Hello::new));
    });
}
// The homepage sample: end

/// The `site_once` island: the sample's view, one per window.
pub(crate) fn island(window: &mut Window, cx: &mut App) -> AnyElement {
    window
        .use_keyed_state("site-once", cx, |_, cx| Hello::new(cx))
        .into_any_element()
}
