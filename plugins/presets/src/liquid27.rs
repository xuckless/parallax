// Values ported from Flutter's cupertino library (`packages/flutter/lib/src/cupertino/`: `colors.dart`, `switch.dart`,
// `slider.dart`, `sliding_segmented_control.dart`, `dialog.dart`, `nav_bar.dart`, `bottom_tab_bar.dart`, `button.dart`,
// `text_field.dart`) @ Flutter 3.50.1. Copyright 2014 The Flutter Authors. BSD-3-Clause, see third_party/flutter/LICENSE.
// Glass rows: the owner's glass shader (private) @ 8bba8d9, `SYSTEMS` iOS row and `widgets.ts` house rows.
// Ledger rows: third_party/flutter/PORTED.md, third_party/owner-glass/PORTED.md.
//
// Dropped: Flutter's widget code (only sizes, colours, curves and springs are taken); every iOS 26+ size Flutter does not
// have is a constant marked `measure:` (the end phase measures it from the reference app). Apple's HIG and Liquid Glass
// material are reference only: no asset or value is copied from them.

//! The liquid27 look (iOS 27: system colours, Dynamic Type, glass bars and menus), as theme data over parallax-widgets
//! (docs/presets-liquid27.md). Parity table: section 9.2. Glass behaviours (merge, glow, morph, stretch, edge fade,
//! the sheet per detent) are `MaterialTokens::glass` rows.

use std::time::Duration;

use parallax::gpui::{
    self, BackdropMaterial, CornerShape, FontFallbacks, FontWeight, Hsla, hsla, px,
};
use parallax::motion::{Curves, Spring, Timing};
use parallax::platform::behaviour::Behaviour;
use parallax::widgets::{
    Appearance, ButtonPart, ButtonVariant, ColorTokens, DialogPart, Material, MaterialTokens,
    MenuOrigin, MenuPart, PopoverPart, SegmentedPart, SliderPart, State, Theme, ToastPart,
    TogglePart, TypeStyle,
};

/// The system UI font, then faces for targets without it. SF is not redistributable: Apple targets resolve the first
/// name to the system font (HIG: reference only), the rest name open faces.
const FONT: &str = ".SystemUIFont";
const FONT_FALLBACKS: [&str; 3] = ["Inter", "Roboto", "Noto Sans"];

/// `0xRRGGBB` and an alpha as a colour.
fn rgb(hex: u32, alpha: f32) -> Hsla {
    let rgb_to_hsla = |hex| Hsla::from(gpui::rgb(hex));
    Hsla {
        a: alpha,
        ..rgb_to_hsla(hex)
    }
}

/// The colour for `appearance`: (light, dark). Add a colour as a row; every role names its UIKit semantic colour.
fn pick(appearance: Appearance, light: Hsla, dark: Hsla) -> Hsla {
    [light, dark][appearance as usize]
}

/// UIKit semantic colours as Flutter's `CupertinoColors` (colors.dart) has them: (role, light, dark). `systemBlue`
/// 007AFF / 0A84FF, `systemGreen` 34C759 / 30D158, `systemRed` FF3B30 / FF453A, `systemGrey5` E5E5EA / 2C2C2E,
/// `systemGrey6` F2F2F7 / 1C1C1E, `tertiarySystemFill` 767680 at 12 % / 24 %, `separator` 3C3C43 at 29 % / 545458 at 60 %,
/// `opaqueSeparator` C6C6C8 / 38383A, `label` 000 / FFF.
struct Palette {
    blue: Hsla,
    green: Hsla,
    red: Hsla,
    label: Hsla,
    secondary_label: Hsla,
    background: Hsla,
    raised: Hsla,
    grey5: Hsla,
    grey6: Hsla,
    fill: Hsla,
    separator: Hsla,
    opaque_separator: Hsla,
}

