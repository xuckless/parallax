// Values ported from macosui/macos_ui (Flutter, macOS) @ dec19cf6960721f80165ead6c9c19594030b292f: lib/src/theme/
// typography.dart (type ramp), macos_colors.dart (colours, focus ring), buttons/push_button.dart (radii, paddings,
// sizes), buttons/switch.dart (track and knob sizes, 300 ms toggle), buttons/checkbox.dart (14 px, radius 3.5),
// indicators/slider.dart (track 4, thumb 20), indicators/progress_indicators.dart (bar 4.5), dialogs/
// macos_alert_dialog.dart (width 260, radius 12), theme/tooltip_theme.dart (1 s wait), fields/text_field.dart
// (radius 7). Copyright (c) 2021 Reuben Turner. MIT, see third_party/macos-ui/LICENSE. Fixed colours also read
// parallax-platform's system colour role table (react-native-macos's NSColor names, already ported there). The glass
// row is the owner's glass shader (private) @ 8bba8d9, `SYSTEMS`' macOS row.
//
// Dropped: the Flutter widget code, wallpaper tinting, window utils, the icon set, rating and relevance indicators.

//! The laptop-liquid27 look (macOS 27), a [`Theme`] as data (docs/presets-laptop-liquid27.md). Parity section 9.3.

use std::time::Duration;

use parallax::gpui::{
    BackdropMaterial, CornerShape, FontFallbacks, FontWeight, Hsla, SharedString, Styled, px, rgba,
};
use parallax::motion::{Curves, Timing};
use parallax::platform::behaviour::Behaviour;
use parallax::widgets::text_field::TextFieldPart;
use parallax::widgets::{
    Appearance, ArrowTokens, ButtonPart, ButtonVariant, ColorTokens, ControlMetrics, DialogPart,
    FeedbackTokens, FieldPart, ListPart, Material, MaterialTokens, MenuPart, PopoverPart,
    Presentation, ProgressPart, RingTokens, ScrollbarPart, SegmentedPart, SelectPart, ShadowTokens,
    SizeTokens, SpinnerLook, State, Theme, TogglePart, TooltipPart, TypeStyle,
};

/// The system UI font: GPUI's name for the OS's own UI font (the system font on Apple targets, the closest the
/// platform has elsewhere), tried before these families for glyphs it lacks. To change: edit the row.
const FONT: &str = ".SystemUIFont";
const FONT_FALLBACKS: [&str; 3] = ["Helvetica Neue", "Helvetica", "Arial"];

/// A look colour as `0xRRGGBBAA`.
struct Palette {
    background: u32,
    foreground: u32,
    surface: u32,
    primary: u32,
    primary_hover: u32,
    primary_active: u32,
    secondary: u32,
    secondary_hover: u32,
    secondary_active: u32,
    muted: u32,
    muted_foreground: u32,
    accent: u32,
    danger: u32,
    danger_foreground: u32,
    danger_hover: u32,
    danger_active: u32,
    border: u32,
    input: u32,
    ring: u32,
    overlay: u32,
    selection: u32,
    shadow: u32,
    // The glass tint (`SYSTEMS`' macOS row's 0.97, 0.97, 0.98 in light; dark is by eye: measure).
    glass_tint: u32,
    // The slider knob and segmented thumb: macos_ui's sliderThumbColor.
    thumb: u32,
}

