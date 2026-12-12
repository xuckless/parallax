//! An app's own inlay (guide/inlays.md): `inlays/wheel.toml` says what a wheel is, `cargo parallax inlays` writes
//! `src/generated.rs` and the Swift and Kotlin bases from it, and `apple/` and `android/` hold the OS's own wheels.

mod fallback;
mod generated;

use generated::{Wheel, WheelInlayExt as _};
use parallax::prelude::*;
use parallax::widgets::{Section, Text};
use parallax_inlay::Inlay;

const FLAVOURS: [&str; 5] = ["Vanilla", "Mango", "Pistachio", "Coffee", "Black sesame"];

pub struct Order {
    flavour: i32,
}

impl Order {
    pub fn new(_: &mut Window, _: &mut Context<Self>) -> Self {
        Self { flavour: 1 }
    }
}

impl Render for Order {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let items = FLAVOURS.map(SharedString::from).to_vec();
        let order = cx.entity();
        Section::new("Ice cream")
            .child(
                Inlay::new("flavour", Wheel::new(items, self.flavour))
                    .label("Flavour")
                    .background(cx.theme().colors.background)
                    .on_changed(move |flavour, _, cx| {
                        order.update(cx, |order, cx| {
                            order.flavour = flavour;
                            cx.notify();
                        });
                    }),
            )
            .child(Text::body(format!(
                "One scoop of {}.",
                FLAVOURS[self.flavour as usize]
            )))
    }
}

parallax::android_app!("Wheel", Order::new);

/// Web entry point: wasm-bindgen runs it when the module loads.
#[cfg(target_family = "wasm")]
#[wasm_bindgen::prelude::wasm_bindgen(start)]
pub fn start() {
    parallax::platform::web_init();
    if let Err(error) = parallax::app("Wheel", Order::new) {
        log::error!("no web platform: {error}");
    }
}
