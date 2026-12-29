// Values ported from microsoft/microsoft-ui-xaml controls/dev/CommonStyles/*_themeresources.xaml and
// controls/dev/Materials/Acrylic/AcrylicBrush_themeresources.xaml @ d953343 (Copyright (c) Microsoft Corporation, MIT,
// see third_party/winui/LICENSE); the type ramp, durations and slider parts from bdlukaa/fluent_ui
// lib/src/styles/{typography,theme}.dart @ 56d6245 (BSD-3-Clause, see third_party/fluent_ui/LICENSE).
//
// Dropped: XAML brushes and visual-state storyboards (a sheet row per state replaces them), the template trees, the
// perf2026 dictionaries, every control the widgets do not have (NavigationView, TeachingTip, InfoBar's action area).

//! The Doors11 look (Windows 11): colours, type ramp, metrics, acrylic materials and one theme sheet per widget, as
//! data over parallax-widgets. See docs/looks-doors11.md and the look's parity table (section 9.4).

mod palette;
mod sheets;

use std::time::Duration;

use parallax::gpui::{BackdropMaterial, FontFallbacks};
use parallax::gpui::{
    Background, Hsla, Rgba, SharedString, black, linear_color_stop, linear_gradient, px,
};
use parallax::motion::curves::Cubic;
use parallax::motion::{Timing, Transition};
use parallax::platform::behaviour::Behaviour;
use parallax::platform::{Contrast, SystemColors};
use parallax::widgets::{
    Appearance, BorderSide, ColorTokens, ControlSize, FeedbackTokens, ListTokens, Material,
    MenuOpen, Sides, Theme, TypeStyle,
};

use crate::colour::argb;
use palette::{DARK, HighContrast, LIGHT, Palette, more_contrast};

/// The accent the look uses when the OS gives none: Windows 11's default blue, `SystemAccentColor` `#0078D4`.
const DEFAULT_ACCENT: u32 = 0xFF0078D4;

/// The accent shades the look reads. Windows derives its ramp (`SystemAccentColorLight1..3`, `Dark1..3`) from the
/// user's accent; this keeps the default blue's lightness steps.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Accent {
    base: Hsla,
    light2: Hsla,
    light3: Hsla,
    dark1: Hsla,
    dark2: Hsla,
}

/// Lightness steps of the default ramp from its base (`#4CC2FF`, `#99EBFF`, `#005A9E`, `#003E92` against `#0078D4`).
/// measure: no file holds the ramp (Windows gives it through `UISettings`, `SystemAccentColor*` are not defined in
/// microsoft-ui-xaml), so the steps are Windows 11's default blue's, and the hue shifts are not modelled.
const LIGHT2_STEP: f32 = 0.233;
const LIGHT3_STEP: f32 = 0.384;
const DARK1_STEP: f32 = -0.106;
const DARK2_STEP: f32 = -0.13;

impl Accent {
    /// The ramp of `base`.
    pub(crate) fn new(base: Hsla) -> Self {
        let shade = |step: f32| Hsla {
            l: (base.l + step).clamp(0., 1.),
            ..base
        };
        Self {
            base,
            light2: shade(LIGHT2_STEP),
            light3: shade(LIGHT3_STEP),
            dark1: shade(DARK1_STEP),
            dark2: shade(DARK2_STEP),
        }
    }

    /// The OS's own ramp for the default accent, the oracle of [`Accent::new`]'s steps (a test row).
    #[cfg(test)]
    fn default_ramp() -> [Hsla; 5] {
        [0xFF0078D4, 0xFF4CC2FF, 0xFF99EBFF, 0xFF005A9E, 0xFF003E92].map(argb)
    }

    /// The same colour for every shade (high contrast).
    fn flat(self) -> Self {
        Self {
            light2: self.base,
            light3: self.base,
            dark1: self.base,
            dark2: self.base,
            ..self
        }
    }