fn palette(a: Appearance) -> Palette {
    let p = |light: Hsla, dark: Hsla| pick(a, light, dark);
    Palette {
        blue: p(rgb(0x007AFF, 1.), rgb(0x0A84FF, 1.)),
        green: p(rgb(0x34C759, 1.), rgb(0x30D158, 1.)),
        red: p(rgb(0xFF3B30, 1.), rgb(0xFF453A, 1.)),
        label: p(rgb(0x000000, 1.), rgb(0xFFFFFF, 1.)),
        // measure: UIKit's `secondaryLabel` is 3C3C43 at 60 % (3.3:1 on white); this is darker so body text meets AA.
        secondary_label: p(rgb(0x6C6C70, 1.), rgb(0xEBEBF5, 0.6)),
        background: p(rgb(0xFFFFFF, 1.), rgb(0x000000, 1.)),
        raised: p(rgb(0xFFFFFF, 1.), rgb(0x1C1C1E, 1.)),
        grey5: p(rgb(0xE5E5EA, 1.), rgb(0x2C2C2E, 1.)),
        grey6: p(rgb(0xF2F2F7, 1.), rgb(0x1C1C1E, 1.)),
        fill: p(rgb(0x767680, 0.12), rgb(0x767680, 0.24)),
        separator: p(rgb(0x3C3C43, 0.29), rgb(0x545458, 0.6)),
        opaque_separator: p(rgb(0xC6C6C8, 1.), rgb(0x38383A, 1.)),
    }
}

/// The colour a pressed `colour` shows: Flutter's pressed controls dim (`CupertinoButton.pressedOpacity` 0.4 over the
/// background; opaque here so text keeps its contrast).
fn pressed(colour: Hsla) -> Hsla {
    hsla(colour.h, colour.s, colour.l * 0.88, colour.a)
}

fn colors(a: Appearance) -> ColorTokens {
    let c = palette(a);
    let mut t = ColorTokens::NEUTRAL_LIGHT;
    t.background = c.background;
    t.foreground = c.label;
    t.surface = c.raised;
    t.surface_foreground = c.label;
    t.primary = c.blue;
    t.primary_foreground = rgb(0xFFFFFF, 1.);
    t.primary_hover = c.blue;
    t.primary_active = pressed(c.blue);
    t.secondary = c.fill;
    t.secondary_foreground = c.label;
    t.secondary_hover = c.fill;
    t.secondary_active = c.grey5;
    t.muted = c.grey6;
    t.muted_foreground = c.secondary_label;
    t.accent = c.fill;
    t.accent_foreground = c.label;
    t.danger = c.red;
    t.danger_foreground = rgb(0xFFFFFF, 1.);
    t.danger_hover = c.red;
    t.danger_active = pressed(c.red);
    t.border = c.separator;
    t.input = c.opaque_separator;
    t.ring = c.blue;
    // UIKit's dimming view: black at 40 %.
    t.overlay = rgb(0x000000, 0.4);
    // Flutter's `CupertinoThemeData` text selection: the primary colour at 20 %.
    t.selection = hsla(c.blue.h, c.blue.s, c.blue.l, 0.2);
    t.shadow = pick(a, rgb(0x000000, 0.12), rgb(0x000000, 0.4));
    t
}

/// Dynamic Type at the Large size (`UIFont.TextStyle`): (size, weight, line height ÷ size). Control labels have a line
/// exactly their size (the control's height sets where the label sits), as the neutral ramp does.
/// Roles: display = largeTitle, title = headline, body = body, body_small = subheadline, caption = the tab bar label
/// (Framework7's 12), caption_small = caption2. To retune a role: its row.
fn text() -> parallax::widgets::TextTokens {
    let mut t = parallax::widgets::TextTokens::NEUTRAL;
    t.font_family = Some(FONT.into());
    t.font_fallbacks = Some(FontFallbacks::from_fonts(
        FONT_FALLBACKS.map(String::from).to_vec(),
    ));
    t.display = TypeStyle::new(34., FontWeight::BOLD, 41. / 34.);
    t.title = TypeStyle::new(17., FontWeight::SEMIBOLD, 22. / 17.);
    t.body = TypeStyle::new(17., FontWeight::NORMAL, 22. / 17.);
    t.body_small = TypeStyle::new(15., FontWeight::NORMAL, 20. / 15.);
    // Flutter's `CupertinoButton` labels: 17 pt, 15 pt for the small size.
    t.label_large = TypeStyle::new(17., FontWeight::NORMAL, 1.);
    t.label = TypeStyle::new(17., FontWeight::NORMAL, 1.);
    t.label_small = TypeStyle::new(15., FontWeight::NORMAL, 1.);
    t.caption = TypeStyle::new(12., FontWeight::MEDIUM, 1.2);
    t.caption_small = TypeStyle::new(11., FontWeight::NORMAL, 1.);
    t
}

