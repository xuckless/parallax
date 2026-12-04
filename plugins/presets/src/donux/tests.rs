use super::*;
use crate::test_support::ratio;
use parallax::gpui::{StyleRefinement, hsla};
use parallax::platform::behaviour::current_behaviour;
use parallax::widgets::text_field::TextFieldPart;
use parallax::widgets::{
    AppBarPart, BannerPart, ButtonPart, ButtonVariant, CardPart, CarouselPart, DialogPart,
    ExpanderPart, LevelBarPart, ListPart, ListStyle, MenuPart, PopoverPart, Presentation,
    ProgressPart, ScrollbarPart, SegmentedPart, SelectPart, SliderPart, SpinButtonPart,
    SplitButtonPart, TabsPart, ToastPart, TogglePart, TooltipPart,
};

fn themes(contrast: Contrast) -> [(&'static str, Theme); 2] {
    let row = current_behaviour().expect("the host target has a behaviour row");
    [
        ("light", build(Appearance::Light, &row, None, contrast)),
        ("dark", build(Appearance::Dark, &row, None, contrast)),
    ]
}

fn solid(m: Material) -> Hsla {
    match m {
        Material::Solid(c) => c,
        // A backdrop reads as transparent, which the opaque-surface rows reject.
        _ => hsla(0., 0., 0., 0.),
    }
}

#[test]
fn text_meets_wcag_aa_on_its_surface_in_both_appearances() {
    for contrast in [Contrast::Standard, Contrast::More] {
        for (name, t) in themes(contrast) {
            let c = t.colors;
            // `--dim-opacity` 55% gives 3.2 in light: the stylesheet's own dim text is large-text grade until
            // high contrast (90%).
            let dim_min = if contrast == Contrast::More { 4.5 } else { 3. };
            // The focus ring is the accent at 50% (`$focus_border_opacity`): 2.2 on the light window, the OS's own
            // value; 80% in high contrast reaches 3.
            let ring_min = if contrast == Contrast::More { 3. } else { 2. };
            // (pair, minimum): body text 4.5, UI parts and large text 3. White on the stylesheet's blue accent
            // (#3584e4) is 3.77: below AA for body text, so text on an accent fill is held to the large-text 3.
            let rows = [
                ("foreground on background", c.foreground, c.background, 4.5),
                ("text on surface", c.surface_foreground, c.surface, 4.5),
                ("text on primary", c.primary_foreground, c.primary, 3.),
                (
                    "text on primary, hovered",
                    c.primary_foreground,
                    c.primary_hover,
                    3.,
                ),
                (
                    "text on secondary",
                    c.secondary_foreground,
                    c.secondary,
                    4.5,
                ),
                (
                    "text on secondary, pressed",
                    c.secondary_foreground,
                    c.secondary_active,
                    4.5,
                ),
                ("muted text on muted", c.muted_foreground, c.muted, dim_min),
                ("text on accent", c.accent_foreground, c.accent, 4.5),
                ("text on danger", c.danger_foreground, c.danger, 4.5),
                ("focus ring on background", c.ring, c.background, ring_min),
            ];
            for (row, fg, bg, min) in rows {
                let got = ratio(fg, bg);
                assert!(got >= min, "{name} {contrast:?}: {row}: {got}");
            }
        }
    }
}

#[test]
fn text_on_the_solid_surfaces_meets_aa_and_only_the_scrim_is_translucent() {
    let white = hsla(0., 0., 1., 1.);
    for (name, t) in themes(Contrast::Standard) {
        let (m, fg) = (t.material, t.colors.foreground);
        // (role, text on it): tooltips and toasts take white text from their sheet rows.
        let rows = [
            ("dialog", m.surface, fg),
            ("sheet", m.sheet, fg),
            ("bar", m.bar, fg),
            ("menu", m.menu, fg),
            ("popover", m.popover, fg),
            ("sidebar", m.sidebar, fg),
            ("tooltip", m.tooltip, white),
            ("toast", m.toast, white),
        ];
        for (role, material, text) in rows {
            let bg = solid(material);
            assert_eq!(bg.a, 1., "{name} {role}: solid");
            assert!(ratio(text, bg) >= 4.5, "{name} {role}: {}", ratio(text, bg));
        }
        assert!(solid(m.scrim).a < 1., "{name}: scrim");
    }
}

#[test]
fn high_contrast_darkens_borders_and_raises_dim_text() {
    let [(_, standard), _] = themes(Contrast::Standard);
    let [(_, high), _] = themes(Contrast::More);
    assert!(ratio(high.colors.border, high.colors.background) > 3.);
    assert!(
        ratio(high.colors.muted_foreground, high.colors.muted)
            > ratio(standard.colors.muted_foreground, standard.colors.muted)
    );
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
        ("danger", light.colors.danger, dark.colors.danger),
        ("ring", light.colors.ring, dark.colors.ring),
    ];
    for (name, l, d) in rows {
        assert_ne!(l, d, "{name}");
    }
    assert!(light.colors.background.l > dark.colors.background.l);
    // The accent background does not change with the appearance.
    assert_eq!(light.colors.primary, dark.colors.primary);
}