    /// `AccentFillColorDefault`: `Dark1` on light, `Light2` on dark.
    fn fill(&self, appearance: Appearance) -> Hsla {
        match appearance {
            Appearance::Light => self.dark1,
            Appearance::Dark => self.light2,
        }
    }
}

/// The look's theme in `appearance`, with the default accent and standard contrast. [`theme_dynamic`] takes the OS's.
pub(crate) fn theme(appearance: Appearance, behaviour: &Behaviour) -> Theme {
    build(
        appearance,
        behaviour,
        Accent::new(argb(DEFAULT_ACCENT)),
        None,
    )
}

/// The look's theme from the OS's live colours: the accent, and under "more contrast" the five system colours the
/// `HighContrast` dictionary is made of (Window = `background`, WindowText and ButtonText = `label`, GrayText =
/// `secondary_label`, ButtonFace = `secondary_background`). The accent ramp is derived from the one accent
/// ([`Accent::new`]): `SystemColors` has no `AccentLight1..3` / `AccentDark1..3`. Windows draws them from `UISettings`.
pub(crate) fn theme_dynamic(
    appearance: Appearance,
    behaviour: &Behaviour,
    system: &SystemColors,
) -> Theme {
    let high_contrast = (system.contrast == Contrast::More).then(|| HighContrast {
        window: to_argb(system.background),
        window_text: to_argb(system.label),
        gray_text: to_argb(system.secondary_label),
        button_face: to_argb(system.secondary_background),
        button_text: to_argb(system.label),
    });
    let accent = match high_contrast {
        // `AccentFillColorDefault` is `SystemColorWindowColor` there: every shade is the window colour.
        Some(h) => Accent::new(argb(h.window)).flat(),
        None => Accent::new(system.accent),
    };
    build(appearance, behaviour, accent, high_contrast)
}

/// An opaque or translucent colour as `0xAARRGGBB`.
fn to_argb(color: Hsla) -> u32 {
    u32::from(Rgba::from(color)).rotate_right(8)
}

fn build(
    appearance: Appearance,
    behaviour: &Behaviour,
    accent: Accent,
    high_contrast: Option<HighContrast>,
) -> Theme {
    // The variants are the array's indices, in order.
    let p = match high_contrast {
        Some(h) => more_contrast(h),
        None => [LIGHT, DARK][appearance as usize],
    };
    // measure: no file maps a critical fill's text in high contrast (both brushes are WindowText); Window is legible.
    let on_danger = match high_contrast {
        Some(_) => argb(p.solid_background_fill_base),
        None => argb(p.text_on_accent_fill_primary),
    };
    let mut theme = crate::derived::start(Theme::neutral_sized(
        appearance,
        behaviour,
        &parallax::widgets::Sizing::design(behaviour),
    ));
    theme.colors = colors(appearance, &p, &accent, on_danger);
    set_text(&mut theme);
    set_sizes(&mut theme);
    set_radii(&mut theme);
    set_parts(&mut theme);
    theme.motion.hover = Timing::new(FASTER, Cubic::new(0., 0., 1., 1.)).into();
    theme.motion.toggle = fast_out_slow_in(FAST);
    theme.motion.open = fast_out_slow_in(FAST);
    theme.motion.close = Timing::new(FASTER, Cubic::new(0., 0., 1., 1.)).into();
    theme.motion.sheet_close = theme.motion.close.clone();
    theme.motion.indicator = fast_out_slow_in(NORMAL);
    theme.motion.bar = fast_out_slow_in(FAST);
    theme.shadow = parallax::widgets::ShadowTokens::elevations(theme.colors.shadow);
    theme.material = materials(appearance, &p, &theme.colors);
    theme.lists = ListTokens::neutral(behaviour.target);
    theme.feedback = feedback(appearance, &p, &theme.colors);
    theme.styles = sheets::sheets(appearance, &p, &accent, on_danger);
    theme.styles = crate::derived::rows(theme.styles, &theme.colors, theme.radius.md);
    theme
}

/// `ControlFasterAnimationDuration`, `ControlFastAnimationDuration`, `ControlNormalAnimationDuration`.
const FASTER: Duration = Duration::from_millis(83);
const FAST: Duration = Duration::from_millis(167);
const NORMAL: Duration = Duration::from_millis(250);

