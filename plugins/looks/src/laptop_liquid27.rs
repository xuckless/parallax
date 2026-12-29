// Sizes, colours, corners and motion are measured from macOS 27.3's own controls (a reference app: its window
// sampled per pixel in sRGB, pressed states under a held click, the switch tracked at 60 fps;
// docs/looks-laptop-liquid27.md); only numbers are taken, no asset. What was not measured is ported from
// macosui/macos_ui (Flutter, macOS) @ dec19cf6960721f80165ead6c9c19594030b292f: lib/src/theme/macos_colors.dart
// (focus ring), dialogs/macos_alert_dialog.dart (width 260), theme/tooltip_theme.dart (1 s wait). Copyright (c) 2021
// Reuben Turner. MIT, see third_party/macos-ui/LICENSE. Fixed colours also read parallax-platform's system colour
// role table (react-native-macos's NSColor names, already ported there).
//
// Dropped: the Flutter widget code, wallpaper tinting, window utils, the icon set, rating and relevance indicators.

//! The laptop-liquid27 look (macOS 27), a [`Theme`] as data (docs/looks-laptop-liquid27.md). Parity section 9.3.

use std::time::Duration;

use crate::colour::rgba;
use parallax::gpui::{
    BackdropMaterial, BoxShadow, CornerShape, FontWeight, Hsla, Styled, point, px,
};
use parallax::motion::{Curves, Spring, Timing};
use parallax::platform::behaviour::Behaviour;
use parallax::widgets::text_field::TextFieldPart;
use parallax::widgets::{
    Appearance, ArrowTokens, ButtonPart, ButtonVariant, ColorTokens, ControlMetrics, DialogPart,
    FeedbackTokens, FieldPart, ListPart, Material, MaterialTokens, MenuPart, PopoverPart,
    Presentation, ProgressPart, RingTokens, ScrollbarPart, SegmentedPart, SelectPart, ShadowTokens,
    SizeTokens, SliderPart, SpinnerLook, State, TextTokens, Theme, TogglePart, TooltipPart,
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

/// The light and dark palettes, measured from macOS 27.3's own controls (AppKit and SwiftUI, a window shot in each
/// appearance, read back in sRGB) and its `NSColor` roles. Translucent roles are the OS's own alphas, so they sit
/// right on any window colour. The live accent is the app's (`SystemColors::accent`). To add a role: a field here,
/// a line in [`colors`].
const PALETTES: [(Appearance, Palette); 2] = [
    (
        Appearance::Light,
        Palette {
            // windowBackgroundColor (white since macOS 26), labelColor (0.85 black).
            background: 0xffffffff,
            foreground: 0x000000d9,
            // controlBackgroundColor.
            surface: 0xffffffff,
            // controlAccentColor: a prominent button's fill, as drawn; the OS has no hover, and darkens a press.
            primary: 0x007affff,
            primary_hover: 0x007affff,
            primary_active: 0x036ee6ff,
            // A push button's fill: black at 7.5 % (#ECECEC on white), at 16.5 % pressed (#D5D5D5).
            secondary: 0x00000013,
            secondary_hover: 0x00000013,
            secondary_active: 0x0000002a,
            // An unchecked box, a slider's track: black at 10 % (#E6E6E6); its text is secondaryLabelColor (0.5).
            muted: 0x0000001a,
            muted_foreground: 0x00000080,
            // What a ghost button's hover and a row light up: measure.
            accent: 0x0000000d,
            // systemRedColor, as a prominent destructive button draws it.
            danger: 0xff383cff,
            danger_foreground: 0xffffffff,
            danger_hover: 0xff383cff,
            danger_active: 0xe63236ff,
            // separatorColor.
            border: 0x0000001a,
            // A switch's off track (#E0E0E0 to #E4E4E4).
            input: 0x0000001c,
            // keyboardFocusIndicatorColor.
            ring: 0x0067f480,
            overlay: 0x00000050,
            // selectedTextBackgroundColor.
            selection: 0xb3d7ffff,
            shadow: 0x00000040,
            glass_tint: 0xf7f7faff,
            thumb: 0xffffffff,
        },
    ),
    (
        Appearance::Dark,
        Palette {
            // windowBackgroundColor, labelColor (0.85 white).
            background: 0x1e1e1eff,
            foreground: 0xffffffd9,
            // measure: a raised surface (a menu's solid fallback).
            surface: 0x2b2b2dff,
            primary: 0x007affff,
            primary_hover: 0x007affff,
            // A press lightens in dark (#2D87FF).
            primary_active: 0x2d87ffff,
            // A push button's fill: white at 7.5 % (#2F3030 on the window).
            secondary: 0xffffff13,
            secondary_hover: 0xffffff13,
            secondary_active: 0xffffff2a,
            // An unchecked box, a slider's track: white at 10 % (#343536); secondaryLabelColor (0.55).
            muted: 0xffffff1a,
            muted_foreground: 0xffffff8c,
            accent: 0xffffff0d,
            danger: 0xff4245ff,
            danger_foreground: 0xffffffff,
            danger_hover: 0xff4245ff,
            danger_active: 0xff6165ff,
            // separatorColor (0.12 white).
            border: 0xffffff1f,
            // A switch's off track (#313233).
            input: 0xffffff16,
            ring: 0x1aa9ff80,
            overlay: 0x00000080,
            selection: 0x3f638bff,
            shadow: 0x00000080,
            glass_tint: 0x292930ff,
            // The OS keeps knobs white in dark.
            thumb: 0xffffffff,
        },
    ),
];

/// The palette's roles as colour tokens. Starts from the neutral palette, so a role the palette doesn't name stays.
fn colors(p: &Palette) -> ColorTokens {
    let mut c = ColorTokens::NEUTRAL_LIGHT;
    c.background = rgba(p.background);
    c.foreground = rgba(p.foreground);
    c.surface = rgba(p.surface);
    c.surface_foreground = rgba(p.foreground);
    c.primary = rgba(p.primary);
    c.primary_foreground = rgba(0xffffffff);
    c.primary_hover = rgba(p.primary_hover);
    c.primary_active = rgba(p.primary_active);
    c.secondary = rgba(p.secondary);
    c.secondary_foreground = rgba(p.foreground);
    c.secondary_hover = rgba(p.secondary_hover);
    c.secondary_active = rgba(p.secondary_active);
    c.muted = rgba(p.muted);
    c.muted_foreground = rgba(p.muted_foreground);
    c.accent = rgba(p.accent);
    c.accent_foreground = rgba(p.foreground);
    c.danger = rgba(p.danger);
    c.danger_foreground = rgba(p.danger_foreground);
    c.danger_hover = rgba(p.danger_hover);
    c.danger_active = rgba(p.danger_active);
    c.border = rgba(p.border);
    c.input = rgba(p.input);
    c.slider_track = c.input;
    c.ring = rgba(p.ring);
    c.overlay = rgba(p.overlay);
    c.selection = rgba(p.selection);
    c.shadow = rgba(p.shadow);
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
    let (tint, surface) = (rgba(p.glass_tint), c.surface);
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
    m.control = Material::Solid(rgba(p.thumb));
    // Glass behaviours (docs/widgets-glass.md): the source's merge (`inputs` stage, `glass.merge = 9`; measure:
    // the OS's own), menus and popovers growing from their trigger (G15). No glow (G13): a pressed glass button on
    // macOS 27 changes shade evenly, with no light spreading from the pointer (measured: a held press, captured).
    m.glass.merge = px(9.);
    m.glass.glow = false;
    m.glass.morph = true;
    m
}

/// Control rows in `ControlSize` order: AppKit's small, regular and large push buttons as macOS 27.3 lays them out
/// (heights 20, 24, 28; the padding is the button's width less its title's, halved).
const CONTROLS: [(f32, f32, f32, f32); 3] = [
    // (height, padding_x, gap, icon)
    (20., 9., 4., 12.),
    (24., 11., 4., 14.),
    (28., 14., 6., 16.),
];

/// Toggle rows in `ControlSize` order: (indicator, mark, mark stroke, switch w, switch h, switch inset, slider
/// track, slider thumb height). Measured on macOS 27.3: a 54 × 22 switch whose 31 × 20 knob ([`KNOB`]) sits 2 from
/// the ends, a 16 check box and radio, a 6 slider track under a 20 × 16 knob ([`SLIDER_KNOB_WIDTH`]).
/// needs: a knob size per control size (the OS's small switch is 44 × 20 with a 25 knob, its large 64 × 27 with a
/// 37 knob); until then every size draws the regular switch.
const TOGGLES: [[f32; 8]; 3] = [
    [14., 8., 1.75, 54., 22., 2., 6., 16.],
    [16., 9., 2., 54., 22., 2., 6., 16.],
    [16., 9., 2., 54., 22., 2., 6., 16.],
];

/// The switch's knob: a capsule, the same on and off (the OS does not stretch it under the pointer).
const KNOB: (f32, f32) = (31., 20.);
/// A slider knob's width; its height is the toggle row's.
const SLIDER_KNOB_WIDTH: f32 = 20.;
/// A regular control's corner (push button, field, pop-up button, segmented control), continuous.
const CONTROL_RADIUS: f32 = 6.;

/// A menu's corner; its highlighted row sits 5 inside it, so its corner is 7 (concentric), and is 24 high.
const MENU_RADIUS: f32 = 12.;

/// A text field's corner.
const FIELD_RADIUS: f32 = CONTROL_RADIUS;

/// The type ramp: `NSFont.preferredFont(forTextStyle:)` on macOS 27.3 (large title 26 / 32, headline 13 semibold,
/// body 13 / 16, subheadline 11 / 14, caption 10 / 13). Control labels are one line high; every push button size
/// but small has a 13 label.
const TYPE_RAMP: [(f32, FontWeight, f32); 9] = [
    (26., FontWeight::NORMAL, 32. / 26.),   // display
    (13., FontWeight::SEMIBOLD, 16. / 13.), // title
    (13., FontWeight::NORMAL, 16. / 13.),   // body
    (11., FontWeight::NORMAL, 14. / 11.),   // body_small
    (13., FontWeight::NORMAL, 1.),          // label_large
    (13., FontWeight::NORMAL, 1.),          // label
    (11., FontWeight::NORMAL, 1.),          // label_small
    (10., FontWeight::NORMAL, 1.3),         // caption
    (10., FontWeight::NORMAL, 1.),          // caption_small
];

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
    // measure: a unified toolbar's height; titles are centred. A segmented control is 24 high and its selected
    // segment fills it edge to edge.
    s.nav.app_bar_height = px(52.);
    s.nav.title_inset = None;
    s.nav.center_title = true;
    s.nav.segmented_height = px(24.);
    s.nav.segmented_inset = px(0.);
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
    let mut t = crate::derived::start(Theme::neutral_sized(
        appearance,
        behaviour,
        &parallax::widgets::Sizing::design(behaviour),
    ));
    t.colors = c;
    t.text = TextTokens::with_ramp(FONT, &FONT_FALLBACKS, TYPE_RAMP);
    t.size = sizes(behaviour.min_touch_target);
    // A check box's corner, then a regular control's.
    t.radius.sm = px(5.);
    t.radius.md = px(CONTROL_RADIUS);
    // A menu's corner (measured); a popover's and a card's follow it.
    t.radius.lg = px(MENU_RADIUS);
    t.shadow = ShadowTokens::elevations(c.shadow);
    t.material = materials(p, &c);
    t.feedback = crate::derived::feedback(FeedbackTokens::neutral(appearance, &c));
    // A bar is 8 high (measured); the spinner turns spokes (12 on the OS: needs a spoke count) once a second.
    t.feedback.progress.height = px(8.);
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
    // Motion, from a 60 fps recording of the OS's own controls: a switch's knob is half way in 98 ms, 90 % there in
    // 195 ms and overshoots by about 2.7 % (a spring: response 0.4 s, damping 0.75); a segmented control's selection
    // jumps. macos_ui's 1 s tooltip wait; menus fade.
    t.motion.toggle = Spring::from_response(Duration::from_millis(400), 0.75).into();
    t.motion.indicator = Timing::new(Duration::from_millis(1), Curves::LINEAR).into();
    t.motion.tooltip_show_delay = Duration::from_secs(1);
    // The focus ring: 3 px outside the border, animated in (parity G21).
    t.parts.ring = {
        let mut ring: RingTokens = t.parts.ring;
        ring.visible = true;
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
    let knob = Some(parallax::gpui::size(px(KNOB.0), px(KNOB.1)));
    t.parts.switch_thumb.off = knob;
    t.parts.switch_thumb.on = knob;
    t.parts.track.thumb_width = Some(px(SLIDER_KNOB_WIDTH));
    t.styles = styles(appearance, &c);
    t.styles = crate::derived::rows(t.styles, &t.colors, t.radius.md);
    t
}

/// A rounded corner of `radius`, continuous as the OS draws its own (capsules stay `rounded_full`).
fn round<S: Styled>(s: S, radius: f32) -> S {
    s.rounded(px(radius)).corner_shape(CornerShape::Continuous)
}

/// A knob's shadow: a soft drop under a white capsule (measured: about 3 px of blur, 12 % black at its darkest).
fn knob_shadow() -> Vec<BoxShadow> {
    vec![BoxShadow {
        color: rgba(0x0000002e),
        offset: point(px(0.), px(1.)),
        blur_radius: px(3.),
        spread_radius: px(0.),
        inset: false,
    }]
}

/// The theme sheet: the OS's fills, corners and knobs over the widgets' own looks, one row per part and state. Every
/// value is measured from macOS 27.3's controls unless its comment says otherwise. To restyle a widget: a row on its
/// sheet.
fn styles(a: Appearance, c: &ColorTokens) -> parallax::widgets::ThemeStyles {
    let mut s = parallax::widgets::ThemeStyles::default();
    let c = *c;
    let dark = a == Appearance::Dark;
    let (white, none) = (rgba(0xffffffff), rgba(0x00000000));
    // The widgets outline a fill in its own colour; over a translucent fill that doubles the edge, so it goes.
    // Button titles are medium weight; the other controls' labels stay regular.
    s.button = s.button.all(|s| {
        s.part(ButtonPart::Surface, |s| {
            round(s, CONTROL_RADIUS)
                .border_color(none)
                .font_weight(FontWeight::MEDIUM)
        })
    });
    // A prominent button disabled: its fill at 65 %, its label fading with it.
    for variant in [ButtonVariant::Primary, ButtonVariant::Danger] {
        let fill = variant.colors(&c).rest;
        s.button = s.button.variant(variant, |s| {
            s.part_state(ButtonPart::Surface, State::Disabled, |s| {
                s.bg(fill.opacity(0.65)).text_color(white.opacity(0.6))
            })
        });
    }
    // A push button disabled: black (white in dark) at 4 % under a tertiary label.
    s.button = s.button.variant(ButtonVariant::Secondary, |s| {
        s.part_state(ButtonPart::Surface, State::Disabled, |s| {
            s.bg(c.foreground.opacity(0.04))
                .text_color(c.foreground.opacity(0.3))
        })
    });
    // The glass button (`.buttonStyle(.glass)`): a near-white (dark: lifted grey) glass with a hairline rim.
    let (glass_fill, rim) = match dark {
        false => (rgba(0xf9f9f9ff), rgba(0x00000014)),
        true => (rgba(0x3b3c3eff), rgba(0xffffff26)),
    };
    s.button = s.button.variant(ButtonVariant::Outline, |s| {
        s.part(ButtonPart::Surface, |s| {
            s.bg(none)
                .backdrop(
                    BackdropMaterial::glass()
                        .bezel(0.)
                        .depth(0.)
                        .frost(12.)
                        .milk(0.9)
                        .tint(glass_fill)
                        .fallback(glass_fill),
                )
                .border_1()
                .border_color(rim)
                .shadow_sm()
        })
    });
    // A borderless button's label is the secondary label colour.
    s.button = s.button.variant(ButtonVariant::Ghost, |s| {
        s.part(ButtonPart::Surface, |s| s.text_color(c.muted_foreground))
    });
    // A field: white (dark: 25 % black) inside a hairline, 1 px outside the control's 24.
    let (field_fill, field_line) = match dark {
        false => (rgba(0xffffffff), rgba(0x00000014)),
        true => (rgba(0x00000040), rgba(0xffffff0d)),
    };
    s.text_field = s.text_field.part(TextFieldPart::Field, |s| {
        round(s, FIELD_RADIUS)
            .border_1()
            .border_color(field_line)
            .bg(field_fill)
    });
    // A box off is a borderless grey fill; on, the accent; disabled, the widget's own grey mark alone.
    let on = |s: parallax::widgets::StateStyle| s.bg(c.primary).border_color(c.primary);
    s.checkbox = s
        .checkbox
        .part(TogglePart::Indicator, |s| {
            round(s, 5.).bg(c.muted).border_color(none)
        })
        .part_state(TogglePart::Indicator, State::Checked, on)
        .part_state(TogglePart::Indicator, State::Mixed, on)
        .part_state(TogglePart::Indicator, State::Disabled, |s| {
            s.bg(c.muted).border_color(none)
        });
    // A radio on is the accent with a 5 px white dot.
    s.radio = s
        .radio
        .part(TogglePart::Indicator, |s| {
            s.rounded_full().bg(c.muted).border_color(none)
        })
        .part_state(TogglePart::Indicator, State::Checked, on)
        .part(TogglePart::Mark, |s| s.size(px(5.)).bg(white))
        .part_state(TogglePart::Indicator, State::Disabled, |s| s.opacity(0.5));
    // The switch: the accent on, a white capsule knob with a soft shadow; disabled, the whole control at 65 %.
    s.switch = s
        .switch
        .part(TogglePart::Indicator, |s| s.rounded_full())
        .part_state(TogglePart::Indicator, State::Disabled, |s| s.opacity(0.65))
        .part_state(TogglePart::Indicator, State::Checked, |s| s.bg(c.primary))
        .part(TogglePart::Thumb, |s| s.bg(white).shadow(knob_shadow()));
    // The slider's knob: a white capsule, no outline.
    s.slider = s.slider.part(SliderPart::Thumb, |s| {
        s.bg(white).border_0().shadow(knob_shadow())
    });
    s.menu = s
        .menu
        .part(MenuPart::Surface, |s| {
            round(s, MENU_RADIUS).border_1().border_color(c.border)
        })
        .part(MenuPart::Item, |s| round(s, MENU_RADIUS - 5.).h(px(24.)))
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
            round(s, MENU_RADIUS).border_1().border_color(c.border)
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
    // A pop-up button is a push button: the same grey fill, no outline.
    s.select = s.select.part(SelectPart::Trigger, |s| {
        round(s, CONTROL_RADIUS).bg(c.secondary).border_color(none)
    });
    s.combobox = s.combobox.part(SelectPart::Trigger, |s| {
        round(s, CONTROL_RADIUS).bg(c.secondary).border_color(none)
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
    // A segmented control: the push button's grey track; the selected segment is the accent under a white label.
    s.segmented = s
        .segmented
        .part(SegmentedPart::Track, |s| {
            round(s, CONTROL_RADIUS).bg(c.secondary)
        })
        .part(SegmentedPart::Thumb, |s| {
            round(s, CONTROL_RADIUS).bg(c.primary).shadow(Vec::new())
        })
        .part(SegmentedPart::Label, |s| s.text_color(c.foreground))
        .part_state(SegmentedPart::Label, State::Selected, |s| {
            s.text_color(white)
        });
    // A selected row is the accent, rounded (AppKit's source list).
    s.list = s.list.all(|s| {
        s.part(ListPart::Row, |s| round(s, 5.))
            .part_state(ListPart::Row, State::Selected, |s| s.bg(c.primary))
    });
    s.dialog = s.dialog.variant(Presentation::Center, |s| {
        // macos_ui's alert: radius 12.
        s.part(DialogPart::Surface, |s| round(s, 12.))
    });
    // The bar's track: black at 6 % (white at 8 % in dark).
    let bar_track = c.foreground.opacity(if dark { 0.08 } else { 0.06 });
    s.progress = s
        .progress
        .part(ProgressPart::Track, |s| s.rounded_full().bg(bar_track));
    s
}

#[cfg(test)]
mod tests {
    use parallax::platform::behaviour::current_behaviour;
    use parallax::widgets::{ListStyle, ThemeStyles};

    use super::*;

    /// WCAG contrast of `text` on `fill` painted over the window's `page`, itself over white.
    fn page_contrast(text: Hsla, fill: Hsla, page: Hsla) -> f32 {
        let ground = crate::colour::over(page, Hsla::white());
        crate::test_support::contrast(text, fill, ground)
    }

    fn built(appearance: Appearance) -> Theme {
        let behaviour = current_behaviour().expect("the host target has a behaviour row");
        theme(appearance, &behaviour)
    }

    /// WCAG contrast, (name, text, fill, least) per appearance: 4.5 (AA) for text on the look's surfaces; 3 for the
    /// OS's own pairings, which are the OS's colours as measured and sit between 3 and 4.5 (white on the accent and
    /// on red, the secondary label, red text). The OS's hairlines and the translucent focus ring are not text.
    #[test]
    fn text_on_surfaces_meets_its_contrast_in_both_appearances() {
        for appearance in [Appearance::Light, Appearance::Dark] {
            let t = built(appearance);
            let c = t.colors;
            let rows = [
                ("foreground on background", c.foreground, c.background, 4.5),
                (
                    "foreground on surface",
                    c.surface_foreground,
                    c.surface,
                    4.5,
                ),
                (
                    "primary label on primary",
                    c.primary_foreground,
                    c.primary,
                    3.,
                ),
                (
                    "primary label on hover",
                    c.primary_foreground,
                    c.primary_hover,
                    3.,
                ),
                (
                    "primary label on press",
                    c.primary_foreground,
                    c.primary_active,
                    3.,
                ),
                ("secondary label", c.secondary_foreground, c.secondary, 4.5),
                ("danger label on danger", c.danger_foreground, c.danger, 3.),
                (
                    "muted text on background",
                    c.muted_foreground,
                    c.background,
                    3.,
                ),
                ("muted text on muted", c.muted_foreground, c.muted, 3.),
                ("muted text on surface", c.muted_foreground, c.surface, 3.),
                ("danger text on background", c.danger, c.background, 3.),
                ("foreground on selection", c.foreground, c.selection, 4.5),
                (
                    "foreground on bar",
                    c.foreground,
                    t.material.bar.fill(),
                    4.5,
                ),
                (
                    "foreground on menu",
                    c.foreground,
                    t.material.menu.fill(),
                    4.5,
                ),
                (
                    "foreground on popover",
                    c.foreground,
                    t.material.popover.fill(),
                    4.5,
                ),
                (
                    "foreground on sheet",
                    c.foreground,
                    t.material.sheet.fill(),
                    4.5,
                ),
            ];
            for (name, text, fill, least) in rows {
                let ratio = page_contrast(text, fill, c.background);
                assert!(
                    ratio >= least,
                    "{appearance:?} {name}: {ratio:.2} < {least}"
                );
            }
        }
    }

    /// Light and dark differ where they should: colours, materials' fallbacks and shadows; sizes, radii, the type
    /// ramp and the knobs (white in both, as the OS's) are the same.
    #[test]
    fn light_and_dark_differ_in_colour_only() {
        let (light, dark) = (built(Appearance::Light), built(Appearance::Dark));
        assert_ne!(light.colors, dark.colors);
        assert_ne!(light.material.menu.fill(), dark.material.menu.fill());
        assert_eq!(light.material.control.fill(), dark.material.control.fill());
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
            [px(20.), px(24.), px(28.)],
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