/// Glass rows. Each role's row, from the owner's glass shader (private) @ 8bba8d9; all `soft` 1 (squircle bezel).
/// `IOS`: `SYSTEMS` iOS (bezel 12, depth 12, frost 15, milk 0.2, saturation 1.45, shine 1.15, edge 0.6, grain 0.04).
/// `BAR`: `widgets.ts` `GLASS` house finish with the iOS row's frost, milk, saturation, shine, edge and grain: a flat
/// sheet for full-width bars (lensing a long edge looks wrong). `SHEET`: `GLASS` at `drawer`'s frost 26, milk 0.36.
/// `OVERLAY`: `GLASS` at `Overlays`' frost 22, milk 0.3 (menu, popover, toast, tooltip, alert). `LENS`: `widgets.ts`
/// line 417's lens (bezel 10, depth 14, frost 3, milk 0.08, saturation 1.2, edge 0.5, dispersion 0.012): a control the
/// finger holds. The shader's `shadow` row is dropped: GPUI's `box_shadow` draws shadows.
const IOS: BackdropMaterial = BackdropMaterial::glass()
    .bezel(12.)
    .depth(12.)
    .frost(15.)
    .milk(0.2)
    .saturation(1.45)
    .shine(1.15)
    .edge(0.6)
    .grain(0.04);
const BAR: BackdropMaterial = BackdropMaterial::glass()
    .frost(15.)
    .milk(0.2)
    .saturation(1.45)
    .shine(1.15)
    .edge(0.6)
    .grain(0.04);
const SHEET: BackdropMaterial = BackdropMaterial::glass().frost(26.).milk(0.36);
const OVERLAY: BackdropMaterial = BackdropMaterial::glass().frost(22.).milk(0.3);
const LENS: BackdropMaterial = BackdropMaterial::glass()
    .bezel(10.)
    .depth(14.)
    .frost(3.)
    .milk(0.08)
    .saturation(1.2)
    .edge(0.5)
    .dispersion(0.012);

/// The glass over `tint`, falling back to `solid` when the GPU draws no backdrops or transparency is reduced. The
/// milk's tint: white in light, a dark grey in dark (measure: the reference app).
fn glass(row: BackdropMaterial, a: Appearance) -> BackdropMaterial {
    let (tint, solid) = (
        pick(a, rgb(0xFFFFFF, 1.), rgb(0x1C1C1E, 1.)),
        pick(a, rgb(0xF2F2F7, 0.92), rgb(0x1C1C1E, 0.92)),
    );
    row.tint(tint).fallback(solid)
}

/// `glass(IOS)` tinted `colour` (a prominent button): `UIGlassEffect`'s `tintColor` with a strong milk.
fn tinted(colour: Hsla) -> BackdropMaterial {
    IOS.tint(colour).milk(0.85).fallback(colour)
}

fn materials(a: Appearance, c: &ColorTokens) -> MaterialTokens {
    let mut m = MaterialTokens::solid(c);
    m.surface = Material::Backdrop(glass(OVERLAY, a));
    m.bar = Material::Backdrop(glass(BAR, a));
    // A sheet at a partial detent floats as overlay glass; at the large detent it is the denser `SHEET` row (G16).
    // measure: the partial detent's material on iOS 26+.
    m.sheet = Material::Backdrop(glass(OVERLAY, a));
    m.menu = Material::Backdrop(glass(OVERLAY, a));
    m.popover = Material::Backdrop(glass(OVERLAY, a));
    m.tooltip = Material::Backdrop(glass(OVERLAY, a));
    m.toast = Material::Backdrop(glass(OVERLAY, a));
    m.sidebar = Material::Backdrop(glass(BAR, a));
    // The control thumb is the lens it becomes while dragged (G14); at rest the sheet rows below paint it solid.
    m.control = Material::Backdrop(glass(LENS, a));
    // Glass behaviours (docs/widgets-glass.md). Merge: the source's `inputs` stage, `glass.merge = 9` (measure: iOS
    // 26's own). Glow from the press point (G13), menus and popovers from their trigger (G15), the indicator stretch
    // of the source's sliders (G18), the bars' edge fade as content scrolls under them (G17, measure: 0.6).
    m.glass.merge = px(9.);
    m.glass.glow = true;
    m.glass.morph = true;
    m.glass.sheet_full = Some(Material::Backdrop(glass(SHEET, a)));
    m.glass.stretch = 1.;
    m.glass.edge_fade = 0.6;
    m
}

