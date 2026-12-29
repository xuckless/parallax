// Sizes, colours, corners and curves are measured from iOS 27.2's own controls (a reference app in the simulator:
// pixels sampled in sRGB, animations tracked at 60 fps; docs/looks-liquid27.md); only numbers are taken, no asset.
// What was not measured is ported from Flutter's cupertino library (`packages/flutter/lib/src/cupertino/`:
// `text_theme.dart`, `nav_bar.dart`, `switch.dart`) @ Flutter 3.50.1. Copyright 2014 The Flutter Authors.
// BSD-3-Clause, see third_party/flutter/LICENSE. Ledger: third_party/flutter/PORTED.md.
//
// Dropped: Flutter's widget code (only sizes are taken). A constant marked `measure:` is still unmeasured.

//! The liquid27 look (iOS 27: system colours, Dynamic Type, glass bars and menus), as theme data over parallax-widgets
//! (docs/looks-liquid27.md). Parity table: section 9.2. Glass behaviours (merge, glow, morph, stretch, edge fade,
//! the sheet per detent) are `MaterialTokens::glass` rows.

use std::time::Duration;

use crate::colour::rgb;
use parallax::gpui::{BackdropMaterial, BoxShadow, CornerShape, FontWeight, Hsla, hsla, point, px};
use parallax::motion::Spring;
use parallax::platform::behaviour::Behaviour;
use parallax::widgets::text_field::TextFieldPart;
use parallax::widgets::{
    Appearance, ButtonPart, ButtonVariant, ColorTokens, DialogPart, Material, MaterialTokens,
    MenuOpen, MenuPart, PopoverPart, Presentation, ProgressPart, SegmentedPart, SliderPart, State,
    TabBarPart, TabBarShape, TextTokens, Theme, ToastPart, TogglePart,
};

/// The system UI font, then faces for targets without it. SF is not redistributable: Apple targets resolve the first
/// name to the system font (HIG: reference only), the rest name open faces.
const FONT: &str = ".SystemUIFont";
const FONT_FALLBACKS: [&str; 3] = ["Inter", "Roboto", "Noto Sans"];

/// The colour for `appearance`: (light, dark). Add a colour as a row; every role names its UIKit semantic colour.
fn pick(appearance: Appearance, light: Hsla, dark: Hsla) -> Hsla {
    [light, dark][appearance as usize]
}

/// UIKit's semantic colours as the OS resolves them (`UIColor.resolvedColor` in each appearance) and as its
/// controls draw them in the simulator: (role, light, dark). To add a colour: a field and its row.
struct Palette {
    blue: Hsla,
    green: Hsla,
    red: Hsla,
    label: Hsla,
    secondary_label: Hsla,
    tertiary_label: Hsla,
    background: Hsla,
    raised: Hsla,
    grey6: Hsla,
    /// `systemFill`: a bar's track.
    fill: Hsla,
    /// `secondarySystemFill`: a bordered button.
    fill2: Hsla,
    /// `tertiarySystemFill`: a segmented control's track.
    fill3: Hsla,
    /// A switch's off track, as drawn.
    switch_off: Hsla,
    /// A slider's empty track, as drawn.
    slider_track: Hsla,
    /// A rounded text field's hairline, as drawn.
    field_line: Hsla,
    /// The segmented control's selected segment, as drawn.
    segment: Hsla,
    separator: Hsla,
}

fn palette(a: Appearance) -> Palette {
    let p = |light: Hsla, dark: Hsla| pick(a, light, dark);
    Palette {
        blue: p(rgb(0x0088FF, 1.), rgb(0x0091FF, 1.)),
        green: p(rgb(0x34C759, 1.), rgb(0x30D158, 1.)),
        red: p(rgb(0xFF383C, 1.), rgb(0xFF4245, 1.)),
        label: p(rgb(0x000000, 1.), rgb(0xFFFFFF, 1.)),
        secondary_label: p(rgb(0x3C3C43, 0.6), rgb(0xEBEBF5, 0.6)),
        tertiary_label: p(rgb(0x3C3C43, 0.3), rgb(0xEBEBF5, 0.3)),
        background: p(rgb(0xFFFFFF, 1.), rgb(0x000000, 1.)),
        raised: p(rgb(0xFFFFFF, 1.), rgb(0x1C1C1E, 1.)),
        grey6: p(rgb(0xF2F2F7, 1.), rgb(0x1C1C1E, 1.)),
        fill: p(rgb(0x787880, 0.2), rgb(0x787880, 0.36)),
        fill2: p(rgb(0x787880, 0.16), rgb(0x787880, 0.32)),
        fill3: p(rgb(0x767680, 0.12), rgb(0x767680, 0.24)),
        switch_off: p(rgb(0xC5C5C7, 1.), rgb(0x464649, 1.)),
        slider_track: p(rgb(0xE6E6E6, 1.), rgb(0x191919, 1.)),
        field_line: p(rgb(0xCCCCCC, 1.), rgb(0x333333, 1.)),
        segment: p(rgb(0xFFFFFF, 1.), rgb(0x5A5A5F, 1.)),
        separator: p(rgb(0x3C3C43, 0.12), rgb(0x545458, 0.5)),
    }
}