/// `ControlFastOutSlowInKeySpline` `0,0,0,1`.
fn fast_out_slow_in(duration: Duration) -> Transition {
    Timing::new(duration, Cubic::new(0., 0., 0., 1.)).into()
}

fn colors(appearance: Appearance, p: &Palette, accent: &Accent, on_danger: Hsla) -> ColorTokens {
    let on = |a: Hsla, alpha: f32| Hsla { a: alpha, ..a };
    let fill = accent.fill(appearance);
    let critical = argb(p.system_fill_critical);
    let mut c = match appearance {
        Appearance::Light => ColorTokens::NEUTRAL_LIGHT,
        Appearance::Dark => ColorTokens::NEUTRAL_DARK,
    };
    // Role → resource. Solid backgrounds stand in for the Mica and layer brushes (Mica is the OS backdrop, see
    // `on_mica`): the window is `SolidBackgroundFillColorBase`, content on it `...Tertiary`.
    c.background = argb(p.solid_background_fill_base);
    c.foreground = argb(p.text_fill_primary);
    c.surface = argb(p.solid_background_fill_tertiary);
    c.surface_foreground = argb(p.text_fill_primary);
    c.primary = fill;
    c.primary_foreground = argb(p.text_on_accent_fill_primary);
    // `AccentFillColorSecondary` / `Tertiary` are the accent at opacity 0.9 / 0.8.
    c.primary_hover = on(fill, 0.9);
    c.primary_active = on(fill, 0.8);
    c.secondary = argb(p.control_fill_default);
    c.secondary_foreground = argb(p.text_fill_primary);
    c.secondary_hover = argb(p.control_fill_secondary);
    c.secondary_active = argb(p.control_fill_tertiary);
    c.muted = argb(p.subtle_fill_secondary);
    c.muted_foreground = argb(p.text_fill_secondary);
    c.accent = argb(p.subtle_fill_secondary);
    c.accent_foreground = argb(p.text_fill_primary);
    c.danger = critical;
    c.danger_foreground = on_danger;
    c.danger_hover = on(critical, 0.9);
    c.danger_active = on(critical, 0.8);
    c.border = argb(p.control_stroke_default);
    c.input = argb(p.control_strong_stroke_default);
    c.ring = argb(p.focus_stroke_outer);
    c.overlay = argb(p.smoke_fill_default);
    // measure: text selection is `AccentFillColorSelectedTextBackground` (opaque accent) with white text; widgets
    // keep the text colour, so the accent is translucent.
    c.selection = on(accent.base, 0.4);
    // measure: the flyout shadow (`ThemeShadow`: blur 32, y 8) is a rendered effect, not a resource.
    c.shadow = on(
        black(),
        if appearance == Appearance::Light {
            0.14
        } else {
            0.28
        },
    );
    c
}

/// The type ramp: `controls/dev/CommonStyles/TextBlock_themeresources.xaml` sizes with fluent_ui's line heights
/// (`typography.dart`: size / line height in px), roles by the nearest neutral role. The family is named, never
/// bundled (Segoe UI Variable is not redistributable): the fallbacks are the Windows 10 face, then the open fonts
/// the widgets' other targets have.
fn set_text(theme: &mut Theme) {
    let t = &mut theme.text;
    t.font_family = Some(SharedString::from("Segoe UI Variable"));
    t.font_fallbacks = Some(FontFallbacks::from_fonts(
        ["Segoe UI", "Selawik", "Noto Sans", "sans-serif"]
            .map(String::from)
            .to_vec(),
    ));
    let semibold = parallax::gpui::FontWeight::SEMIBOLD;
    let normal = parallax::gpui::FontWeight::NORMAL;
    // (role, size, line height px, weight): TitleLarge 40/52, Subtitle 20/28, Body 14/20, Caption 12/16.
    t.display = TypeStyle::new(40., semibold, 52. / 40.);
    t.title = TypeStyle::new(20., semibold, 28. / 20.);
    t.body = TypeStyle::new(14., normal, 20. / 14.);
    t.body_small = TypeStyle::new(12., normal, 16. / 12.);
    // Control labels are Body (14) at every size; a line exactly the size, as the neutral ramp has.
    t.label_large = TypeStyle::new(14., normal, 1.);
    t.label = TypeStyle::new(14., normal, 1.);
    t.label_small = TypeStyle::new(12., normal, 1.);
    t.caption = TypeStyle::new(12., normal, 16. / 12.);
    // measure: WinUI has no style below Caption (12); the neutral ramp's 11 becomes 12.
    t.caption_small = TypeStyle::new(12., normal, 1.);
}

