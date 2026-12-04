//! The twin: the same harness view in a headless GPUI app on the wgpu headless renderer, so the harness can read the
//! pixels it draws (the loupe, shot.png). The Wayland window has no readback.

use std::sync::Arc;

use parallax::gpui::{AppContext as _, HeadlessAppContext, Pixels, Size, WindowHandle};
use parallax::widgets::slider::elastic::ElasticModel;
use parallax::widgets::{Appearance, Theme};

use crate::harness::{Data, Harness};

#[derive(Default)]
pub struct Twin {
    app: Option<(HeadlessAppContext, WindowHandle<Harness>, Size<Pixels>, f32)>,
}

impl Twin {
    pub fn render(
        &mut self,
        data: Data,
        model: ElasticModel,
        viewport: Size<Pixels>,
        scale: f32,
    ) -> anyhow::Result<image::RgbaImage> {
        if !matches!(&self.app, Some((_, _, size, s)) if *size == viewport && *s == scale) {
            // Same text system as the Linux platform's.
            let text = Arc::new(gpui_wgpu::CosmicTextSystem::new("IBM Plex Sans"));
            let mut cx = HeadlessAppContext::with_platform(
                text,
                Arc::new(()),
                gpui_platform::current_headless_renderer,
            );
            cx.update(|cx| {
                if let Ok(behaviour) = parallax::platform::behaviour::current_behaviour() {
                    Theme::neutral(Appearance::Dark, &behaviour).set(cx);
                }
            });
            let window = cx.open_window(viewport, |window, cx| {
                cx.new(|cx| Harness::new(true, window, cx))
            })?;
            cx.simulate_window_scale_factor_change(window.into(), scale);
            self.app = Some((cx, window, viewport, scale));
        }
        let Some((cx, window, ..)) = &mut self.app else {
            anyhow::bail!("no twin");
        };
        let appearance = if data.dark {
            Appearance::Dark
        } else {
            Appearance::Light
        };
        cx.update(|cx| {
            if let Ok(behaviour) = parallax::platform::behaviour::current_behaviour() {
                Theme::neutral(appearance, &behaviour).set(cx);
            }
        });
        let handle = *window;
        cx.update(|cx| {
            handle.update(cx, |h, _, cx| {
                // Width first, so the frozen model keeps its own position.
                let mut model = model.clone();
                model.width = model.width.max(1.);
                h.show_frozen(data.clone(), model, cx);
            })
        })?;
        // Two draws: the first lays out and lets the parts hook report, the second paints the bounds overlay from it.
        for _ in 0..2 {
            cx.run_until_parked();
            cx.update_window(handle.into(), |_, window, cx| window.draw(cx).clear(cx))?;
        }
        cx.capture_screenshot(handle.into())
    }
}