/// The colour a pressed `colour` shows. measure: the OS dims a pressed bordered button; this is 12 % darker.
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
    // A bordered button: `secondarySystemFill` under the tint colour.
    t.secondary = c.fill2;
    t.secondary_foreground = c.blue;
    t.secondary_hover = c.fill2;
    t.secondary_active = c.fill;
    t.muted = c.grey6;
    t.muted_foreground = c.secondary_label;
    t.accent = c.fill3;
    t.accent_foreground = c.label;
    t.danger = c.red;
    t.danger_foreground = rgb(0xFFFFFF, 1.);
    t.danger_hover = c.red;
    t.danger_active = pressed(c.red);
    t.border = c.separator;
    // A switch's off track.
    t.input = c.switch_off;
    t.ring = c.blue;
    // UIKit's dimming view: black at 40 %.
    t.overlay = rgb(0x000000, 0.4);
    t.selection = hsla(c.blue.h, c.blue.s, c.blue.l, 0.2);
    t.shadow = pick(a, rgb(0x000000, 0.12), rgb(0x000000, 0.4));
    t
}

/// Dynamic Type at the Large size (`UIFont.TextStyle`): (size, weight, line height ÷ size). Control labels have a line
/// exactly their size (the control's height sets where the label sits), as the neutral ramp does.
/// Roles: display = largeTitle, title = headline, body = body, body_small = subheadline, caption = the tab bar label
/// (Framework7's 12), caption_small = caption2. To retune a role: its row.
const TYPE_RAMP: [(f32, FontWeight, f32); 9] = [
    (34., FontWeight::BOLD, 41. / 34.),     // display
    (17., FontWeight::SEMIBOLD, 22. / 17.), // title
    (17., FontWeight::NORMAL, 22. / 17.),   // body
    (15., FontWeight::NORMAL, 20. / 15.),   // body_small
    // Flutter's `CupertinoButton` labels: 17 pt, 15 pt for the small size.
    (17., FontWeight::NORMAL, 1.),  // label_large
    (17., FontWeight::NORMAL, 1.),  // label
    (15., FontWeight::NORMAL, 1.),  // label_small
    (12., FontWeight::MEDIUM, 1.2), // caption
    (11., FontWeight::NORMAL, 1.),  // caption_small
];

/// Corner radii measured on iOS 27.2 (the point where a corner's inset equals its drop, as a circle's 0.293 r): a
/// section of an inset list, an alert, a sheet.
const SECTION_RADIUS: f32 = 26.;
const ALERT_RADIUS: f32 = 34.;
const SHEET_RADIUS: f32 = 38.;

/// A knob's width (switch and slider), measured in the simulator.
const KNOB_WIDTH: f32 = 37.;

/// Glass rows, fitted to iOS 27.2's own glass (`glassEffect(.regular)` over colour stripes in the simulator, read
/// back per pixel): `FINISH` is a blur of about 12 pt sigma, saturation near 1.8, no grain. Each row is (material,
/// [light milk, dark milk]): the OS's milk is white in light and dark in dark. `IOS`: a control or a floating bar,
/// with the lens shape (bezel, depth) of the owner's glass shader's iOS row (private, @ 8bba8d9). `BAR`: the finish
/// flat, for full-width bars (lensing a long edge looks wrong). `OVERLAY`: menus, popovers and alerts, denser.
/// `SHEET`: a sheet at its large detent, nearly opaque. `LENS`: what a finger holds. To retune a role: its row.
const FINISH: BackdropMaterial = BackdropMaterial::glass()
    .frost(28.)
    .saturation(1.8)
    .shine(1.15)
    .edge(0.3)
    .grain(0.);
