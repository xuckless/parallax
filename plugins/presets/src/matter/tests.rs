use super::*;
use parallax::gpui::{Rgba, StyleRefinement, hsla};
use parallax::platform::behaviour::current_behaviour;
use parallax::widgets::text_field::TextFieldPart;
use parallax::widgets::{
    ButtonPart, ButtonVariant, CardPart, DialogPart, MenuPart, Presentation, ProgressPart,
    SegmentedPart, SliderPart, TabBarPart, TabsPart, ToastPart, TogglePart, TooltipPart,
};

/// WCAG relative luminance contrast of two opaque colours.
fn ratio(a: Hsla, b: Hsla) -> f32 {
    let lum = |c: Hsla| {
        let c = Rgba::from(c);
        let lin = |v: f32| match v <= 0.03928 {
            true => v / 12.92,
            false => ((v + 0.055) / 1.055).powf(2.4),
        };
        0.2126 * lin(c.r) + 0.7152 * lin(c.g) + 0.0722 * lin(c.b)
    };
    let (hi, lo) = (lum(a).max(lum(b)), lum(a).min(lum(b)));
    (hi + 0.05) / (lo + 0.05)
}

fn themes(contrast: Contrast) -> [(&'static str, Theme); 2] {
    let row = current_behaviour().expect("the host target has a behaviour row");
    [
        ("light", build(Appearance::Light, &row, None, contrast)),
        ("dark", build(Appearance::Dark, &row, None, contrast)),
    ]
}

#[test]
fn text_meets_wcag_aa_on_its_surface_in_both_appearances() {
    for (name, t) in themes(Contrast::Standard) {
        let c = t.colors;
        // (pair, minimum): body text 4.5, UI parts and large text 3.
        let rows = [
            ("foreground on background", c.foreground, c.background, 4.5),
            ("text on surface", c.surface_foreground, c.surface, 4.5),
            ("text on primary", c.primary_foreground, c.primary, 4.5),
            (
                "text on primary, hovered",
                c.primary_foreground,
                c.primary_hover,
                4.5,
            ),
            (
                "text on secondary",
                c.secondary_foreground,
                c.secondary,
                4.5,
            ),
            ("muted text on muted", c.muted_foreground, c.muted, 4.5),
            ("text on accent", c.accent_foreground, c.accent, 4.5),
            ("text on danger", c.danger_foreground, c.danger, 4.5),
            (
                "text field outline on background",
                c.input,
                c.background,
                3.,
            ),
            ("focus ring on background", c.ring, c.background, 3.),
        ];
        for (row, fg, bg, min) in rows {
            assert!(ratio(fg, bg) >= min, "{name}: {row}: {}", ratio(fg, bg));
        }
    }
}

#[test]
fn high_contrast_raises_the_pairs_that_matter() {
    let [(_, standard), _] = themes(Contrast::Standard);
    let [(_, high), _] = themes(Contrast::More);
    let pair = |t: &Theme| ratio(t.colors.muted_foreground, t.colors.background);
    assert!(pair(&high) > pair(&standard));
}

#[test]
fn light_and_dark_differ_where_they_should() {
    let [(_, light), (_, dark)] = themes(Contrast::Standard);
    let rows = [
        (
            "background",
            light.colors.background,
            dark.colors.background,
        ),
        (
            "foreground",
            light.colors.foreground,
            dark.colors.foreground,
        ),
        ("surface", light.colors.surface, dark.colors.surface),
        ("primary", light.colors.primary, dark.colors.primary),
    ];
    for (name, l, d) in rows {
        assert_ne!(l, d, "{name}");
    }
    assert!(light.colors.background.l > dark.colors.background.l);
}

#[test]
fn the_baseline_seed_gives_the_m3_baseline_primary_and_an_accent_reseeds() {
    let row = current_behaviour().expect("the host target has a behaviour row");
    let baseline = build(Appearance::Light, &row, None, Contrast::Standard);
    // TonalSpot keeps the seed's hue (the seed 0x6750A4 is hue 0.7123); the generated primary is tone 40 of a
    // chroma-36 palette (#65558F), not the hand-made baseline #6750A4.
    assert!(
        (baseline.colors.primary.h - 0.7123).abs() < 0.01,
        "{}",
        baseline.colors.primary.h
    );
    let green = hsla(0.33, 0.7, 0.4, 1.);
    let seeded = build(Appearance::Light, &row, Some(green), Contrast::Standard);
    assert_ne!(seeded.colors.primary, baseline.colors.primary);
    let hue = seeded.colors.primary.h;
    assert!(hue > 0.2 && hue < 0.45, "{hue}");
}

#[test]
fn every_widget_has_a_sheet_row() {
    let [(_, t), _] = themes(Contrast::Standard);
    let blank = format!("{:?}", StyleRefinement::default());
    let s = &t.styles;
    let rows = [
        (
            "button",
            s.button
                .of(ButtonVariant::Primary)
                .resolve(ButtonPart::Surface, &[]),
        ),
        (
            "button outline",
            s.button
                .of(ButtonVariant::Outline)
                .resolve(ButtonPart::Surface, &[]),
        ),
        ("switch", s.switch.resolve(TogglePart::Indicator, &[])),
        ("checkbox", s.checkbox.resolve(TogglePart::Indicator, &[])),
        ("slider", s.slider.resolve(SliderPart::Thumb, &[])),
        ("progress", s.progress.resolve(ProgressPart::Track, &[])),
        (
            "text field",
            s.text_field.resolve(TextFieldPart::Field, &[]),
        ),
        ("menu", s.menu.resolve(MenuPart::Surface, &[])),
        (
            "dialog",
            s.dialog
                .of(Presentation::Center)
                .resolve(DialogPart::Surface, &[]),
        ),
        ("card", s.card.resolve(CardPart::Root, &[])),
        ("tooltip", s.tooltip.resolve(TooltipPart::Surface, &[])),
        ("toast", s.toast.resolve(ToastPart::Surface, &[])),
        ("tab bar", s.tab_bar.resolve(TabBarPart::Indicator, &[])),
        ("tabs", s.tabs.resolve(TabsPart::Indicator, &[])),
        ("segmented", s.segmented.resolve(SegmentedPart::Track, &[])),
    ];
    for (name, style) in rows {
        assert_ne!(format!("{style:?}"), blank, "{name}");
    }
}

#[test]
fn the_look_sets_its_parts_and_sizes() {
    let [(_, t), _] = themes(Contrast::Standard);
    assert_eq!(t.parts.ink.kind, InkKind::Ripple);
    assert_eq!(
        t.parts.switch_thumb.pressed,
        Some(parallax::gpui::size(px(28.), px(28.)))
    );
    assert_eq!(t.parts.menu_open.origin, MenuOrigin::Anchor);
    assert_eq!(t.parts.field.label, LabelPlacement::Floating);
    assert_eq!(t.size.control(ControlSize::Medium).height, px(40.));
}
