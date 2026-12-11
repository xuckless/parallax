use super::*;
use crate::test_support::ratio;
use parallax::gpui::{StyleRefinement, hsla};
use parallax::platform::behaviour::current_behaviour;
use parallax::widgets::text_field::TextFieldPart;
use parallax::widgets::{
    ButtonPart, ButtonVariant, CardPart, DialogPart, MenuPart, Presentation, ProgressPart,
    SegmentedPart, SliderPart, TabBarPart, TabsPart, ToastPart, TogglePart, TooltipPart,
};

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
fn no_accent_draws_composes_baseline_and_an_accent_reseeds() {
    let row = current_behaviour().expect("the host target has a behaviour row");
    // (appearance, role, its widget colour, the colour Compose's default scheme drew on the API 35 emulator, in sRGB).
    type Role = fn(&parallax::widgets::ColorTokens) -> parallax::gpui::Hsla;
    let (primary, container, surface, error, outline): (Role, Role, Role, Role, Role) = (
        |c| c.primary,
        |c| c.secondary,
        |c| c.background,
        |c| c.danger,
        |c| c.border,
    );
    let measured = [
        (Appearance::Light, "primary", primary, 0x6750A4),
        (
            Appearance::Light,
            "secondary container",
            container,
            0xE8DEF8,
        ),
        (Appearance::Light, "surface", surface, 0xFEF7FF),
        (Appearance::Light, "error", error, 0xB3261E),
        (Appearance::Light, "outline variant", outline, 0xCAC4D0),
        (Appearance::Dark, "primary", primary, 0xD0BCFF),
        (Appearance::Dark, "secondary container", container, 0x4A4458),
        (Appearance::Dark, "surface", surface, 0x141218),
        (Appearance::Dark, "error", error, 0xF2B8B5),
        (Appearance::Dark, "outline variant", outline, 0x49454F),
    ];
    for (appearance, role, of, want) in measured {
        let c = build(appearance, &row, None, Contrast::Standard).colors;
        assert_eq!(
            of(&c),
            crate::colour::rgb(want, 1.),
            "{appearance:?} {role}"
        );
    }
    let baseline = build(Appearance::Light, &row, None, Contrast::Standard);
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
    assert_eq!(t.parts.menu_open, MenuOpen::FromAnchor { start_scale: 0.8 });
    assert_eq!(
        t.parts.field.label,
        LabelPlacement::Floating { notch: true }
    );
    assert_eq!(t.size.control(ControlSize::Medium).height, px(40.));
}