pub(crate) fn theme(appearance: Appearance, behaviour: &Behaviour) -> Theme {
    let mut theme = Theme::neutral(appearance, behaviour);
    let c = colors(appearance);
    let p = palette(appearance);
    theme.colors = c;
    theme.text = text();
    theme.material = materials(appearance, &c);
    theme.shadow = parallax::widgets::ShadowTokens::elevations(c.shadow);
    // Control rows (small, medium, large): (height, padding_x, gap, icon). Framework7's iOS theme heights 28, 34, 48
    // (`--f7-button-small-height`, `--f7-button-height`, `--f7-button-large-height`); Flutter's padding 12, 15, 20
    // (`kCupertinoButtonPadding`, `constants.dart`). measure: the glass capsule's padding.
    for (row, (height, padding_x, gap, icon)) in theme.size.controls.iter_mut().zip([
        (28., 12., 6., 16.),
        (34., 15., 6., 18.),
        (48., 20., 8., 22.),
    ]) {
        row.height = px(height);
        row.padding_x = px(padding_x);
        row.gap = px(gap);
        row.icon_size = px(icon);
    }
    // Radii: Flutter's segmented thumb 7 (`_kThumbRadius`), Framework7's list inset 24 (`--f7-list-inset-border-radius`); a
    // control is a capsule.
    theme.radius.sm = px(7.);
    theme.radius.md = px(10.);
    theme.radius.lg = px(24.);
    // Toggles (small, medium, large), (indicator, mark, switch w, switch h, slider thumb). The medium row is Framework7's
    // iOS theme: a 64 × 28 switch with a 2 inset (`--f7-toggle-width`, `--f7-toggle-height`), a 6 slider bar and a 24 knob
    // (`--f7-range-bar-size`, `--f7-range-knob-height`); small and large scale the switch by their height. The checkbox
    // and radio are Flutter's 18 (`checkbox.dart` `width`). measure: the other rows.
    for (row, (indicator, mark, switch_w, switch_h, thumb)) in theme.size.toggles.iter_mut().zip([
        (16., 7., 55., 24., 24.),
        (18., 8., 64., 28., 24.),
        (22., 10., 73., 32., 28.),
    ]) {
        row.indicator = px(indicator);
        row.mark = px(mark);
        row.switch_width = px(switch_w);
        row.switch_height = px(switch_h);
        row.switch_inset = px(2.);
        row.slider_track = px(6.);
        row.slider_thumb = px(thumb);
    }
    // Navigation (Flutter `nav_bar.dart` and `bottom_tab_bar.dart`): a 44 bar, the 52 large-title row, a centred title,
    // Framework7's floating tab bar 64 with 28 icons and 12 labels (`--f7-toolbar-height`, `--f7-tabbar-icon-size`), a 28 segmented control (`_kMinSegmentedControlHeight`) with a 2 inset. measure: the floating tab bar's capsule height
    // and the selection lens' size on iOS 26.
    theme.size.nav.app_bar_height = px(44.);
    theme.size.nav.large_title_height = px(52.);
    theme.size.nav.center_title = true;
    theme.size.nav.tab_bar_height = px(64.);
    theme.size.nav.icon_size = px(28.);
    theme.size.nav.item_indicator_width = px(76.);
    theme.size.nav.item_indicator_height = px(44.);
    theme.size.nav.segmented_height = px(28.);
    theme.size.nav.segmented_inset = px(2.);
    // An alert is 270 wide (Flutter `_kCupertinoDialogWidth`, Framework7 `--f7-dialog-width`) with a 32 radius.
    theme.size.dialogs.width = px(270.);
    // A menu row is 44 high (UIMenu); its width is 250 before 26 (parity table). measure: the menu width and row on 26+.
    theme.size.menu_max_width = px(250.);
    // Menus open out of their button (parity: "menu morphs out of its button").
    theme.parts.menu_open.origin = MenuOrigin::Anchor;
    // measure: the start scale (0.2 is the owner's overlays study's menu).
    theme.parts.menu_open.start_scale = 0.2;
    // Framework7's knob: 38 wide, 24 high, 1.4 times as large pressed (`toggle-ios.less`).
    let knob = |width| Some(parallax::gpui::size(px(width), px(24.)));
    theme.parts.switch_thumb.off = knob(38.);
    theme.parts.switch_thumb.on = knob(38.);
    theme.parts.switch_thumb.pressed = knob(53.2);
    theme.motion = motion(theme.motion);
    theme.styles = styles(appearance, &p);
    theme
}