const IOS: (BackdropMaterial, [f32; 2]) = (FINISH.bezel(12.).depth(12.), [0.45, 0.3]);
const BAR: (BackdropMaterial, [f32; 2]) = (FINISH, [0.45, 0.3]);
const OVERLAY: (BackdropMaterial, [f32; 2]) = (FINISH, [0.7, 0.6]);
const SHEET: (BackdropMaterial, [f32; 2]) = (FINISH, [0.9, 0.88]);
const LENS: (BackdropMaterial, [f32; 2]) = (
    BackdropMaterial::glass()
        .bezel(10.)
        .depth(14.)
        .frost(3.)
        .saturation(1.2)
        .edge(0.5)
        .dispersion(0.012),
    [0.08, 0.08],
);

/// The glass `row` in `a`: its milk for the appearance, tinted white in light and near black in dark (measured:
/// dark glass dims what is behind it), falling back to `solid` when the GPU draws no backdrops or transparency is
/// reduced.
fn glass((row, milk): (BackdropMaterial, [f32; 2]), a: Appearance) -> BackdropMaterial {
    let (tint, solid) = (
        pick(a, rgb(0xFFFFFF, 1.), rgb(0x1C1C1E, 1.)),
        pick(a, rgb(0xF2F2F7, 0.92), rgb(0x1C1C1E, 0.92)),
    );
    row.milk(milk[a as usize]).tint(tint).fallback(solid)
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
    let mut theme = crate::derived::start(Theme::neutral_sized(
        appearance,
        behaviour,
        &parallax::widgets::Sizing::design(behaviour),
    ));
    let c = colors(appearance);
    let p = palette(appearance);
    theme.colors = c;
    theme.text = TextTokens::with_ramp(FONT, &FONT_FALLBACKS, TYPE_RAMP);
    theme.material = materials(appearance, &c);
    theme.shadow = parallax::widgets::ShadowTokens::elevations(c.shadow);
    // Control rows (small, medium, large): (height, padding_x, gap, icon). SwiftUI's bordered buttons at each
    // `controlSize`, as laid out in the simulator: 28, 34 and 50 high, the title 10, 12 and 20 from the ends.
    for (row, (height, padding_x, gap, icon)) in theme.size.controls.iter_mut().zip([
        (28., 10., 6., 16.),
        (34., 12., 6., 18.),
        (50., 20., 8., 22.),
    ]) {
        row.height = px(height);
        row.padding_x = px(padding_x);
        row.gap = px(gap);
        row.icon_size = px(icon);
    }
    // Radii (measured): a check box's 7 is Flutter's; a section of an inset list and a card are 26; controls are
    // capsules by their sheet rows.
    theme.radius.sm = px(7.);
    theme.radius.md = px(10.);
    theme.radius.lg = px(SECTION_RADIUS);
    // An inset grouped list: 52 rows, 16 from the screen's edges and inside the section.
    theme.lists.row_min_height = px(52.);
    theme.lists.row_padding_x = px(16.);
    theme.lists.row_padding_y = px(8.);
    theme.lists.inset_margin = px(16.);
    // Toggles (small, medium, large), (indicator, mark, switch w, switch h, slider thumb height). The OS has one
    // switch and one slider (measured in the simulator): a 63 × 28 switch whose 37 × 24 knob sits 2 from the ends, a
    // 6 slider track under a 37 × 24 knob; every row draws them. iOS has no check box or radio: theirs are Flutter's
    // 18 (`checkbox.dart` `width`), scaled per row.
    for (row, (indicator, mark, switch_w, switch_h, thumb)) in theme.size.toggles.iter_mut().zip([
        (16., 7., 63., 28., 24.),
        (18., 8., 63., 28., 24.),
        (22., 10., 63., 28., 24.),
    ]) {
        row.indicator = px(indicator);
        row.mark = px(mark);
        row.switch_width = px(switch_w);
        row.switch_height = px(switch_h);
        row.switch_inset = px(2.);
        row.slider_track = px(6.);
        row.slider_thumb = px(thumb);
    }
    // Navigation: a 44 bar, the 52 large-title row and a centred title (Flutter `nav_bar.dart`). The tab bar is
    // measured: a 62 capsule as wide as its items, 21 above the screen's bottom, each item 79 wide and 4 inside it
    // (so the selected item's pill is 54 high); the segmented control is 32 with a 2 inset.
    theme.size.nav.app_bar_height = px(44.);
    theme.size.nav.title_inset = None;
    theme.size.nav.large_title_height = px(52.);
    theme.size.nav.center_title = true;
    theme.size.nav.tab_bar_height = px(62.);
    theme.size.nav.tab_bar_shape = TabBarShape::Floating {
        margin: px(21.),
        item_width: px(79.),
        inset: px(4.),
    };
    theme.size.nav.icon_size = px(28.);
    // The icon's box; the selection pill is the item's own (the sheet).
    theme.size.nav.item_indicator_width = px(64.);
    theme.size.nav.item_indicator_height = px(28.);
    // A segmented control is a 32 capsule, its selected segment a 28 capsule 2 inside (measured).
    theme.size.nav.segmented_height = px(32.);
    theme.size.nav.segmented_inset = px(2.);
    // An alert is 320 wide with a 34 radius (measured; 270 before iOS 26).
    theme.size.dialogs.width = px(320.);
    // A menu row is 44 high (UIMenu); its width is 250 before 26 (parity table). measure: the menu width and row on 26+.
    theme.size.menu_max_width = px(250.);
    // Menus open out of their button (parity: "menu morphs out of its button").
    // measure: the start scale (0.2 is the owner's overlays study's menu).
    theme.parts.ring.visible = true;
    theme.parts.menu_open = MenuOpen::FromAnchor { start_scale: 0.2 };
    // The knobs are capsules (measured: 37 × 24, switch and slider alike). A held switch knob stretches: Framework7's
    // 1.4 times (`toggle-ios.less`); measure: the OS's own.
    let knob = |width| Some(parallax::gpui::size(px(width), px(24.)));
    theme.parts.switch_thumb.off = knob(KNOB_WIDTH);
    theme.parts.switch_thumb.on = knob(KNOB_WIDTH);
    theme.parts.switch_thumb.pressed = knob(KNOB_WIDTH * 1.4);
    theme.parts.track.thumb_width = Some(px(KNOB_WIDTH));
    // A bar is 4 high (measured).
    theme.feedback.progress.height = px(4.);
    theme.motion = motion(theme.motion);
    theme.styles = styles(appearance, &p);
    theme.styles = crate::derived::rows(theme.styles, &theme.colors, theme.radius.md);
    theme
}