/// Control metrics by [`ControlSize`], as (height, padding_x, gap, icon): `Button`'s min height 32 and padding 11
/// (`ButtonPadding` `11,5,11,6`), glyphs 16. Small and large rows are measured, not in the resources.
const CONTROLS: [(ControlSize, f32, f32, f32, f32); 3] = [
    // measure: Small has no resource; WinUI's compact controls are 24.
    (ControlSize::Small, 24., 8., 6., 12.),
    (ControlSize::Medium, 32., 11., 8., 16.),
    // `ListViewItemMinHeight` 40: the touch height.
    (ControlSize::Large, 40., 11., 8., 20.),
];

/// Toggles by [`ControlSize`], as (indicator, mark, mark stroke, switch w, switch h, inset, track, thumb). The medium
/// row is `CheckBoxSize` 20, `CheckBoxGlyphSize` 12, `ToggleSwitch`'s template (`OuterBorder` 40 × 20, a 12 px knob
/// centred in a 20 px cell, so a 4 px inset), `SliderTrackThemeHeight` 4 and the 20 px thumb (`SliderThumbCornerRadius` 10). measure: small and large
/// (scaled from medium).
const TOGGLES: [(ControlSize, [f32; 8]); 3] = [
    (ControlSize::Small, [16., 10., 1.25, 32., 16., 3., 4., 16.]),
    (ControlSize::Medium, [20., 12., 1.5, 40., 20., 4., 4., 20.]),
    (ControlSize::Large, [24., 14., 1.75, 48., 24., 5., 4., 24.]),
];

fn set_sizes(theme: &mut Theme) {
    for (size, height, padding_x, gap, icon) in CONTROLS {
        let m = &mut theme.size.controls[size as usize];
        m.height = px(height);
        m.padding_x = px(padding_x);
        m.gap = px(gap);
        m.icon_size = px(icon);
    }
    for (size, [indicator, mark, stroke, sw, sh, inset, track, thumb]) in TOGGLES {
        let m = &mut theme.size.toggles[size as usize];
        m.indicator = px(indicator);
        m.mark = px(mark);
        m.mark_stroke = px(stroke);
        m.switch_width = px(sw);
        m.switch_height = px(sh);
        m.switch_inset = px(inset);
        m.slider_track = px(track);
        m.slider_thumb = px(thumb);
    }
    let s = &mut theme.size;
    s.border_width = px(1.);
    // `FocusStrokeThickness`-style ring: 2 px outer stroke.
    s.focus_ring_width = px(2.);
    // `ContentDialogMaxWidth` 548; sheets are not a Windows form: the dialog's width stands.
    s.dialogs.width = px(548.);
    // `ToolTipMaxWidth` 320; menus and flyouts size to content.
    s.tooltip_max_width = px(320.);
    // measure: navigation sizes are NavigationView's (compact pane 48, item 40, indicator 3 × 16) and TabView's (32).
    let n = &mut s.nav;
    n.app_bar_height = px(48.);
    n.title_inset = None;
    n.tab_bar_height = px(48.);
    n.rail_width = px(48.);
    n.icon_size = px(16.);
    n.item_indicator_width = px(3.);
    n.item_indicator_height = px(16.);
    n.badge_size = px(16.);
    n.tab_height = px(32.);
    n.tab_indicator_thickness = px(3.);
    n.segmented_height = px(32.);
    n.segmented_inset = px(2.);
}