/// The light and dark palettes. Where the OS's own colour fails WCAG AA for its text (the accent as a button fill,
/// red, secondary text) the value is the nearest one that passes, named in docs/presets-laptop-liquid27.md; the live
/// accent is the app's (`SystemColors::accent`). To add a role: a field here, a line in [`colors`].
const PALETTES: [(Appearance, Palette); 2] = [
    (
        Appearance::Light,
        Palette {
            // roles.rs MACOS: windowBackgroundColor, labelColor (0.85 black).
            background: 0xecececff,
            foreground: 0x000000d9,
            // controlBackgroundColor.
            surface: 0xffffffff,
            // controlAccentColor, darkened to pass AA under white text; hover and press: measure.
            primary: 0x0a60ffff,
            primary_hover: 0x0858e6ff,
            primary_active: 0x0750ccff,
            // A push button's white bezel; hover and press: measure.
            secondary: 0xffffffff,
            secondary_hover: 0xf4f4f4ff,
            secondary_active: 0xe4e4e4ff,
            // macos_ui sliderBackgroundColor (0.1 black); its text is secondaryLabelColor at 0.65, for AA.
            muted: 0x0000001a,
            muted_foreground: 0x000000a6,
            // quaternaryLabelColor: what a ghost button's hover and a row light up.
            accent: 0x0000001a,
            // systemRedColor's accessible variant.
            danger: 0xd70015ff,
            danger_foreground: 0xffffffff,
            danger_hover: 0xbf0013ff,
            danger_active: 0xa60011ff,
            // roles.rs separatorColor.
            border: 0x0000001a,
            // measure: a text field's outline.
            input: 0x00000040,
            // keyboardFocusIndicatorColor's 0.25, at the parity row's 0.5.
            ring: 0x0a60ff80,
            overlay: 0x00000050,
            // macos_ui controlColor selected (179, 215, 255).
            selection: 0xb3d7ffff,
            shadow: 0x00000040,
            glass_tint: 0xf7f7faff,
            thumb: 0xffffffff,
        },
    ),
    (
        Appearance::Dark,
        Palette {
            // roles.rs MACOS: windowBackgroundColor, labelColor (0.85 white).
            background: 0x323232ff,
            foreground: 0xffffffd9,
            // measure: a raised surface over controlBackgroundColor's 0x1e1e1e.
            surface: 0x2b2b2dff,
            // Darker than the live accent for AA under white text; hover and press go darker still.
            primary: 0x0a68ffff,
            primary_hover: 0x0a60ebff,
            primary_active: 0x0a58d4ff,
            // macos_ui controlColor dark (white at 0.25), at 0.2 for AA.
            secondary: 0xffffff33,
            secondary_hover: 0xffffff40,
            secondary_active: 0xffffff4d,
            muted: 0xffffff1a,
            muted_foreground: 0xffffffb3,
            accent: 0xffffff1a,
            danger: 0xffb0a8ff,
            danger_foreground: 0x1a0000ff,
            danger_hover: 0xffc2bcff,
            danger_active: 0xffd3cfff,
            border: 0xffffff1a,
            input: 0xffffff40,
            ring: 0x1aa9ff80,
            overlay: 0x00000080,
            // macos_ui controlColor selected (63, 99, 139).
            selection: 0x3f638bff,
            shadow: 0x00000080,
            glass_tint: 0x292930ff,
            thumb: 0x98989dff,
        },
    ),
];

fn colour(rgba_hex: u32) -> Hsla {
    rgba(rgba_hex).into()
}

/// The palette's roles as colour tokens. Starts from the neutral palette, so a role the palette doesn't name stays.
fn colors(p: &Palette) -> ColorTokens {
    let mut c = ColorTokens::NEUTRAL_LIGHT;
    c.background = colour(p.background);
    c.foreground = colour(p.foreground);
    c.surface = colour(p.surface);
    c.surface_foreground = colour(p.foreground);
    c.primary = colour(p.primary);
    c.primary_foreground = colour(0xffffffff);
    c.primary_hover = colour(p.primary_hover);
    c.primary_active = colour(p.primary_active);
    c.secondary = colour(p.secondary);
    c.secondary_foreground = colour(p.foreground);
    c.secondary_hover = colour(p.secondary_hover);
    c.secondary_active = colour(p.secondary_active);
    c.muted = colour(p.muted);
    c.muted_foreground = colour(p.muted_foreground);
    c.accent = colour(p.accent);
    c.accent_foreground = colour(p.foreground);
    c.danger = colour(p.danger);
    c.danger_foreground = colour(p.danger_foreground);
    c.danger_hover = colour(p.danger_hover);
    c.danger_active = colour(p.danger_active);
    c.border = colour(p.border);
    c.input = colour(p.input);
    c.ring = colour(p.ring);
    c.overlay = colour(p.overlay);
    c.selection = colour(p.selection);
    c.shadow = colour(p.shadow);
    c
}