/// Transitions, fitted to iOS 27.2's own motion: each is a simulator recording at 60 fps of the stock control
/// changing, its moving edge tracked per frame and a spring fitted to the track (half way and 90 % times). A switch's
/// knob: half way in 64 ms, 90 % in 158 ms, no overshoot. The segmented thumb: 105 ms and 207 ms, 0.7 % past its
/// end. A sheet rising or leaving: 94 ms and 220 ms, no overshoot. An alert: in within 100 ms, out in about 250 ms.
/// measure: a menu's own open (the alert's stands in) and the pushed page (parallax-motion's per-platform table).
fn motion(mut m: parallax::widgets::MotionTokens) -> parallax::widgets::MotionTokens {
    m.open = Spring::from_response(Duration::from_millis(125), 1.).into();
    m.close = Spring::from_response(Duration::from_millis(250), 1.).into();
    m.sheet = Spring {
        overshoot_clamping: true,
        ..Spring::from_response(Duration::from_millis(353), 1.)
    }
    .into();
    m.toggle = Spring::from_response(Duration::from_millis(250), 1.).into();
    m.sheet_close = m.close.clone();
    m.indicator = Spring::from_response(Duration::from_millis(350), 0.86).into();
    // Glass toasts and alerts arrive by the owner's `arrive` (G19, in the widgets); menus and popovers morph (G15).
    m
}

/// A knob's shadow, as the OS draws under its white capsule (measured: a soft 6 % drop about 8 px wide).
fn knob_shadow() -> Vec<BoxShadow> {
    vec![BoxShadow {
        color: rgb(0x000000, 0.14),
        offset: point(px(0.), px(2.)),
        blur_radius: px(8.),
        spread_radius: px(0.),
        inset: false,
    }]
}

