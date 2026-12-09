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
            .child(Switch::new("big", self.big).label("Big").on_change(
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

fn main() -> Result<(), parallax::Error> {
    parallax::app_fixed("Hello", |_, _| Hello { taps: 0, big: false })
}
// The homepage sample: end

/// The `site_once` island: the sample's view, one per window.
pub(crate) fn island(window: &mut Window, cx: &mut App) -> AnyElement {
    window
        .use_keyed_state("site-once", cx, |_, _| Hello { taps: 0, big: false })
        .into_any_element()
}

#[cfg(test)]
mod tests {
    /// The page shows this file's sample (site.tsx's `CODE` template literal), character for character.
    #[test]
    fn homepage_sample_matches() {
        let source = include_str!("once.rs");
        let (_, rest) = source
            .split_once("// The homepage sample: start\n")
            .expect("start marker");
        let (sample, _) = rest
            .split_once("// The homepage sample: end")
            .expect("end marker");
        let page = include_str!("../../../site/home/src/parallax/site.tsx");
        let (_, rest) = page.split_once("const CODE = `").expect("CODE start");
        let (code, _) = rest.split_once("`;").expect("CODE end");
        assert_eq!(
            code,
            sample.trim_end(),
            "site/home/src/parallax/site.tsx's CODE differs from guide/demos/src/once.rs"
        );
    }
}