/// The owner's glass shader's macOS row (`SYSTEMS`): a squircle bezel that lenses only at the edge, heavy frost, a
/// dark rim and a hairline highlight. Its radius is each element's own and its shadow GPUI's box shadows.
fn glass(tint: Hsla, fallback: Hsla) -> Material {
    Material::Backdrop(
        BackdropMaterial::glass()
            .bezel(8.)
            .depth(10.)
            .frost(22.)
            .milk(0.28)
            .saturation(1.5)
            .dispersion(0.)
            .shine(1.)
            .soft(1.)
            .edge(0.6)
            .grain(0.04)
            .tint(tint)
            .fallback(fallback),
    )
}

/// Materials by role. Glass on bars, menus, popovers, sheets and the dialog (macOS 26's glass); the tooltip, scrim,
/// toast and control thumbs solid. The sidebar is the OS's window backdrop, not our shader: it paints a translucent
/// tint, so an app that sets `WindowBackgroundAppearance::Blurred` shows the OS's own blur through it; an app that
/// doesn't sets `theme.material.sidebar = Material::Solid(theme.colors.background)`.
fn materials(p: &Palette, c: &ColorTokens) -> MaterialTokens {
    let mut m = MaterialTokens::solid(c);
    let (tint, surface) = (colour(p.glass_tint), c.surface);
    // The Solid tier and reduced transparency draw the opaque surface.
    m.surface = glass(tint, surface);
    m.bar = glass(tint, c.background);
    m.sheet = glass(tint, surface);
    m.menu = glass(tint, surface);
    m.popover = glass(tint, surface);
    m.sidebar = Material::Solid(Hsla {
        a: 0.72,
        ..c.background
    });
    // needs G14: the slider knob and segmented thumb as glass lenses (macOS 26+); solid thumbs until then.
    m.control = Material::Solid(colour(p.thumb));
    // Glass behaviours (docs/widgets-glass.md): the source's merge (`inputs` stage, `glass.merge = 9`; measure:
    // macOS 26's own), glow from the press point (G13), menus and popovers growing from their trigger (G15).
    m.glass.merge = px(9.);
    m.glass.glow = true;
    m.glass.morph = true;
    m
}

/// Control rows in `ControlSize` order. Heights are measure (AppKit's small, regular and large push buttons);
/// padding is macos_ui's `_kSmallButtonPadding` 7, `_kRegularButtonPadding` 8 and `_kLargeButtonPadding` 8.
const CONTROLS: [(f32, f32, f32, f32); 3] = [
    // (height, padding_x, gap, icon)
    (20., 7., 4., 12.),
    (22., 8., 4., 14.),
    (28., 8., 6., 16.),
];

/// Toggle rows in `ControlSize` order: (indicator, mark, mark stroke, switch w, switch h, switch inset, slider
/// track, slider thumb). Switch: macos_ui's small 32 × 18 (knob 16), regular 38 × 22 (knob 20), large falls back
/// to regular; checkbox 14 (macos_ui `size`); slider track 4 and thumb 20.
const TOGGLES: [[f32; 8]; 3] = [
    [12., 6., 1.5, 32., 18., 1., 4., 16.],
    [14., 8., 1.5, 38., 22., 1., 4., 20.],
    [16., 9., 2., 38., 22., 1., 4., 20.],
];

/// macos_ui's `kDefaultRoundedBorderDecoration` radius, a text field's.
const FIELD_RADIUS: f32 = 7.;

