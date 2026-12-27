//! Real renders on the host for examples' goldens (docs/looks-checks.md, Gate 10 level 2): GPUI's
//! `TestAppContext` with the wgpu headless renderer (lavapipe in CI) and a cosmic-text system holding only the
//! fonts given, so a render does not depend on the machine's fonts. Linux only: macOS's Metal goldens come with the
//! Apple looks (Wave 24).

use std::{borrow::Cow, sync::Arc};

use gpui::{PlatformTextSystem, TestAppContext};

/// A headless app whose windows render through the wgpu headless renderer; text uses `fonts` only, `family` the
/// fallback for any family not among them.
pub fn app(fonts: Vec<Cow<'static, [u8]>>, family: &str) -> gpui::Result<TestAppContext> {
    let text = Arc::new(gpui_wgpu::CosmicTextSystem::new_without_system_fonts(
        family,
    ));
    text.add_fonts(fonts)?;
    Ok(TestAppContext::builder()
        .with_text_system(text)
        .with_renderer_factory(gpui_platform::current_headless_renderer)
        .build())
}
