// Values ported from androidx/androidx compose/material3/material3 (tokens/*.kt, MotionScheme.kt) @ 76990c62. Copyright The
// Android Open Source Project. Apache-2.0, see third_party/androidx/LICENSE.

//! The Matter look: Android's newest design language (Material 3 Expressive), as theme data. Parity table
//! (drafts, section 9.1); values ported from Compose `material3` tokens (docs/presets-matter.md).

mod colors;
mod sheets;

use parallax::gpui::{FontFallbacks, FontWeight, Hsla, px};
use parallax::motion::Spring;
use parallax::platform::behaviour::Behaviour;
use parallax::platform::{Contrast, SystemColors};
use parallax::widgets::{
    Appearance, ControlSize, InkKind, LabelPlacement, Material, MenuOrigin, Theme, TypeStyle,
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
    let scheme = colors::scheme(seed, appearance, contrast);
    let mut t = Theme::neutral(appearance, behaviour);
    t.colors = colors::tokens(&scheme, appearance);
    t.shadow = parallax::widgets::ShadowTokens::elevations(t.colors.shadow);
    t.text = text();
    sizes(&mut t);
    t.radius.sm = px(4.);
    t.radius.md = px(12.);
    t.radius.lg = px(16.);
    t.material = surfaces(&scheme, &t);
    parts(&mut t);
    t.motion = motion(t.motion.clone());
    t.styles = sheets::styles(&scheme, &t.colors);
    t
}

/// Compose `TypeScaleTokens`: size, line height and weight per role. Role → M3 style: display = headline large,
/// title = title large, body = body large, body_small = body medium, label* = label large / medium / small,
/// caption = body small. Control labels keep a line of exactly their size (the control's height places them).
fn text() -> parallax::widgets::TextTokens {
    let mut t = parallax::widgets::TextTokens::NEUTRAL;
    // Roboto Flex is OFL but about 1.7 MB as a variable font: not bundled; the system font is named, with fallbacks
    // (Android ships Roboto, Pixels ship Google Sans Flex under the same sans-serif alias).
    t.font_family = Some("Roboto".into());
    t.font_fallbacks = Some(FontFallbacks::from_fonts(vec![
        "Roboto Flex".into(),
        "sans-serif".into(),
    ]));
    t.display = TypeStyle::new(32., FontWeight::NORMAL, 40. / 32.);
    t.title = TypeStyle::new(22., FontWeight::NORMAL, 28. / 22.);
    t.body = TypeStyle::new(16., FontWeight::NORMAL, 24. / 16.);
    t.body_small = TypeStyle::new(14., FontWeight::NORMAL, 20. / 14.);
    t.label_large = TypeStyle::new(16., FontWeight::MEDIUM, 1.);
    t.label = TypeStyle::new(14., FontWeight::MEDIUM, 1.);
    t.label_small = TypeStyle::new(12., FontWeight::MEDIUM, 1.);
    t.caption = TypeStyle::new(12., FontWeight::NORMAL, 16. / 12.);
    t.caption_small = TypeStyle::new(11., FontWeight::MEDIUM, 16. / 11.);
    t
}

/// Expressive button sizes (small 32 = XS, medium 40 = S, large 56 = M), switch, check, slider and navigation sizes.
fn sizes(t: &mut Theme) {
    // (size, height, padding_x, gap, icon): ButtonXSmall / Small / Medium tokens (ContainerHeight 32 / 40 / 56,
    // Leading/TrailingSpace Space150 / 200 / 300 = 12 / 16 / 24, IconLabelSpace 4 / 8 / 8, IconSize 20 / 20 / 24).
    let rows = [
        (ControlSize::Small, 32., 12., 4., 20.),
        (ControlSize::Medium, 40., 16., 8., 20.),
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
    // AlertDialog.kt DialogMinWidth 280 (max 560). Menu.kt: menu width 112 to 280, item min height 48.
    t.size.dialogs.width = px(280.);
    t.size.menu_max_width = px(280.);
    // PlainTooltipTokens MaxWidth.
    t.size.tooltip_max_width = px(320.);
    // SwitchTokens: track 52 x 32. Checkbox 18 box, mark 2 stroke. SliderTokens: track 16, handle 44 high.
    // measure: the check mark's size (CheckboxTokens has the 18 box and 18 icon only) and the switch thumb's inset (parts.switch_thumb sizes the thumb).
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
    nav.large_title_height = px(152.);
    // NavigationBarTokens ContainerHeight 64 (TallContainerHeight is 80).
    nav.tab_bar_height = px(64.);
    nav.rail_width = px(80.);
    // NavigationBarVerticalItemTokens ActiveIndicator 56 x 32; OutlinedSegmentedButtonTokens ContainerHeight 40.
    // measure: the bar item's own pill width (64 in the parity table) and the badge size.
    nav.item_indicator_width = px(56.);
    nav.item_indicator_height = px(32.);
    nav.badge_size = px(16.);
    nav.tab_height = px(48.);
    nav.tab_indicator_thickness = px(3.);
    nav.segmented_height = px(40.);
    nav.segmented_inset = px(0.);
}

/// Solid surfaces by role (M3 draws no glass): menus and popovers on surface container, sheets one step lower,
/// tooltips and toasts on the inverse surface.
fn surfaces(
    scheme: &material_colors::scheme::Scheme,
    t: &Theme,
) -> parallax::widgets::MaterialTokens {
    let mut m = parallax::widgets::MaterialTokens::solid(&t.colors);
    let solid = |c: material_colors::color::Rgb| Material::Solid(colors::hsla(c));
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
    // measure: the pressed corner radius per button size (Expressive: round -> square).
    p.press_morph.radius = Some(px(12.));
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
    p.field.label = LabelPlacement::Floating;
    p.field.notch = true;
    p.menu_open.origin = MenuOrigin::Anchor;
    // measure: menu start scale (Compose DropdownMenu opens from 0.8).
    p.menu_open.start_scale = 0.8;
    // Focus indicator: 3 wide, 2 off the control.
    p.ring.width = Some(px(3.));
    p.ring.offset = px(2.);
}

/// Compose `MotionScheme.expressive()` (StandardMotionTokens / ExpressiveMotionTokens: damping ratio, stiffness):
/// spatial fast 0.6 / 800, default 0.8 / 380, slow 0.8 / 200; effects fast 1 / 3800, default 1 / 1600, slow 1 / 800.
fn motion(mut m: parallax::widgets::MotionTokens) -> parallax::widgets::MotionTokens {
    let spatial_fast = Spring::from_ratio_stiffness(0.6, 800.);
    let spatial = Spring::from_ratio_stiffness(0.8, 380.);
    let effects_fast = Spring::from_ratio_stiffness(1., 3800.);
    let effects = Spring::from_ratio_stiffness(1., 1600.);
    m.open = spatial.into();
    m.close = effects_fast.into();
    m.sheet = spatial.into();
    m.hover = effects_fast.into();
    m.toggle = spatial_fast.into();
    m.indicator = spatial.into();
    m.bar = effects.into();
    m.swipe = spatial.into();
    m.refresh_snap = effects.into();
    m.refresh_dismiss = effects_fast.into();
    m
}

#[cfg(test)]
mod tests;