/// Transitions: SwiftUI's `smooth` (response 0.5, damping fraction 1) opens things, a shorter critically damped spring
/// settles sheets; Flutter's `_kToggleDuration` 200 ms moves a switch; the segmented thumb is Flutter's spring (mass 1,
/// stiffness 503.551, damping 44.8799: a damping ratio of 1). measure: iOS 26's push 0.35 s and the bouncy spring.
fn motion(mut m: parallax::widgets::MotionTokens) -> parallax::widgets::MotionTokens {
    m.open = Spring::from_response(Duration::from_millis(500), 1.).into();
    m.close = Timing::new(Duration::from_millis(200), Curves::EASE).into();
    m.sheet = Spring {
        overshoot_clamping: true,
        ..Spring::from_response(Duration::from_millis(400), 1.)
    }
    .into();
    m.toggle = Timing::new(Duration::from_millis(200), Curves::EASE_IN_OUT).into();
    m.indicator = Spring::from_ratio_stiffness(1., 503.551).into();
    // Glass toasts and alerts arrive by the owner's `arrive` (G19, in the widgets); menus and popovers morph (G15).
    m
}

/// The theme sheets, one row per widget part and state. To restyle a widget: a row here.
fn styles(a: Appearance, p: &Palette) -> parallax::widgets::ThemeStyles {
    use parallax::gpui::Styled as _;
    let mut s = parallax::widgets::ThemeStyles::default();
    let (white, none) = (rgb(0xFFFFFF, 1.), rgb(0x000000, 0.));
    // A thumb at rest is a white disc, a lens while held (G14): a glass control with no fill of its own.
    s.button = s
        .button
        // glass: a capsule of regular glass (`UIGlassEffect` `regular`).
        .variant(ButtonVariant::Secondary, |v| {
            v.part(ButtonPart::Surface, |s| {
                s.rounded_full().backdrop(glass(IOS, a))
            })
        })
        // glassProminent: tinted glass.
        .variant(ButtonVariant::Primary, |v| {
            v.part(ButtonPart::Surface, |s| {
                s.rounded_full().backdrop(tinted(p.blue))
            })
        })
        .variant(ButtonVariant::Danger, |v| {
            v.part(ButtonPart::Surface, |s| {
                s.rounded_full().backdrop(tinted(p.red))
            })
        })
        // `clear`: glass with no frost or milk (`UIGlassEffect` `clear`).
        .variant(ButtonVariant::Outline, |v| {
            v.part(ButtonPart::Surface, |s| {
                s.rounded_full().backdrop(glass(IOS.frost(0.).milk(0.), a))
            })
        })
        // plain: a capsule of nothing, in the accent colour.
        .variant(ButtonVariant::Ghost, |v| {
            v.part(ButtonPart::Surface, |s| s.rounded_full())
        });
    // The switch's track turns green when on (`systemGreen`); its thumb is white, then a lens while held.
    s.switch = s
        .switch
        .part_state(TogglePart::Indicator, State::Checked, |s| {
            s.bg(p.green).border_color(p.green)
        })
        .part(TogglePart::Thumb, |s| s.bg(white).shadow_md())
        .part_state(TogglePart::Thumb, State::Pressed, |s| {
            s.bg(none).backdrop(glass(LENS, a))
        });
    s.slider = s
        .slider
        .part(SliderPart::Thumb, |s| s.bg(white).shadow_md())
        .part_state(SliderPart::Thumb, State::Pressed, |s| {
            s.bg(none).backdrop(glass(LENS, a))
        });
    s.segmented = s
        .segmented
        .part(SegmentedPart::Track, |s| s.bg(p.fill))
        .part(SegmentedPart::Thumb, |s| {
            s.bg(pick(a, white, rgb(0x636366, 1.))).shadow_md()
        });
    // Alerts, menus and popovers have continuous corners; capsules (buttons, toasts) stay circular, since a continuous
    // capsule gets squarer ends.
    s.dialog = s.dialog.all(|v| {
        v.part(DialogPart::Surface, |s| {
            s.rounded(px(32.)).corner_shape(CornerShape::Continuous)
        })
    });
    s.menu = s.menu.part(MenuPart::Surface, |s| {
        s.rounded(px(32.)).corner_shape(CornerShape::Continuous)
    });
    s.popover = s.popover.part(PopoverPart::Surface, |s| {
        s.rounded(px(32.)).corner_shape(CornerShape::Continuous)
    });
    // The toast is a glass capsule HUD.
    s.toast = s.toast.part(ToastPart::Surface, |s| s.rounded_full());
    s
}

