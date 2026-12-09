//! The ten-line app (docs/facade-app.md): `parallax::app` opens one window with this view as a Scaffold's scrolling
//! body; `android_app!` and `start` are the same app on Android and the web.

use parallax::prelude::*;
use parallax::widgets::{Section, Text};

pub struct Hello {
    taps: usize,
}

impl Hello {
    pub fn new(_: &mut Window, _: &mut Context<Self>) -> Self {
        Self { taps: 0 }
    }
}

impl Render for Hello {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        Section::new("Hello")
            .description("parallax::app: one window, the theme, the Scaffold.")
            .child(Text::body(format!("Tapped {} times", self.taps)))
            .child(
                Button::new("tap")
                    .label("Tap")
                    .on_click(cx.listener(|hello, _, _, cx| {
                        hello.taps += 1;
                        cx.notify();
                    })),
            )
    }
}

parallax::android_app!("Hello", Hello::new);

/// Web entry point: wasm-bindgen runs it when the module loads.
#[cfg(target_family = "wasm")]
#[wasm_bindgen::prelude::wasm_bindgen(start)]
pub fn start() {
    parallax::platform::web_init();
    if let Err(error) = parallax::app("Hello", Hello::new) {
        log::error!("no web platform: {error}");
    }
}