/// The type ramp: macos_ui's `MacosTypography` (headline 13 bold, body 13, callout 12, subheadline 11, footnote and
/// caption 10, title2 17, large title 26). Control labels are one line high.
fn text() -> parallax::widgets::TextTokens {
    let mut t = parallax::widgets::TextTokens::NEUTRAL;
    t.font_family = Some(SharedString::from(FONT));
    t.font_fallbacks = Some(FontFallbacks::from_fonts(
        FONT_FALLBACKS.iter().map(|f| f.to_string()).collect(),
    ));
    t.display = TypeStyle::new(26., FontWeight::NORMAL, 1.2);
    t.title = TypeStyle::new(13., FontWeight::BOLD, 1.25);
    t.body = TypeStyle::new(13., FontWeight::NORMAL, 1.25);
    t.body_small = TypeStyle::new(11., FontWeight::NORMAL, 1.25);
    t.label_large = TypeStyle::new(15., FontWeight::NORMAL, 1.);
    t.label = TypeStyle::new(13., FontWeight::NORMAL, 1.);
    t.label_small = TypeStyle::new(11., FontWeight::NORMAL, 1.);
    t.caption = TypeStyle::new(10., FontWeight::NORMAL, 1.2);
    t.caption_small = TypeStyle::new(10., FontWeight::NORMAL, 1.);
    t
}

fn sizes(min_touch_target: parallax::gpui::Pixels) -> SizeTokens {
    let mut s = SizeTokens::neutral(min_touch_target);
    for (i, (height, padding_x, gap, icon)) in CONTROLS.into_iter().enumerate() {
        let mut m: ControlMetrics = s.controls[i];
        m.height = px(height);
        m.padding_x = px(padding_x);
        m.gap = px(gap);
        m.icon_size = px(icon);
        s.controls[i] = m;
    }
    for (i, [indicator, mark, stroke, sw, sh, inset, track, thumb]) in
        TOGGLES.into_iter().enumerate()
    {
        let t = &mut s.toggles[i];
        t.indicator = px(indicator);
        t.mark = px(mark);
        t.mark_stroke = px(stroke);
        t.switch_width = px(sw);
        t.switch_height = px(sh);
        t.switch_inset = px(inset);
        t.slider_track = px(track);
        t.slider_thumb = px(thumb);
    }
    s.border_width = px(1.);
    // The ring is the parts' RingTokens; this is its least width.
    s.focus_ring_width = px(3.);
    // A popup sits 2 px from its trigger; menus pad 5 (macos_ui and AppKit).
    s.overlay_offset = px(2.);
    s.overlay_padding = px(5.);
    // macos_ui's alert dialog: 260 wide.
    s.dialogs.width = px(260.);
    // measure: a unified toolbar's height; titles are centred; segmented controls 22-24 high.
    s.nav.app_bar_height = px(52.);
    s.nav.center_title = true;
    s.nav.segmented_height = px(24.);
    s.nav.tab_height = px(28.);
    s.nav.icon_size = px(16.);
    s
}