/// `ControlCornerRadius` 4, `OverlayCornerRadius` 8, `SliderTrackCornerRadius` 2.
fn set_radii(theme: &mut Theme) {
    let r = &mut theme.radius;
    r.sm = px(2.);
    r.md = px(4.);
    r.lg = px(8.);
}

/// The parts the look adds to the widgets (parity rows G5–G9, G21, G23–G28).
fn set_parts(theme: &mut Theme) {
    let p = &mut theme.parts;
    // G5: ToggleSwitch's template: knob 12, 14 pointer-over, 17 x 14 pressed (a stretch; measure: the 17 width).
    let knob = |width, height| Some(parallax::gpui::size(px(width), px(height)));
    p.switch_thumb.off = knob(12., 12.);
    p.switch_thumb.on = knob(12., 12.);
    p.switch_thumb.pressed = knob(17., 14.);
    p.switch_thumb.hover = knob(14., 14.);
    // G7 and G25: a 1 px progress track under a 3 px indicator; the slider thumb carries a 12 px accent dot.
    p.track.indicator_thickness = Some(px(3.));
    p.track.inner_thumb = Some(px(12.));
    // G9: menus slide from the anchor. measure: the start scale.
    p.menu_open = MenuOpen::FromAnchor { start_scale: 0.96 };
    // G21: the focus visual is an outer ring off the border. measure: `FocusVisualMargin` differs per control.
    p.ring.visible = true;
    p.ring.width = Some(px(2.));
    p.ring.offset = px(2.);
    // G27: `ComboBoxItemPillWidth` 3 x `ComboBoxItemPillHeight` 16 beside the selected row.
    p.pill.enabled = true;
    // G28: `ScrollBarSize` 12 arrows when the bar expands.
    p.scrollbar_arrows.size = px(12.);
}

/// The in-app acrylic rows `(tint, tint opacity, luminosity opacity, fallback)`, Light then Dark,, from
/// `AcrylicBrush_themeresources.xaml` (`AcrylicInAppFillColorDefault`). The blur radius is `AcrylicBrush`'s 30
/// ([material-directx.md](../../../docs/material-directx.md#acrylic-as-a-parameter-row)).
const ACRYLIC: [(u32, f32, f32, u32); 2] = [
    (0xFFFCFCFC, 0.0, 0.85, 0xFFF9F9F9),
    (0xFF2C2C2C, 0.15, 0.96, 0xFF2C2C2C),
];

fn acrylic(appearance: Appearance) -> Material {
    // The variants are the array's indices, in order.
    let (tint, opacity, luminosity, fallback) = ACRYLIC[appearance as usize];
    Material::Backdrop(
        BackdropMaterial::frosted(30.)
            .luminosity(luminosity)
            .milk(opacity)
            .tint(argb(tint))
            .fallback(argb(fallback)),
    )
}

/// Surface role → material. Menus, tooltips and popovers are acrylic (flyouts); the window, bars and sheets are
/// solid, and `on_mica` makes the bars the OS's Mica.
fn materials(
    appearance: Appearance,
    p: &Palette,
    colors: &ColorTokens,
) -> parallax::widgets::MaterialTokens {
    let mut m = parallax::widgets::MaterialTokens::solid(colors);
    m.surface = Material::Solid(colors.surface);
    m.control = Material::Solid(colors.background);
    m.scrim = Material::Solid(argb(p.smoke_fill_default));
    m.menu = acrylic(appearance);
    m.popover = acrylic(appearance);
    m.tooltip = acrylic(appearance);
    m.sheet = Material::Solid(argb(p.solid_background_fill_secondary));
    m.toast = Material::Solid(argb(p.solid_background_fill_quaternary));
    m
}