#[cfg(test)]
mod tests {
    use super::*;
    use parallax::gpui::{Backdrop, Rgba};
    use parallax::platform::behaviour::current_behaviour;
    use parallax::widgets::ControlSize;

    /// WCAG 2.x relative luminance of `c` over opaque `under`.
    fn luminance(c: Hsla, under: Hsla) -> f32 {
        let (c, u) = (Rgba::from(c), Rgba::from(under));
        let mix = |top: f32, bottom: f32| top * c.a + bottom * (1. - c.a);
        let lin = |v: f32| {
            if v <= 0.03928 {
                v / 12.92
            } else {
                ((v + 0.055) / 1.055).powf(2.4)
            }
        };
        0.2126 * lin(mix(c.r, u.r)) + 0.7152 * lin(mix(c.g, u.g)) + 0.0722 * lin(mix(c.b, u.b))
    }

    fn contrast(fg: Hsla, bg: Hsla) -> f32 {
        let (a, b) = (luminance(fg, bg), luminance(bg, bg));
        (a.max(b) + 0.05) / (a.min(b) + 0.05)
    }

    fn themes() -> [(Appearance, Theme); 2] {
        let row = current_behaviour().expect("the host target has a behaviour row");
        [Appearance::Light, Appearance::Dark].map(|a| (a, theme(a, &row)))
    }

    /// (name, text, surface, least ratio): body text 4.5, large text and UI 3 (WCAG AA). White on systemBlue and
    /// systemRed is UIKit's own pairing: 3:1, which holds for 17 pt semibold labels as UI.
    #[test]
    fn text_meets_aa_on_its_surface_in_both_appearances() {
        for (a, t) in themes() {
            let c = t.colors;
            let rows = [
                ("label on background", c.foreground, c.background, 4.5),
                ("label on surface", c.surface_foreground, c.surface, 4.5),
                (
                    "secondary label on background",
                    c.muted_foreground,
                    c.background,
                    4.5,
                ),
                ("secondary label on muted", c.muted_foreground, c.muted, 4.5),
                ("accent text on background", c.primary, c.background, 3.),
                ("text on primary", c.primary_foreground, c.primary, 3.),
                ("text on danger", c.danger_foreground, c.danger, 3.),
            ];
            for (name, fg, bg, least) in rows {
                let ratio = contrast(fg, bg);
                assert!(ratio >= least, "{a:?} {name}: {ratio:.2} < {least}");
            }
        }
    }

    #[test]
    fn light_and_dark_differ_where_they_should() {
        let [(_, light), (_, dark)] = themes();
        let rows = [
            (
                "background",
                light.colors.background != dark.colors.background,
            ),
            ("label", light.colors.foreground != dark.colors.foreground),
            ("primary", light.colors.primary != dark.colors.primary),
            ("glass tint", light.material.bar != dark.material.bar),
            ("shadow", light.colors.shadow != dark.colors.shadow),
            ("same type ramp", light.text == dark.text),
            ("same sizes", light.size == dark.size),
        ];
        for (name, ok) in rows {
            assert!(ok, "{name}");
        }
    }

