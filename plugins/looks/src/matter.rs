// Values ported from androidx/androidx compose/material3/material3 (tokens/*.kt, MotionScheme.kt) @ 76990c62. Copyright The
// Android Open Source Project. Apache-2.0, see third_party/androidx/LICENSE.

//! The Matter look: Android's newest design language (Material 3 Expressive), as theme data. Parity table
//! (drafts, section 9.1); values ported from Compose `material3` tokens (docs/looks-matter.md).

mod baseline;
mod colors;
mod sheets;

use parallax::gpui::{FontWeight, Hsla, px};
use parallax::motion::Spring;
use parallax::platform::behaviour::Behaviour;
use parallax::platform::{Contrast, SystemColors};
use parallax::widgets::{
    Appearance, ControlSize, InkKind, LabelPlacement, Material, MenuOpen, TextTokens, Theme,
};

/// The look's theme in `appearance`: the baseline seed, standard contrast.
pub(crate) fn theme(appearance: Appearance, behaviour: &Behaviour) -> Theme {
    build(appearance, behaviour, None, Contrast::Standard)
}

/// Dynamic colour: the scheme is seeded from the OS accent (`system_accent1` on Android 12+) at the OS contrast.
pub(crate) fn theme_dynamic(
    appearance: Appearance,
    behaviour: &Behaviour,
    system: &SystemColors,
) -> Theme {
    build(appearance, behaviour, Some(system.accent), system.contrast)
}

fn build(
    appearance: Appearance,
    behaviour: &Behaviour,
    accent: Option<Hsla>,
    contrast: Contrast,
) -> Theme {
    let seed = accent.map_or(
        material_colors::color::Rgb::from_u32(colors::BASELINE_SEED),
        colors::seed_of,
    );
    // No OS accent at standard contrast: Compose's own baseline table (what `lightColorScheme()` draws). An accent or
    // high contrast: a scheme generated from the seed, as Android 12+ does from the wallpaper.
    let scheme = match (accent, contrast) {
        (None, Contrast::Standard) => baseline::baseline(appearance),
        (Some(_), _) | (None, Contrast::More) => colors::scheme(seed, appearance, contrast),
    };
    let mut t = crate::derived::start(Theme::neutral_sized(
        appearance,
        behaviour,
        &parallax::widgets::Sizing::design(behaviour),
    ));
    t.colors = colors::tokens(&scheme, appearance);
    t.shadow = parallax::widgets::ShadowTokens::elevations(t.colors.shadow);
    t.text = TextTokens::with_ramp("Roboto", &FONT_FALLBACKS, TYPE_RAMP);
    sizes(&mut t);
    t.radius.sm = px(4.);
    t.radius.md = px(12.);
    t.radius.lg = px(16.);
    t.material = surfaces(&scheme, &t);
    parts(&mut t);
    t.motion = motion(t.motion.clone());
    t.styles = sheets::styles(&scheme, &t.colors);
    t.styles = sheets::expressive(crate::derived::rows(t.styles, &t.colors, t.radius.md));
    t
}

/// Compose `TypeScaleTokens`: size, line height and weight per role. Role → M3 style: display = headline large,
/// title = title large, body = body large, body_small = body medium, label* = label large / medium / small,
/// caption = body small. Control labels keep a line of exactly their size (the control's height places them).
const TYPE_RAMP: [(f32, FontWeight, f32); 9] = [
    (32., FontWeight::NORMAL, 40. / 32.), // display
    (22., FontWeight::NORMAL, 28. / 22.), // title
    (16., FontWeight::NORMAL, 24. / 16.), // body
    (14., FontWeight::NORMAL, 20. / 14.), // body_small
    (16., FontWeight::MEDIUM, 1.),        // label_large
    (14., FontWeight::MEDIUM, 1.),        // label
    (12., FontWeight::MEDIUM, 1.),        // label_small
    (12., FontWeight::NORMAL, 16. / 12.), // caption
    (11., FontWeight::MEDIUM, 16. / 11.), // caption_small
];

// Roboto Flex is OFL but about 1.7 MB as a variable font: not bundled; the system font is named, with fallbacks
// (Android ships Roboto, Pixels ship Google Sans Flex under the same sans-serif alias).
const FONT_FALLBACKS: [&str; 2] = ["Roboto Flex", "sans-serif"];