/// The look's theme in `appearance`.
pub(crate) fn theme(appearance: Appearance, behaviour: &Behaviour) -> Theme {
    // Appearance → palette: a row of PALETTES.
    let p = PALETTES
        .iter()
        .find(|(a, _)| *a == appearance)
        .map(|(_, p)| p)
        .unwrap_or(&PALETTES[0].1);
    let c = colors(p);
    let mut t = Theme::neutral(appearance, behaviour);
    t.colors = c;
    t.text = text();
    t.size = sizes(behaviour.min_touch_target);
    t.radius.sm = px(3.5);
    t.radius.md = px(5.);
    // measure: menus and popovers (macOS 26's are larger than the 10 of earlier releases).
    t.radius.lg = px(10.);
    t.shadow = ShadowTokens::elevations(c.shadow);
    t.material = materials(p, &c);
    t.feedback = FeedbackTokens::neutral(appearance, &c);
    // macos_ui: a bar 4.5 high; the spinner turns spokes (12 on the OS: needs a spoke count) once a second.
    t.feedback.progress.height = px(4.5);
    t.feedback.spinner.look = SpinnerLook::Spokes;
    t.feedback.spinner.size = px(16.);
    // List rows: AppKit's table row 24 (a source list's 28 is the sidebar's: measure), small paddings.
    t.lists.row_min_height = px(24.);
    t.lists.row_padding_x = px(8.);
    t.lists.row_padding_y = px(2.);
    t.lists.row_gap = px(6.);
    t.lists.leading_size = px(16.);
    t.lists.inset_margin = px(10.);
    // Overlay scrollers: thin, widen under the pointer, gone after a second (measure: widths).
    t.lists.scrollbar_thumb = px(7.);
    t.lists.scrollbar_thumb_active = px(11.);
    t.lists.scrollbar_inset = px(2.);
    t.lists.scrollbar_min_thumb = px(24.);
    t.lists.scrollbar_idle = Duration::from_secs(1);
    // Motion: macos_ui's 300 ms toggle and 1 s tooltip wait; menus fade.
    t.motion.toggle = Timing::new(Duration::from_millis(300), Curves::EASE_OUT).into();
    t.motion.tooltip_show_delay = Duration::from_secs(1);
    // The focus ring: 3 px outside the border, animated in (parity G21).
    t.parts.ring = {
        let mut ring: RingTokens = t.parts.ring;
        ring.width = Some(px(3.));
        ring.offset = px(0.);
        ring.animate = true;
        ring
    };
    // measure: the popover arrow.
    t.parts.arrow = {
        let mut arrow: ArrowTokens = t.parts.arrow;
        arrow.size = px(10.);
        arrow
    };
    t.styles = styles(&c);
    t
}

/// A rounded corner of `radius`, continuous as the OS draws its own (capsules stay `rounded_full`).
fn round<S: Styled>(s: S, radius: f32) -> S {
    s.rounded(px(radius)).corner_shape(CornerShape::Continuous)
}