    /// (role, glass): bars, sheets, menus, popovers, toasts and the control lens are glass; the scrim is solid.
    #[test]
    fn surface_roles_are_glass_except_the_scrim() {
        for (a, t) in themes() {
            let m = t.material;
            let rows = [
                ("surface", m.surface, true),
                ("bar", m.bar, true),
                ("sheet", m.sheet, true),
                ("menu", m.menu, true),
                ("popover", m.popover, true),
                ("toast", m.toast, true),
                ("control", m.control, true),
                ("scrim", m.scrim, false),
            ];
            for (role, material, glass) in rows {
                assert_eq!(
                    matches!(material, Material::Backdrop(_)),
                    glass,
                    "{a:?} {role}"
                );
            }
        }
    }

    /// Every widget's sheet resolves: a row that stops resolving (a renamed part) fails here.
    #[test]
    fn every_sheet_row_resolves() {
        for (a, t) in themes() {
            let s = &t.styles;
            let backdrop = |variant| {
                s.button
                    .of(variant)
                    .resolve(ButtonPart::Surface, &[])
                    .backdrop
            };
            let glass_buttons = [
                ("secondary", ButtonVariant::Secondary),
                ("primary", ButtonVariant::Primary),
                ("danger", ButtonVariant::Danger),
                ("outline", ButtonVariant::Outline),
            ];
            for (name, variant) in glass_buttons {
                assert!(
                    matches!(backdrop(variant), Some(Backdrop::Material(_))),
                    "{a:?} button {name}"
                );
            }
            assert!(
                backdrop(ButtonVariant::Ghost).is_none(),
                "{a:?} plain button has no glass"
            );
            let rows = [
                (
                    "switch on",
                    s.switch
                        .resolve(TogglePart::Indicator, &[State::Checked])
                        .background
                        .is_some(),
                ),
                (
                    "switch thumb lens",
                    s.switch
                        .resolve(TogglePart::Thumb, &[State::Pressed])
                        .backdrop
                        .is_some(),
                ),
                (
                    "slider thumb lens",
                    s.slider
                        .resolve(SliderPart::Thumb, &[State::Pressed])
                        .backdrop
                        .is_some(),
                ),
                (
                    "segmented thumb",
                    s.segmented
                        .resolve(SegmentedPart::Thumb, &[])
                        .background
                        .is_some(),
                ),
                (
                    "dialog",
                    s.dialog
                        .of(Default::default())
                        .resolve(DialogPart::Surface, &[])
                        .corner_radii
                        .is_some(),
                ),
                (
                    "menu",
                    s.menu
                        .resolve(MenuPart::Surface, &[])
                        .corner_radii
                        .is_some(),
                ),
                (
                    "popover",
                    s.popover
                        .resolve(PopoverPart::Surface, &[])
                        .corner_radii
                        .is_some(),
                ),
                (
                    "toast",
                    s.toast
                        .resolve(ToastPart::Surface, &[])
                        .corner_radii
                        .is_some(),
                ),
            ];
            for (name, resolved) in rows {
                assert!(resolved, "{a:?} {name}");
            }
        }
    }

    /// The sizes' sources (Flutter's cupertino library, Framework7's iOS theme): (name, got, source's).
    #[test]
    fn sizes_are_the_sources_values() {
        let (_, t) = &themes()[0];
        let toggle = t.size.toggle(ControlSize::Medium);
        let rows = [
            ("switch width", toggle.switch_width, px(64.)),
            ("switch height", toggle.switch_height, px(28.)),
            ("app bar", t.size.nav.app_bar_height, px(44.)),
            ("large title", t.size.nav.large_title_height, px(52.)),
            ("alert width", t.size.dialogs.width, px(270.)),
            ("tab bar", t.size.nav.tab_bar_height, px(64.)),
            ("segmented height", t.size.nav.segmented_height, px(28.)),
            ("segmented inset", t.size.nav.segmented_inset, px(2.)),
        ];
        for (name, got, want) in rows {
            assert_eq!(got, want, "{name}");
        }
    }
}