/// Expressive button sizes (small 32 = XS, medium 40 = S, large 56 = M), switch, check, slider and navigation sizes.
fn sizes(t: &mut Theme) {
    // (size, height, padding_x, gap, icon): ButtonXSmall / Small / Medium tokens (ContainerHeight 32 / 40 / 56,
    // Leading/TrailingSpace Space150 / 200 / 300 = 12 / 16 / 24, IconLabelSpace 4 / 8 / 8). Icons 18 for small and
    // medium (ButtonDefaults.IconSize, what the default `Button` draws; ButtonSmallTokens says 20), 24 for large
    // (ButtonMediumTokens.IconSize).
    // Medium's padding is measured: Compose's default `Button` (ButtonDefaults.ContentPadding) is 24 a side (a 97 dp
    // "Primary"); Small's is the chips' 16 (AssistChip 72 dp for "Assist", the label 40).
    let rows = [
        (ControlSize::Small, 32., 16., 8., 18.),
        (ControlSize::Medium, 40., 24., 8., 18.),
        (ControlSize::Large, 56., 24., 8., 24.),
    ];
    for (size, height, padding_x, gap, icon) in rows {
        let row = &mut t.size.controls[size as usize];
        row.height = px(height);
        row.padding_x = px(padding_x);
        row.gap = px(gap);
        row.icon_size = px(icon);
    }
    t.size.border_width = px(1.);
    t.size.focus_ring_width = px(3.);
    t.size.overlay_padding = px(8.);
    // AlertDialog.kt DialogMinWidth 280 (max 560); measured: the platform dialog window Compose's AlertDialog sits in
    // is 320 wide on a 411 dp phone. Menu.kt: menu width 112 to 280, item min height 48.
    t.size.dialogs.width = px(320.);
    t.size.menu_max_width = px(280.);
    // PlainTooltipTokens MaxWidth.
    t.size.tooltip_max_width = px(320.);
    // SwitchTokens: track 52 x 32. Checkbox 18 box, mark 2 stroke. SliderTokens: track 16, handle 44 high.
    // Measured: the tick draws 14 x 10 (a 12 box with its 2 stroke); the selected handle is 24, 4 in from the
    // track's end (`parts.switch_thumb` sizes it).
    for toggle in &mut t.size.toggles {
        toggle.indicator = px(18.);
        toggle.mark = px(12.);
        toggle.mark_stroke = px(2.);
        toggle.switch_width = px(52.);
        toggle.switch_height = px(32.);
        toggle.switch_inset = px(4.);
        toggle.slider_track = px(16.);
        toggle.slider_thumb = px(44.);
    }
    let nav = &mut t.size.nav;
    // AppBarSmall / Large tokens ContainerHeight 64 / 152 (medium is 112).
    nav.app_bar_height = px(64.);
    nav.title_inset = None;
    nav.large_title_height = px(152.);
    // Measured: Compose's `NavigationBar` is 80 high (NavigationBarTokens.TallContainerHeight; the 64 one is the
    // Expressive `ShortNavigationBar`).
    nav.tab_bar_height = px(80.);
    nav.rail_width = px(80.);
    // NavigationBarVerticalItemTokens ActiveIndicator 56 x 32; OutlinedSegmentedButtonTokens ContainerHeight 40.
    // BadgeTokens LargeSize 16 (measured: the count badge is 16 x 16, the dot 6).
    nav.item_indicator_width = px(56.);
    nav.item_indicator_height = px(32.);
    nav.badge_size = px(16.);
    nav.tab_height = px(48.);
    nav.tab_indicator_thickness = px(3.);
    nav.segmented_height = px(40.);
    nav.segmented_inset = px(0.);
    // Measured: `ListItem` rows are 56 / 72 / 104 high for one, two and three lines (16 a side, 16 to the leading
    // icon). Compose centres the text in a minimum per line count; with one minimum, 11 above and below gives all three
    // within 1 over our text column.
    t.lists.row_min_height = px(56.);
    t.lists.row_padding_x = px(16.);
    t.lists.row_padding_y = px(11.);
    t.lists.row_gap = px(16.);
    // CircularProgressIndicatorTokens Size 40, ActiveThickness 4 (measured 40 x 40).
    t.feedback.spinner.size = px(40.);
    t.feedback.spinner.stroke = px(4.);
}