/// The theme sheet: radii, borders, the menu highlight and the field stepper over the widgets' own looks. To restyle a
/// widget: a row on its sheet.
fn styles(c: &ColorTokens) -> parallax::widgets::ThemeStyles {
    let mut s = parallax::widgets::ThemeStyles::default();
    let c = *c;
    s.button = s
        .button
        .all(|s| s.part(ButtonPart::Surface, |s| round(s, 5.)));
    s.button = s.button.variant(ButtonVariant::Secondary, |s| {
        s.part(ButtonPart::Surface, |s| {
            s.border_1().border_color(c.border).shadow_sm()
        })
    });
    s.text_field = s.text_field.part(TextFieldPart::Field, |s| {
        round(s, FIELD_RADIUS)
            .border_1()
            .border_color(c.input)
            .bg(c.surface)
    });
    s.checkbox = s.checkbox.part(TogglePart::Indicator, |s| round(s, 3.5));
    s.radio = s.radio.part(TogglePart::Indicator, |s| s.rounded_full());
    s.switch = s.switch.part(TogglePart::Indicator, |s| s.rounded_full());
    s.menu = s
        .menu
        .part(MenuPart::Surface, |s| {
            round(s, 10.).border_1().border_color(c.border)
        })
        .part(MenuPart::Item, |s| round(s, 5.).h(px(22.)))
        .part_state(MenuPart::Item, State::Hovered, |s| s.bg(c.primary))
        .part_state(MenuPart::ItemLabel, State::Hovered, |s| {
            s.text_color(c.primary_foreground)
        })
        .part_state(MenuPart::ItemShortcut, State::Hovered, |s| {
            s.text_color(c.primary_foreground)
        });
    s.popover = s
        .popover
        .part(PopoverPart::Surface, |s| {
            round(s, 10.).border_1().border_color(c.border)
        })
        .part(PopoverPart::Arrow, |s| s.bg(c.surface));
    s.tooltip = s.tooltip.part(TooltipPart::Surface, |s| {
        // macos_ui: radius 2, 6 px of padding, 20 high.
        round(s, 2.)
            .px(px(6.))
            .h(px(20.))
            .border_1()
            .border_color(c.border)
    });
    s.select = s.select.part(SelectPart::Trigger, |s| {
        round(s, 5.).border_1().border_color(c.border)
    });
    s.combobox = s.combobox.part(SelectPart::Trigger, |s| {
        round(s, 5.).border_1().border_color(c.border)
    });
    s.date_field = s.date_field.part(FieldPart::Stepper, |s| {
        // The stepper beside the date segments (parity G22); 13 wide: measure.
        s.w(px(13.))
            .rounded(px(3.5))
            .border_1()
            .border_color(c.border)
    });
    s.time_field = s.time_field.part(FieldPart::Stepper, |s| {
        s.w(px(13.))
            .rounded(px(3.5))
            .border_1()
            .border_color(c.border)
    });
    s.scrollbar = s.scrollbar.part(ScrollbarPart::Thumb, |s| s.rounded_full());
    s.segmented = s
        .segmented
        .part(SegmentedPart::Track, |s| round(s, 6.))
        .part(SegmentedPart::Thumb, |s| round(s, 5.));
    // A selected row is the accent, rounded (AppKit's source list).
    s.list = s.list.all(|s| {
        s.part(ListPart::Row, |s| round(s, 5.))
            .part_state(ListPart::Row, State::Selected, |s| s.bg(c.primary))
    });
    s.dialog = s.dialog.variant(Presentation::Center, |s| {
        // macos_ui's alert: radius 12.
        s.part(DialogPart::Surface, |s| round(s, 12.))
    });
    s.progress = s.progress.part(ProgressPart::Track, |s| s.rounded_full());
    s
}

#[cfg(test)]
mod tests {
    use parallax::gpui::Rgba;
    use parallax::platform::behaviour::current_behaviour;
    use parallax::widgets::{ListStyle, ThemeStyles};

    use super::*;

    fn linear(channel: f32) -> f32 {
        match channel <= 0.03928 {
            true => channel / 12.92,
            false => ((channel + 0.055) / 1.055).powf(2.4),
        }
    }

    fn luminance(c: Rgba) -> f32 {
        0.2126 * linear(c.r) + 0.7152 * linear(c.g) + 0.0722 * linear(c.b)
    }

    /// `top` over `under`, as the screen shows it.
    fn over(top: Hsla, under: Rgba) -> Rgba {
        let top = Rgba::from(top);
        let mix = |t: f32, u: f32| t * top.a + u * (1. - top.a);
        Rgba {
            r: mix(top.r, under.r),
            g: mix(top.g, under.g),
            b: mix(top.b, under.b),
            a: 1.,
        }
    }

    /// WCAG contrast of `text` on `fill` painted over the window's `page`.
    fn contrast(text: Hsla, fill: Hsla, page: Hsla) -> f32 {
        let ground = over(
            page,
            Rgba {
                r: 1.,
                g: 1.,
                b: 1.,
                a: 1.,
            },
        );
        let fill = over(fill, ground);
        let (a, b) = (luminance(over(text, fill)), luminance(fill));
        (a.max(b) + 0.05) / (a.min(b) + 0.05)
    }

    fn built(appearance: Appearance) -> Theme {
        let behaviour = current_behaviour().expect("the host target has a behaviour row");
        theme(appearance, &behaviour)
    }