/// The theme sheets, one row per widget part and state. Fills and sizes are measured from SwiftUI's stock controls in
/// the simulator unless a comment names another source. To restyle a widget: a row here.
fn styles(a: Appearance, p: &Palette) -> parallax::widgets::ThemeStyles {
    use parallax::gpui::Styled as _;
    let mut s = parallax::widgets::ThemeStyles::default();
    let (white, none) = (rgb(0xFFFFFF, 1.), rgb(0x000000, 0.));
    // The glass button's own tint: near white in light, a lifted black in dark, its rim a hairline of light.
    let (glass_fill, glass_rim) = pick_pair(
        a,
        (rgb(0xFDFDFD, 1.), rgb(0x000000, 0.1)),
        (rgb(0x202020, 1.), rgb(0xFFFFFF, 0.2)),
    );
    // Every button is a capsule with no outline of its own (the widgets outline a fill in its own colour, which
    // doubles a translucent fill's edge).
    s.button = s.button.all(|v| {
        v.part(ButtonPart::Surface, |s| s.rounded_full().border_color(none))
            // Disabled, any style: a grey fill under a tertiary label.
            .part_state(ButtonPart::Surface, State::Disabled, |s| {
                s.bg(pick(a, rgb(0x787880, 0.14), rgb(0x787880, 0.35)))
                    .text_color(p.tertiary_label)
            })
    });
    s.button = s
        .button
        // Primary and Danger are `.borderedProminent` and its destructive twin: the widget's own solid tint.
        // `.glass`: a capsule of regular glass under the label colour, lifted by a soft shadow.
        .variant(ButtonVariant::Outline, |v| {
            v.part(ButtonPart::Surface, |s| {
                s.bg(none)
                    .backdrop(glass(IOS, a).fallback(glass_fill))
                    .border_1()
                    .border_color(glass_rim)
                    .shadow(vec![BoxShadow {
                        color: rgb(0x000000, 0.08),
                        offset: point(px(0.), px(4.)),
                        blur_radius: px(16.),
                        spread_radius: px(0.),
                        inset: false,
                    }])
                    .text_color(p.label)
            })
        })
        // `.borderless`: the tint colour alone.
        .variant(ButtonVariant::Ghost, |v| {
            v.part(ButtonPart::Surface, |s| s.text_color(p.blue))
        });
    // The switch's track turns green when on (`systemGreen`); its knob is a white capsule, then a lens while held;
    // disabled, the whole control is at half strength.
    s.switch = s
        .switch
        .part_state(TogglePart::Indicator, State::Checked, |s| {
            s.bg(p.green).border_color(p.green)
        })
        .part_state(TogglePart::Indicator, State::Disabled, |s| s.opacity(0.5))
        .part(TogglePart::Thumb, |s| s.bg(white))
        .part_state(TogglePart::Thumb, State::Pressed, |s| {
            s.bg(none).backdrop(glass(LENS, a))
        });
    s.slider = s
        .slider
        .part(SliderPart::Track, |s| s.bg(p.slider_track))
        .part(SliderPart::Thumb, |s| {
            s.bg(white).border_0().shadow(knob_shadow())
        })
        .part_state(SliderPart::Thumb, State::Pressed, |s| {
            s.bg(none).backdrop(glass(LENS, a))
        });
    s.progress = s.progress.part(ProgressPart::Track, |s| s.bg(p.fill));
    // A capsule track (`tertiarySystemFill`) and a capsule selected segment.
    s.segmented = s
        .segmented
        .part(SegmentedPart::Track, |s| s.rounded_full().bg(p.fill3))
        .part(SegmentedPart::Thumb, |s| {
            s.rounded_full().bg(p.segment).shadow_sm()
        })
        .part(SegmentedPart::Label, |s| s.text_color(p.label));
    // `.roundedBorder`: the page colour inside a hairline, radius 6.
    s.text_field = s.text_field.part(TextFieldPart::Field, |s| {
        s.rounded(px(6.))
            .bg(p.background)
            .border_color(p.field_line)
    });
    // Alerts, menus and popovers have continuous corners; capsules (buttons, toasts) stay circular, since a continuous
    // capsule gets squarer ends.
    s.dialog = s
        .dialog
        .all(|v| {
            v.part(DialogPart::Surface, |s| {
                s.rounded(px(SHEET_RADIUS))
                    .corner_shape(CornerShape::Continuous)
            })
        })
        .variant(Presentation::Center, |v| {
            v.part(DialogPart::Surface, |s| {
                s.rounded(px(ALERT_RADIUS))
                    .corner_shape(CornerShape::Continuous)
            })
        });
    s.menu = s.menu.part(MenuPart::Surface, |s| {
        s.rounded(px(32.)).corner_shape(CornerShape::Continuous)
    });
    s.popover = s.popover.part(PopoverPart::Surface, |s| {
        s.rounded(px(32.)).corner_shape(CornerShape::Continuous)
    });
    // The floating tab bar (measured): a glass capsule with a hairline rim and a soft shadow; every item is drawn in
    // the label colour, the selected one in the tint over a capsule pill the height of the bar's inside (light: a
    // grey veil, dark: a darker one). The widgets' pill behind the icon is not drawn.
    let (pill, rim) = pick_pair(
        a,
        (rgb(0x000000, 0.08), rgb(0x000000, 0.1)),
        (rgb(0x000000, 0.6), rgb(0xFFFFFF, 0.2)),
    );
    s.tab_bar = s
        .tab_bar
        .part(TabBarPart::Root, |s| {
            s.border_1().border_color(rim).shadow(vec![BoxShadow {
                color: rgb(0x000000, 0.08),
                offset: point(px(0.), px(4.)),
                blur_radius: px(16.),
                spread_radius: px(0.),
                inset: false,
            }])
        })
        .part(TabBarPart::Item, |s| {
            s.rounded_full().py(px(0.)).text_color(p.label)
        })
        .part_state(TabBarPart::Item, State::Selected, |s| {
            s.bg(pill).text_color(p.blue)
        })
        .part(TabBarPart::Indicator, |s| s.bg(none))
        .part(TabBarPart::Label, |s| s.font_weight(FontWeight::MEDIUM));
    // The toast is a glass capsule HUD.
    s.toast = s.toast.part(ToastPart::Surface, |s| s.rounded_full());
    s
}

