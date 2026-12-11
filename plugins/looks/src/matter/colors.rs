//! Matter's colours: an M3 scheme from a seed (HCT tonal palettes, material-color-utilities through the
//! `material-colors` crate), mapped onto the widgets' colour roles by one table.

use material_colors::{color::Rgb, scheme::Scheme, theme::ThemeBuilder};
use parallax::gpui::{Hsla, Rgba};
use parallax::platform::Contrast;
use parallax::widgets::{Appearance, ColorTokens};

/// The seed when the OS gives no accent (Android before API 31, other targets): M3's baseline purple, `#6750A4`
/// (material-web's `--md-ref-palette-primary40`).
pub(super) const BASELINE_SEED: u32 = 0x6750A4;

/// State layer opacities (Compose `StateTokens` / material-web `--md-*-state-layer-opacity`): hover, press.
const HOVER: f32 = 0.08;
const PRESS: f32 = 0.10;

/// An M3 contrast level (Compose `ContrastLevel`: 0 standard, 1 high; API 34 also has 0.5 medium, which
/// `SystemColors` cannot report).
fn contrast_level(contrast: Contrast) -> f64 {
    match contrast {
        Contrast::Standard => 0.,
        Contrast::More => 1.,
    }
}

pub(super) fn hsla(c: Rgb) -> Hsla {
    crate::colour::rgb(
        (c.red as u32) << 16 | (c.green as u32) << 8 | c.blue as u32,
        1.,
    )
}

/// `color` as an 8-bit seed: the OS accent when `SystemColors` gives one.
pub(super) fn seed_of(color: Hsla) -> Rgb {
    let c = Rgba::from(color);
    let byte = |v: f32| (v.clamp(0., 1.) * 255.).round() as u8;
    Rgb::new(byte(c.r), byte(c.g), byte(c.b))
}

pub(super) fn scheme(seed: Rgb, appearance: Appearance, contrast: Contrast) -> Scheme {
    let schemes = ThemeBuilder::with_source(seed)
        .contrast_level(contrast_level(contrast))
        .build()
        .schemes;
    match appearance {
        Appearance::Light => schemes.light,
        Appearance::Dark => schemes.dark,
    }
}

/// `base` with `on` at `opacity` over it: the state layer as one solid colour.
fn layer(base: Hsla, on: Hsla, opacity: f32) -> Hsla {
    base.blend(on.opacity(opacity))
}

/// Scheme role → widget role. To add a role: a line here (the widgets' `ColorTokens` fields are the targets).
pub(super) fn tokens(scheme: &Scheme, appearance: Appearance) -> ColorTokens {
    let mut t = match appearance {
        Appearance::Light => ColorTokens::NEUTRAL_LIGHT,
        Appearance::Dark => ColorTokens::NEUTRAL_DARK,
    };
    let (surface, on_surface) = (hsla(scheme.surface), hsla(scheme.on_surface));
    let (primary, on_primary) = (hsla(scheme.primary), hsla(scheme.on_primary));
    let (secondary, on_secondary) = (
        hsla(scheme.secondary_container),
        hsla(scheme.on_secondary_container),
    );
    let (error, on_error) = (hsla(scheme.error), hsla(scheme.on_error));
    let raised = hsla(scheme.surface_container);
    t.background = surface;
    t.foreground = on_surface;
    t.surface = raised;
    t.surface_foreground = on_surface;
    t.primary = primary;
    t.primary_foreground = on_primary;
    t.primary_hover = layer(primary, on_primary, HOVER);
    t.primary_active = layer(primary, on_primary, PRESS);
    t.secondary = secondary;
    t.secondary_foreground = on_secondary;
    t.secondary_hover = layer(secondary, on_secondary, HOVER);
    t.secondary_active = layer(secondary, on_secondary, PRESS);
    t.muted = hsla(scheme.surface_container_highest);
    t.muted_foreground = hsla(scheme.on_surface_variant);
    t.accent = layer(surface, on_surface, HOVER);
    t.accent_foreground = on_surface;
    t.danger = error;
    t.danger_foreground = on_error;
    t.danger_hover = layer(error, on_error, HOVER);
    t.danger_active = layer(error, on_error, PRESS);
    t.border = hsla(scheme.outline_variant);
    t.input = hsla(scheme.outline);
    t.ring = hsla(scheme.secondary);
    t.overlay = hsla(scheme.scrim).opacity(0.32);
    t.selection = primary.opacity(0.3);
    t.shadow = hsla(scheme.shadow);
    t
}