    /// WCAG AA: 4.5 for text on its surface, filled controls' labels included. (name, text, fill) per appearance.
    /// The OS's own hairlines and the translucent focus ring are not text and stay the OS's.
    #[test]
    fn text_on_surfaces_meets_aa_in_both_appearances() {
        for appearance in [Appearance::Light, Appearance::Dark] {
            let t = built(appearance);
            let c = t.colors;
            let rows = [
                ("foreground on background", c.foreground, c.background),
                ("foreground on surface", c.surface_foreground, c.surface),
                ("primary label on primary", c.primary_foreground, c.primary),
                (
                    "primary label on hover",
                    c.primary_foreground,
                    c.primary_hover,
                ),
                (
                    "primary label on press",
                    c.primary_foreground,
                    c.primary_active,
                ),
                ("secondary label", c.secondary_foreground, c.secondary),
                ("danger label on danger", c.danger_foreground, c.danger),
                ("muted text on background", c.muted_foreground, c.background),
                ("muted text on muted", c.muted_foreground, c.muted),
                ("muted text on surface", c.muted_foreground, c.surface),
                ("danger text on background", c.danger, c.background),
                ("foreground on selection", c.foreground, c.selection),
                ("foreground on bar", c.foreground, t.material.bar.fill()),
                ("foreground on menu", c.foreground, t.material.menu.fill()),
                (
                    "foreground on popover",
                    c.foreground,
                    t.material.popover.fill(),
                ),
                ("foreground on sheet", c.foreground, t.material.sheet.fill()),
            ];
            for (name, text, fill) in rows {
                let ratio = contrast(text, fill, c.background);
                assert!(ratio >= 4.5, "{appearance:?} {name}: {ratio:.2}");
            }
        }
    }

    /// Light and dark differ where they should: colours, materials' fallbacks and shadows; sizes, radii and the
    /// type ramp are the same.
    #[test]
    fn light_and_dark_differ_in_colour_only() {
        let (light, dark) = (built(Appearance::Light), built(Appearance::Dark));
        assert_ne!(light.colors, dark.colors);
        assert_ne!(light.material.menu.fill(), dark.material.menu.fill());
        assert_ne!(light.material.control.fill(), dark.material.control.fill());
        assert_eq!(light.size, dark.size);
        assert_eq!(light.radius, dark.radius);
        assert_eq!(light.text, dark.text);
        assert_eq!(light.parts.ring, dark.parts.ring);
    }

    /// The desktop parts the look turns on, and the three control sizes: (name, got, expected).
    #[test]
    fn the_desktop_parts_and_sizes_are_set() {
        let t = built(Appearance::Light);
        let heights = t.size.controls.map(|m| m.height);
        assert_eq!(
            heights,
            [px(20.), px(22.), px(28.)],
            "small, regular, large"
        );
        let rows = [
            ("ring width", t.parts.ring.width, Some(px(3.))),
            ("arrow", Some(t.parts.arrow.size), Some(px(10.))),
        ];
        for (name, got, expected) in rows {
            assert_eq!(got, expected, "{name}");
        }
        assert!(t.parts.ring.animate, "the ring animates in");
        assert_eq!(t.text.font_family.as_deref(), Some(FONT));
    }

    /// Materials by role: (role, glass). The sidebar is the OS's backdrop, so it never takes our shader.
    #[test]
    fn glass_is_on_the_surfaces_the_parity_table_names() {
        let t = built(Appearance::Dark);
        let m = t.material;
        let rows = [
            ("surface", m.surface, true),
            ("bar", m.bar, true),
            ("sheet", m.sheet, true),
            ("menu", m.menu, true),
            ("popover", m.popover, true),
            ("sidebar", m.sidebar, false),
            ("tooltip", m.tooltip, false),
            ("scrim", m.scrim, false),
            ("control", m.control, false),
        ];
        for (role, material, glass) in rows {
            assert_eq!(matches!(material, Material::Backdrop(_)), glass, "{role}");
        }
        assert!(
            m.sidebar.fill().a < 1.,
            "the OS blur shows through the sidebar"
        );
    }