/// Solid surfaces by role (M3 draws no glass): menus and popovers on surface container, sheets one step lower,
/// tooltips and toasts on the inverse surface.
fn surfaces(
    scheme: &material_colors::scheme::Scheme,
    t: &Theme,
) -> parallax::widgets::MaterialTokens {
    let mut m = parallax::widgets::MaterialTokens::solid(&t.colors);
    let solid = |c: material_colors::color::Rgb| Material::Solid(colors::hsla(c));
    m.control = Material::Solid(t.colors.background);
    m.sheet = solid(scheme.surface_container_low);
    m.tooltip = solid(scheme.inverse_surface);
    m.toast = solid(scheme.inverse_surface);
    m.sidebar = solid(scheme.surface_container);
    m
}

/// S6's part tokens: ripple and state layers (hover .08, focus .10, press .10), press morph, switch thumb sizes and
/// icon, check draw-in, track gap and stops, floating label with notch, menus opening from their anchor.
fn parts(t: &mut Theme) {
    let p = &mut t.parts;
    p.ink.kind = InkKind::Ripple;
    p.ink.state_layer.hover = 0.08;
    p.ink.state_layer.focus = 0.10;
    p.ink.state_layer.press = 0.10;
    // Measured: a stock `Button` keeps its Full corner while held (the Expressive morph is opt-in,
    // `ButtonDefaults.shapes()`), so nothing morphs.
    p.press_morph.radius = None;
    // SwitchTokens: a round thumb 16 off, 24 on, 28 pressed.
    let round = |d| Some(parallax::gpui::size(px(d), px(d)));
    p.switch_thumb.off = round(16.);
    p.switch_thumb.on = round(24.);
    p.switch_thumb.pressed = round(28.);
    p.switch_thumb.icon = true;
    p.check.draw_in = true;
    // SliderTokens: stop indicator 4, handle padding Space75 = 6, handle 4 wide (44 high: `slider_thumb`).
    // LinearProgressIndicatorTokens TrackActiveSpace is Space50 = 4.
    p.track.gap = px(6.);
    p.track.progress_gap = px(4.);
    p.track.thumb_width = Some(px(4.));
    p.track.stop_size = px(4.);
    p.track.value_label = true;
    p.field.label = LabelPlacement::Floating { notch: true };
    // Menu.kt @ 5086ec67: `ClosedScaleTarget` 0.8 about the anchor, scale FastSpatial, alpha FastEffects.
    p.menu_open = MenuOpen::FromAnchor { start_scale: 0.8 };
    // Focus indicator: 3 wide, 2 off the control.
    p.ring.visible = true;
    p.ring.width = Some(px(3.));
    p.ring.offset = px(2.);
}

/// Compose `MotionScheme.expressive()` (StandardMotionTokens / ExpressiveMotionTokens: damping ratio, stiffness):
/// spatial fast 0.6 / 800, default 0.8 / 380, slow 0.8 / 200; effects fast 1 / 3800, default 1 / 1600, slow 1 / 800.
fn motion(mut m: parallax::widgets::MotionTokens) -> parallax::widgets::MotionTokens {
    let spatial = Spring::from_ratio_stiffness(0.8, 380.);
    let effects_fast = Spring::from_ratio_stiffness(1., 3800.);
    let effects = Spring::from_ratio_stiffness(1., 1600.);
    m.open = spatial.into();
    m.close = effects_fast.into();
    // Measured: ModalBottomSheet rising, half way 50 ms, 90 % at 123 ms, no overshoot (ratio 1, 1170).
    m.sheet = Spring::from_ratio_stiffness(1., 1170.).into();
    m.sheet_close = m.close.clone();
    m.hover = effects_fast.into();
    // Measured: the Switch handle crossing, half way 51 ms, 90 % at 101 ms, no overshoot (ratio 1, 2000).
    m.toggle = Spring::from_ratio_stiffness(1., 2000.).into();
    m.indicator = spatial.into();
    // FastSpatial (ExpressiveMotionTokens.SpringFastSpatialDamping 0.6 / Stiffness 800): ButtonGroup's press and the
    // floating toolbar's collapse use it (ButtonGroup.kt, FloatingToolbar.kt: MotionSchemeKeyTokens.FastSpatial).
    m.fast_spatial = Spring::from_ratio_stiffness(0.6, 800.).into();
    m.bar = effects.into();
    m.swipe = spatial.into();
    m.refresh_snap = effects.into();
    m.refresh_dismiss = effects_fast.into();
    m
}

#[cfg(test)]
mod tests;