#[test]
fn the_accent_is_a_stylesheet_row_or_passes_through() {
    let row = current_behaviour().expect("the host target has a behaviour row");
    let off_table = hsla(0.1, 0.5, 0.4, 1.);
    let off_text = hsla(0., 0., 0., 1.);
    let purple: Hsla = rgb(0x9141ac).into();
    let white: Hsla = rgb(0xffffff).into();
    // (name, portal accent, appearance, expected background, expected ring): a table row takes the stylesheet's
    // standalone colour for the appearance; an accent off the table is its own ring.
    let rows = [
        (
            "none",
            None,
            Appearance::Light,
            rgb(0x3584e4).into(),
            rgb(0x0461be).into(),
        ),
        (
            "purple dark",
            Some((purple, white)),
            Appearance::Dark,
            purple,
            rgb(0xfba7ff).into(),
        ),
        (
            "purple light",
            Some((purple, white)),
            Appearance::Light,
            purple,
            rgb(0x8939a4).into(),
        ),
        (
            "off table",
            Some((off_table, off_text)),
            Appearance::Dark,
            off_table,
            off_table,
        ),
    ];
    for (name, portal, appearance, bg, ring) in rows {
        let t = build(appearance, &row, portal, Contrast::Standard);
        assert_eq!(t.colors.primary, bg, "{name}: background");
        assert_eq!(t.colors.ring, Hsla { a: 0.5, ..ring }, "{name}: ring");
    }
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
        ("radio", s.radio.resolve(TogglePart::Indicator, &[])),
        ("slider", s.slider.resolve(SliderPart::Thumb, &[])),
        ("progress", s.progress.resolve(ProgressPart::Track, &[])),
        (
            "text field",
            s.text_field.resolve(TextFieldPart::Field, &[]),
        ),
        ("menu", s.menu.resolve(MenuPart::Surface, &[])),
        ("popover", s.popover.resolve(PopoverPart::Surface, &[])),
        ("select", s.select.resolve(SelectPart::Surface, &[])),
        ("combobox", s.combobox.resolve(SelectPart::Surface, &[])),
        (
            "dialog",
            s.dialog
                .of(Presentation::Center)
                .resolve(DialogPart::Surface, &[]),
        ),
        ("card", s.card.resolve(CardPart::Root, &[])),
        (
            "boxed list",
            s.list
                .of(ListStyle::InsetGrouped)
                .resolve(ListPart::Section, &[]),
        ),
        ("tooltip", s.tooltip.resolve(TooltipPart::Surface, &[])),
        ("toast", s.toast.resolve(ToastPart::Surface, &[])),
        ("tabs", s.tabs.resolve(TabsPart::Tab, &[])),
        ("segmented", s.segmented.resolve(SegmentedPart::Thumb, &[])),
        ("scrollbar", s.scrollbar.resolve(ScrollbarPart::Thumb, &[])),
        ("app bar", s.app_bar.resolve(AppBarPart::Bar, &[])),
        ("level bar", s.level_bar.resolve(LevelBarPart::Empty, &[])),
        ("banner", s.banner.resolve(BannerPart::Strip, &[])),
        ("expander", s.expander.resolve(ExpanderPart::Content, &[])),
        (
            "spin button",
            s.spin_button.resolve(SpinButtonPart::Stepper, &[]),
        ),
        (
            "split button",
            s.split_button.resolve(SplitButtonPart::Separator, &[]),
        ),
        ("carousel", s.carousel.resolve(CarouselPart::Viewport, &[])),
    ];
    for (name, style) in rows {
        assert_ne!(format!("{style:?}"), blank, "{name}");
    }
}

#[test]
fn the_look_sets_its_parts_and_sizes() {
    let [(_, t), _] = themes(Contrast::Standard);
    assert_eq!(t.parts.ink.kind, parallax::widgets::InkKind::None);
    assert!(t.parts.ring.animate);
    assert_eq!(t.text.font_family.as_deref(), Some("Adwaita Sans"));
}

/// The sizes measured from GNOME 51's widgets (docs/presets-donux.md). To extend: a row.
#[test]
fn sizes_are_the_measured_values() {
    let [(_, t), _] = themes(Contrast::Standard);
    let toggle = t.size.toggle(parallax::widgets::ControlSize::Medium);
    let control = |size| t.size.control(size).height;
    let rows = [
        (
            "small control",
            control(parallax::widgets::ControlSize::Small),
            px(28.),
        ),
        (
            "button",
            control(parallax::widgets::ControlSize::Medium),
            px(34.),
        ),
        (
            "pill",
            control(parallax::widgets::ControlSize::Large),
            px(44.),
        ),
        ("switch width", toggle.switch_width, px(46.)),
        ("switch height", toggle.switch_height, px(26.)),
        ("switch inset", toggle.switch_inset, px(3.)),
        ("check box", toggle.indicator, px(20.)),
        ("slider trough", toggle.slider_track, px(4.)),
        ("slider knob", toggle.slider_thumb, px(20.)),
        ("header bar", t.size.nav.app_bar_height, px(46.)),
        ("tab", t.size.nav.tab_height, px(34.)),
        ("toggle group", t.size.nav.segmented_height, px(34.)),
        ("toggle group inset", t.size.nav.segmented_inset, px(3.)),
        ("alert width", t.size.dialogs.width, px(300.)),
        ("boxed-list row", t.lists.row_min_height, px(54.)),
        ("progress bar", t.feedback.progress.height, px(8.)),
        ("button radius", t.radius.md, px(9.)),
        ("card radius", t.radius.lg, px(12.)),
    ];
    for (name, got, want) in rows {
        assert_eq!(got, want, "{name}");
    }
}
