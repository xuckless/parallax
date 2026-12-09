//! The homepage's "Write it once" sample, a whole app. Between the markers is what site/web/index.html shows,
//! character for character (`tests::homepage_sample_matches`); the `hello` island runs its view, and the test runs
//! its `launch` and `open_window`. The island's Look menu swaps the theme `launch` sets.

// The homepage sample: start
use parallax::prelude::*;

struct Hello {
    taps: u32,
}

impl Render for Hello {
    fn render(
        &mut self,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        div()
            .size_full()
            .flex()
            .flex_col()
            .gap_4()
            .items_center()
            .justify_center()
            .child(format!("Hello, World! ({})", self.taps))
            .child(
                Button::new("hello")
                    .variant(ButtonVariant::Primary)
                    .child("Say hello")
                    .on_click(cx.listener(|this, _: &ClickEvent, _, cx| {
                        this.taps += 1;
                        cx.notify();
                    })),
            )
    }
}

pub fn launch(cx: &mut App) {
    parallax::widgets::init(cx);
    if let Ok(row) = parallax::platform::behaviour::current_behaviour() {
        Theme::neutral(Appearance::Dark, &row).set(cx);
    }
}

pub fn open_window(cx: &mut App) {
    cx.open_window(WindowOptions::default(), |_, cx| {
        cx.new(|_| Hello { taps: 0 })
    })
    .detach_and_log_err(cx);
}

parallax::android_main!(launch, open_window);
// The homepage sample: end

/// The `hello` island: the sample's view, one per window.
pub(crate) fn island(window: &mut Window, cx: &mut App) -> AnyElement {
    window
        .use_keyed_state("hello", cx, |_, _| Hello { taps: 0 })
        .into_any_element()
}

#[cfg(test)]
mod tests {
    use parallax::gpui::TestAppContext;

    /// The page shows this file's sample, and the sample's own launch and window open.
    #[parallax::gpui::test]
    fn homepage_sample_matches(cx: &mut TestAppContext) {
        let source = include_str!("hello.rs");
        let (_, rest) = source
            .split_once("// The homepage sample: start\n")
            .expect("start marker");
        let (sample, _) = rest
            .split_once("// The homepage sample: end")
            .expect("end marker");
        let page = include_str!("../../../site/web/index.html")
            .replace("&lt;", "<")
            .replace("&gt;", ">")
            .replace("&amp;", "&");
        assert!(
            page.contains(sample.trim_end()),
            "site/web/index.html's sample differs from guide/demos/src/hello.rs:\n{sample}"
        );
        cx.update(super::launch);
        cx.update(super::open_window);
        cx.run_until_parked();
        assert_eq!(cx.windows().len(), 1);
    }
}