    /// Every widget's sheet exists on the theme and the rows resolve: (name, resolved style has a row).
    #[test]
    fn the_theme_sheet_resolves_its_rows() {
        let s: ThemeStyles = built(Appearance::Light).styles;
        let rows = [
            (
                "button surface",
                s.button
                    .of(ButtonVariant::Primary)
                    .resolve(ButtonPart::Surface, &[])
                    .corner_radii
                    .top_left
                    .is_some(),
            ),
            (
                "button secondary border",
                s.button
                    .of(ButtonVariant::Secondary)
                    .resolve(ButtonPart::Surface, &[])
                    .border_color
                    .is_some(),
            ),
            (
                "text field",
                s.text_field
                    .resolve(TextFieldPart::Field, &[])
                    .corner_radii
                    .top_left
                    .is_some(),
            ),
            (
                "checkbox",
                s.checkbox
                    .resolve(TogglePart::Indicator, &[])
                    .corner_radii
                    .top_left
                    .is_some(),
            ),
            (
                "radio",
                s.radio
                    .resolve(TogglePart::Indicator, &[])
                    .corner_radii
                    .top_left
                    .is_some(),
            ),
            (
                "switch",
                s.switch
                    .resolve(TogglePart::Indicator, &[])
                    .corner_radii
                    .top_left
                    .is_some(),
            ),
            (
                "menu surface",
                s.menu
                    .resolve(MenuPart::Surface, &[])
                    .corner_radii
                    .top_left
                    .is_some(),
            ),
            (
                "menu highlight",
                s.menu
                    .resolve(MenuPart::Item, &[State::Hovered])
                    .background
                    .is_some(),
            ),
            (
                "popover arrow",
                s.popover
                    .resolve(PopoverPart::Arrow, &[])
                    .background
                    .is_some(),
            ),
            (
                "tooltip",
                s.tooltip
                    .resolve(TooltipPart::Surface, &[])
                    .corner_radii
                    .top_left
                    .is_some(),
            ),
            (
                "select",
                s.select
                    .resolve(SelectPart::Trigger, &[])
                    .corner_radii
                    .top_left
                    .is_some(),
            ),
            (
                "combobox",
                s.combobox
                    .resolve(SelectPart::Trigger, &[])
                    .corner_radii
                    .top_left
                    .is_some(),
            ),
            (
                "date stepper",
                s.date_field
                    .resolve(FieldPart::Stepper, &[])
                    .size
                    .width
                    .is_some(),
            ),
            (
                "time stepper",
                s.time_field
                    .resolve(FieldPart::Stepper, &[])
                    .size
                    .width
                    .is_some(),
            ),
            (
                "scrollbar",
                s.scrollbar
                    .resolve(ScrollbarPart::Thumb, &[])
                    .corner_radii
                    .top_left
                    .is_some(),
            ),
            (
                "segmented",
                s.segmented
                    .resolve(SegmentedPart::Thumb, &[])
                    .corner_radii
                    .top_left
                    .is_some(),
            ),
            (
                "list row",
                s.list
                    .of(ListStyle::Plain)
                    .resolve(ListPart::Row, &[])
                    .corner_radii
                    .top_left
                    .is_some(),
            ),
            (
                "selected row",
                s.list
                    .of(ListStyle::Plain)
                    .resolve(ListPart::Row, &[State::Selected])
                    .background
                    .is_some(),
            ),
            (
                "alert",
                s.dialog
                    .of(Presentation::Center)
                    .resolve(DialogPart::Surface, &[])
                    .corner_radii
                    .top_left
                    .is_some(),
            ),
            (
                "progress",
                s.progress
                    .resolve(ProgressPart::Track, &[])
                    .corner_radii
                    .top_left
                    .is_some(),
            ),
        ];
        for (name, resolved) in rows {
            assert!(resolved, "{name}");
        }
    }
}