/// [`pick`] for a pair of colours.
fn pick_pair(a: Appearance, light: (Hsla, Hsla), dark: (Hsla, Hsla)) -> (Hsla, Hsla) {
    [light, dark][a as usize]
}

#[cfg(test)]
mod tests {
    use super::*;
    use parallax::gpui::Backdrop;
    use parallax::platform::behaviour::current_behaviour;
    use parallax::widgets::ControlSize;

    fn themes() -> [(Appearance, Theme); 2] {
        let row = current_behaviour().expect("the host target has a behaviour row");
        [Appearance::Light, Appearance::Dark].map(|a| (a, theme(a, &row)))
    }

    /// (name, text, surface, least ratio): the label 4.5 (WCAG AA); 3 for UIKit's own pairings, which are the OS's
    /// colours as measured (white on systemBlue and systemRed, the tint as text, `secondaryLabel` at 60 %).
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
                    3.,
                ),
                ("secondary label on muted", c.muted_foreground, c.muted, 3.),
                ("accent text on background", c.primary, c.background, 3.),
                ("text on primary", c.primary_foreground, c.primary, 3.),
                ("text on danger", c.danger_foreground, c.danger, 3.),
            ];
            for (name, fg, bg, least) in rows {
                let ratio = crate::test_support::ratio(fg, bg);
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
            // (variant, glass): only `.glass` (Outline) is glass; the bordered styles are solid fills.
            let buttons = [
                ("secondary", ButtonVariant::Secondary, false),
                ("primary", ButtonVariant::Primary, false),
                ("danger", ButtonVariant::Danger, false),
                ("outline", ButtonVariant::Outline, true),
                ("ghost", ButtonVariant::Ghost, false),
            ];
            for (name, variant, glass) in buttons {
                assert_eq!(
                    matches!(backdrop(variant), Some(Backdrop::Material(_))),
                    glass,
                    "{a:?} button {name}"
                );
            }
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

    /// The sizes measured on iOS 27.2 (app bar and large title: Flutter's cupertino library): (name, got, source's).
    #[test]
    fn sizes_are_the_sources_values() {
        let (_, t) = &themes()[0];
        let toggle = t.size.toggle(ControlSize::Medium);
        let rows = [
            ("switch width", toggle.switch_width, px(63.)),
            ("switch height", toggle.switch_height, px(28.)),
            ("app bar", t.size.nav.app_bar_height, px(44.)),
            ("large title", t.size.nav.large_title_height, px(52.)),
            ("alert width", t.size.dialogs.width, px(320.)),
            ("tab bar", t.size.nav.tab_bar_height, px(62.)),
            ("segmented height", t.size.nav.segmented_height, px(32.)),
            ("segmented inset", t.size.nav.segmented_inset, px(2.)),
        ];
        for (name, got, want) in rows {
            assert_eq!(got, want, "{name}");
        }
    }
}