fn feedback(appearance: Appearance, p: &Palette, colors: &ColorTokens) -> FeedbackTokens {
    let mut f = crate::derived::feedback(FeedbackTokens::neutral(appearance, colors));
    // `InfoBar` severity: the `SystemFillColor*Background` fills under the primary text colour.
    for (status, fill) in [
        (&mut f.status.success, p.system_fill_success_background),
        (&mut f.status.warning, p.system_fill_caution_background),
        (&mut f.status.danger, p.system_fill_critical_background),
    ] {
        status.fill = argb(fill);
        status.foreground = argb(p.text_fill_primary);
    }
    // G7: `ProgressBar`'s track is 1 px under its 3 px indicator.
    f.progress.height = px(1.);
    f
}

/// What the OS window behind the app is made of. Mica is the OS's own backdrop: the app asks the window for it
/// (`WindowBackgroundAppearance::MicaBackdrop` / `MicaAltBackdrop`) and calls [`on_mica`] so the bars let it show.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum Mica {
    /// `WindowBackgroundAppearance::MicaBackdrop`: the window and its content layer.
    Base,
    /// `WindowBackgroundAppearance::MicaAltBackdrop`: the tabbed title bar variant.
    Alt,
}

/// Mica kind, then appearance → the translucent layer colour over it (`LayerFillColorDefault`, `LayerOnMicaBaseAltFillColorDefault`).
const MICA_LAYERS: [[u32; 2]; 2] = [
    // Base: light, dark.
    [0x80FFFFFF, 0x4C3A3A3A],
    // Alt: light, dark.
    [0xB3FFFFFF, 0x733A3A3A],
];

/// `theme` for an app whose window has the OS Mica backdrop: the bars and the sidebar are the translucent layer
/// colour over it instead of the solid window colour. The app sets the window's backdrop itself.
pub fn on_mica(mut theme: Theme, mica: Mica) -> Theme {
    // The variants are the arrays' indices, in order.
    let layer = MICA_LAYERS[mica as usize][theme.appearance as usize];
    theme.material.bar = Material::Solid(argb(layer));
    theme.material.sidebar = Material::Solid(argb(layer));
    theme
}

/// `ControlElevationBorderBrush` (G24): the 1 px gradient border of a button, for `parallax::widgets::Stroke`.
/// Standard controls are lighter at the top; `accent` controls (`AccentControlElevationBorderBrush`) are darker there.
/// // measure: the brush spans the first 3 px of the control's height; a gradient over the whole border approximates it.
pub fn elevation_border(appearance: Appearance, accent: bool) -> Background {
    let p = [LIGHT, DARK][appearance as usize];
    let (top, bottom) = match accent {
        false => (p.control_stroke_secondary, p.control_stroke_default),
        true => (
            p.control_stroke_on_accent_secondary,
            p.control_stroke_on_accent_default,
        ),
    };
    // WinUI's light brush runs secondary → default downwards; the dark dictionary mirrors it.
    let (from, to) = match (appearance, accent) {
        (Appearance::Dark, false) => (bottom, top),
        _ => (top, bottom),
    };
    // GPUI's angle 180 is top to bottom.
    linear_gradient(
        180.,
        linear_color_stop(argb(from), 0.33),
        linear_color_stop(argb(to), 1.),
    )
}

/// The text box's borders (G26) for `parallax::widgets::SideBorders`: 1 px sides, and a bottom line that is the strong
/// stroke at rest and a 2 px accent line while focused (`TextControlElevationBorderFocusedBrush`).
pub fn text_field_sides(appearance: Appearance, accent: Hsla, focused: bool) -> Sides {
    let p = [LIGHT, DARK][appearance as usize];
    let side = argb(p.control_stroke_default);
    let bottom = if focused {
        BorderSide::new(px(2.), accent)
    } else {
        BorderSide::new(px(1.), argb(p.control_strong_stroke_default))
    };
    let mut sides = Sides::default();
    sides.top = Some(BorderSide::new(px(1.), side));
    sides.left = Some(BorderSide::new(px(1.), side));
    sides.right = Some(BorderSide::new(px(1.), side));
    sides.bottom = Some(bottom);
    sides
}

#[cfg(test)]
mod tests;
