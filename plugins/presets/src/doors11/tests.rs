//! Doors11's table tests: every sheet resolves, the appearances differ, text meets WCAG AA.
#![allow(clippy::panic, clippy::expect_used)]

use parallax::gpui::{Hsla, Rgba, StyleRefinement};
use parallax::platform::Contrast;
use parallax::platform::behaviour::current_behaviour;
use parallax::widgets::{
    Appearance, ButtonPart, ButtonVariant, MenuPart, SelectPart, SliderPart, State, TogglePart,
};

use super::*;

/// The system colours of Windows' "Night sky" high-contrast theme, as a fixture.
const FIXTURE: HighContrast = HighContrast {
    window: 0xFF000000,
    window_text: 0xFFFFFFFF,
    gray_text: 0xFF3FF23F,
    button_face: 0xFF000000,
    button_text: 0xFFFFFFFF,
};

fn theme_in(appearance: Appearance, contrast: Contrast) -> Theme {
    let row = current_behaviour().expect("the host target has a behaviour row");
    let accent = Accent::new(argb(DEFAULT_ACCENT));
    match contrast {
        Contrast::Standard => build(appearance, &row, accent, None),
        Contrast::More => build(appearance, &row, accent.flat(), Some(FIXTURE)),
    }
}

/// `over` composited on the opaque `under`, as sRGB.
fn flatten(over: Hsla, under: Rgba) -> Rgba {
    let o: Rgba = over.into();
    let mix = |a: f32, b: f32| a * o.a + b * (1. - o.a);
    Rgba {
        r: mix(o.r, under.r),
        g: mix(o.g, under.g),
        b: mix(o.b, under.b),
        a: 1.,
    }
}

fn luminance(c: Rgba) -> f32 {
    let lin = |v: f32| {
        if v <= 0.04045 {
            v / 12.92
        } else {
            ((v + 0.055) / 1.055).powf(2.4)
        }
    };
    0.2126 * lin(c.r) + 0.7152 * lin(c.g) + 0.0722 * lin(c.b)
}

fn ratio(fg: Hsla, bg: Hsla, under: Hsla) -> f32 {
    let base: Rgba = under.into();
    let bg = flatten(bg, base);
    let fg = flatten(fg, bg);
    let (a, b) = (luminance(fg), luminance(bg));
    (a.max(b) + 0.05) / (a.min(b) + 0.05)
}

#[test]
fn text_on_surfaces_meets_wcag_aa_in_every_appearance_and_contrast() {
    for contrast in [Contrast::Standard, Contrast::More] {
        for appearance in [Appearance::Light, Appearance::Dark] {
            let c = theme_in(appearance, contrast).colors;
            // (name, text, surface, minimum): 4.5 body, 3 UI parts.
            let rows = [
                ("foreground on background", c.foreground, c.background, 4.5),
                (
                    "foreground on surface",
                    c.surface_foreground,
                    c.surface,
                    4.5,
                ),
                ("muted text on surface", c.muted_foreground, c.surface, 4.5),
                (
                    "text on secondary",
                    c.secondary_foreground,
                    c.secondary,
                    4.5,
                ),
                ("text on primary", c.primary_foreground, c.primary, 4.5),
                (
                    "text on primary hover",
                    c.primary_foreground,
                    c.primary_hover,
                    4.5,
                ),
                (
                    "text on primary active",
                    c.primary_foreground,
                    c.primary_active,
                    4.5,
                ),
                ("text on danger", c.danger_foreground, c.danger, 4.5),
                ("input border on surface", c.input, c.surface, 3.),
                ("focus ring on surface", c.ring, c.surface, 3.),
            ];
            for (name, fg, bg, min) in rows {
                let r = ratio(fg, bg, c.surface);
                assert!(
                    r >= min,
                    "{contrast:?} {appearance:?} {name}: {r:.2} < {min}"
                );
            }
        }
    }
}

#[test]
fn light_and_dark_differ_and_more_contrast_changes_strokes() {
    let (light, dark) = (
        theme_in(Appearance::Light, Contrast::Standard),
        theme_in(Appearance::Dark, Contrast::Standard),
    );
    assert_ne!(light.colors, dark.colors);
    assert_ne!(light.colors.background, dark.colors.background);
    let more = theme_in(Appearance::Light, Contrast::More);
    assert_ne!(more.colors.border, light.colors.border);
}

#[test]
fn every_sheet_the_look_styles_resolves_to_a_style() {
    let t = theme_in(Appearance::Light, Contrast::Standard);
    let blank = format!("{:?}", StyleRefinement::default());
    let styled = |name: &str, style: StyleRefinement| {
        assert_ne!(format!("{style:?}"), blank, "{name} has no row");
    };
    styled(
        "button primary",
        t.styles
            .button
            .of(ButtonVariant::Primary)
            .resolve(ButtonPart::Surface, &[State::Hovered]),
    );
    styled(
        "button ghost",
        t.styles
            .button
            .of(ButtonVariant::Ghost)
            .resolve(ButtonPart::Surface, &[State::Pressed]),
    );
    styled(
        "checkbox",
        t.styles
            .checkbox
            .resolve(TogglePart::Indicator, &[State::Checked]),
    );
    styled("radio", t.styles.radio.resolve(TogglePart::Indicator, &[]));
    styled(
        "switch thumb",
        t.styles
            .switch
            .resolve(TogglePart::Thumb, &[State::Checked]),
    );
    styled(
        "slider inner thumb",
        t.styles
            .slider
            .resolve(SliderPart::InnerThumb, &[State::Pressed]),
    );
    styled(
        "text field",
        t.styles.text_field.resolve(
            parallax::widgets::text_field::TextFieldPart::Field,
            &[State::Focused],
        ),
    );
    styled(
        "select",
        t.styles
            .select
            .resolve(SelectPart::Option, &[State::Hovered]),
    );
    styled(
        "menu",
        t.styles.menu.resolve(MenuPart::Item, &[State::Hovered]),
    );
}

#[test]
fn the_accent_ramp_follows_the_oss_default_in_lightness() {
    let [base, light2, light3, dark1, dark2] = Accent::default_ramp();
    let ramp = Accent::new(base);
    for (name, got, want) in [
        ("light2", ramp.light2, light2),
        ("light3", ramp.light3, light3),
        ("dark1", ramp.dark1, dark1),
        ("dark2", ramp.dark2, dark2),
    ] {
        assert!(
            (got.l - want.l).abs() < 0.01,
            "{name}: {} vs {}",
            got.l,
            want.l
        );
    }
}

#[test]
fn acrylic_rows_match_the_resources_and_mica_swaps_the_bars() {
    for (appearance, tint, opacity, luminosity) in [
        (Appearance::Light, 0xFFFCFCFC, 0.0, 0.85),
        (Appearance::Dark, 0xFF2C2C2C, 0.15, 0.96),
    ] {
        let Material::Backdrop(m) = acrylic(appearance) else {
            panic!("acrylic is a backdrop")
        };
        assert_eq!(
            (m.tint, m.milk, m.luminosity, m.frost),
            (argb(tint), opacity, luminosity, 30.),
            "{appearance:?}"
        );
    }
    let t = on_mica(theme_in(Appearance::Dark, Contrast::Standard), Mica::Alt);
    assert_eq!(t.material.bar, Material::Solid(argb(0x733A3A3A)));
}
