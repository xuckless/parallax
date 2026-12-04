// Values in the tables below are facts read from libadwaita's public documentation (CSS Variables, Style Classes,
// Adw.Easing), fetched 2026-12-04 from the 1.11.alpha pages, and from the adwaita-fonts README. libadwaita is LGPL: no
// stylesheet source or code was read or copied. See third_party/libadwaita/PORTED.md.

//! The Donux look: GNOME's design language (libadwaita) as theme data. Everything is solid: libadwaita draws no glass,
//! so the scrim is the only translucent surface. See docs/presets-donux.md.

mod sheets;
#[cfg(test)]
mod tests;

use std::time::Duration;

use parallax::gpui::{FontFallbacks, FontWeight, Hsla, Rgba, px, rgb};
use parallax::motion::{Curves, Spring, Timing};
use parallax::platform::behaviour::Behaviour;
use parallax::platform::{Contrast, SystemColors};
use parallax::widgets::{
    Appearance, ColorTokens, ControlSize, Material, MaterialTokens, MotionTokens, ShadowTokens,
    Theme, TypeStyle,
};

/// An sRGB colour with an alpha, as the CSS-variables page writes them (`rgb(0 0 6 / 80%)`).
#[derive(Clone, Copy)]
struct Paint(u32, f32);

impl Paint {
    fn hsla(self) -> Hsla {
        Rgba {
            a: self.1,
            ..rgb(self.0)
        }
        .into()
    }
}

/// The CSS-variables page's UI colours for one appearance. To change a value: its row in `LIGHT` or `DARK`.
struct Palette {
    window_bg: Paint,
    window_fg: Paint,
    view_bg: Paint,
    headerbar_bg: Paint,
    headerbar_shade: Paint,
    sidebar_bg: Paint,
    card_bg: Paint,
    dialog_bg: Paint,
    popover_bg: Paint,
    destructive_bg: Paint,
    active_toggle_bg: Paint,
}

const LIGHT: Palette = Palette {
    window_bg: Paint(0xfafafb, 1.),
    window_fg: Paint(0x000006, 0.8),
    view_bg: Paint(0xffffff, 1.),
    headerbar_bg: Paint(0xffffff, 1.),
    headerbar_shade: Paint(0x000006, 0.12),
    sidebar_bg: Paint(0xebebed, 1.),
    card_bg: Paint(0xffffff, 1.),
    dialog_bg: Paint(0xfafafb, 1.),
    popover_bg: Paint(0xffffff, 1.),
    destructive_bg: Paint(0xe01b24, 1.),
    active_toggle_bg: Paint(0xffffff, 1.),
};

const DARK: Palette = Palette {
    window_bg: Paint(0x222226, 1.),
    window_fg: Paint(0xffffff, 1.),
    view_bg: Paint(0x1d1d20, 1.),
    headerbar_bg: Paint(0x2e2e32, 1.),
    headerbar_shade: Paint(0x000006, 0.36),
    sidebar_bg: Paint(0x2e2e32, 1.),
    card_bg: Paint(0xffffff, 0.08),
    dialog_bg: Paint(0x36363a, 1.),
    popover_bg: Paint(0x36363a, 1.),
    destructive_bg: Paint(0xc01c28, 1.),
    active_toggle_bg: Paint(0xffffff, 0.2),
};

/// The nine accents the stylesheet ships (the portal's `accent-color` is one of them): background, and the
/// standalone colour (the accent as text or an outline on a neutral surface) in light and dark. Foreground is white
/// on all nine. To add one: a row.
const ACCENTS: [(u32, u32, u32); 9] = [
    (0x3584e4, 0x0461be, 0x81d0ff), // blue, the default
    (0x2190a4, 0x007184, 0x7bdff4), // teal
    (0x3a944a, 0x15772e, 0x8de698), // green
    (0xc88800, 0x905300, 0xffc057), // yellow
    (0xed5b00, 0xb62200, 0xff9c5b), // orange
    (0xe62d42, 0xc00023, 0xff888c), // red
    (0xd56199, 0xa2326c, 0xffa0d8), // pink
    (0x9141ac, 0x8939a4, 0xfba7ff), // purple
    (0x6f8396, 0x526678, 0xbbd1e5), // slate
];

/// `--border-opacity`, `--dim-opacity` and `--disabled-opacity` (regular, high contrast).
const BORDER_OPACITY: [f32; 2] = [0.15, 0.5];
const DIM_OPACITY: [f32; 2] = [0.55, 0.9];

/// `--window-radius`: the radius of a floating window, so of a dialog's corners until measured.
const WINDOW_RADIUS: f32 = 15.;
/// GNOME's default interface font is "Adwaita Sans 11" (adwaita-fonts README): 11 pt at 96 dpi.
const BODY_PX: f32 = 11. * 96. / 72.;

/// The theme at the default accent and standard contrast.
pub(crate) fn theme(appearance: Appearance, behaviour: &Behaviour) -> Theme {
    build(appearance, behaviour, None, Contrast::Standard)
}

/// The theme with the portal's accent and the OS contrast setting (`observe_system_colors`).
pub(crate) fn theme_dynamic(
    appearance: Appearance,
    behaviour: &Behaviour,
    system: &SystemColors,
) -> Theme {
    build(
        appearance,
        behaviour,
        Some((system.accent, system.accent_text)),
        system.contrast,
    )
}

/// The accent's background, foreground and standalone colour. An accent not in [`ACCENTS`] (a desktop that is not
/// GNOME) is its own background and standalone colour, with the OS's text colour on it.
fn accent(appearance: Appearance, portal: Option<(Hsla, Hsla)>) -> (Hsla, Hsla, Hsla) {
    let pick = |(bg, light, dark): (u32, u32, u32)| {
        let standalone = rgb(match appearance {
            Appearance::Light => light,
            Appearance::Dark => dark,
        });
        (rgb(bg).into(), rgb(0xffffff).into(), standalone.into())
    };
    let Some((portal, portal_text)) = portal else {
        return pick(ACCENTS[0]);
    };
    let given = Rgba::from(portal);
    let near = |bg: u32| {
        let c = rgb(bg);
        [c.r - given.r, c.g - given.g, c.b - given.b]
            .iter()
            .all(|d| d.abs() < 0.5 / 255.)
    };
    ACCENTS
        .iter()
        .find(|(bg, ..)| near(*bg))
        .map_or((portal, portal_text, portal), |row| pick(*row))
}

/// `a` over `b`, as an opaque colour.
fn over(a: Hsla, b: Hsla) -> Hsla {
    let (a, b) = (Rgba::from(a), Rgba::from(b));
    let mix = |x: f32, y: f32| x * a.a + y * (1. - a.a);
    Rgba {
        r: mix(a.r, b.r),
        g: mix(a.g, b.g),
        b: mix(a.b, b.b),
        a: 1.,
    }
    .into()
}

fn with_alpha(c: Hsla, a: f32) -> Hsla {
    Hsla { a, ..c }
}

fn build(
    appearance: Appearance,
    behaviour: &Behaviour,
    portal: Option<(Hsla, Hsla)>,
    contrast: Contrast,
) -> Theme {
    let (p, level) = match (appearance, contrast) {
        (Appearance::Light, Contrast::Standard) => (&LIGHT, 0),
        (Appearance::Dark, Contrast::Standard) => (&DARK, 0),
        (Appearance::Light, _) => (&LIGHT, 1),
        (Appearance::Dark, _) => (&DARK, 1),
    };
    let (accent_bg, accent_fg, accent_text) = accent(appearance, portal);
    let window = p.window_bg.hsla();
    let fg = p.window_fg.hsla();
    let white = rgb(0xffffff).into();
    let mut t = Theme::neutral(appearance, behaviour);
    // measure: every hover and press step below (libadwaita's stylesheet is not public docs). One rule: the control
    // colour is the foreground at 10% over the window, hover 15%, press 20%; the accent and destructive fills
    // lighten 10% on hover and darken 10% on press.
    let tint = |a: f32| over(with_alpha(fg, a * fg.a), window);
    let toward = |c: Hsla, to: Hsla, a: f32| over(with_alpha(to, a), c);
    let black = rgb(0x000000).into();
    let dim = |c: Hsla| with_alpha(c, c.a * DIM_OPACITY[level]);
    let border = with_alpha(fg, BORDER_OPACITY[level]);
    let danger = p.destructive_bg.hsla();
    let c = &mut t.colors;
    c.background = window;
    c.foreground = fg;
    c.surface = p.popover_bg.hsla();
    c.surface_foreground = fg;
    c.primary = accent_bg;
    c.primary_foreground = accent_fg;
    c.primary_hover = toward(accent_bg, white, 0.1);
    c.primary_active = toward(accent_bg, black, 0.1);
    c.secondary = tint(0.1);
    c.secondary_foreground = fg;
    c.secondary_hover = tint(0.15);
    c.secondary_active = tint(0.2);
    // Compatibility colours page: `@insensitive_bg_color` is the window colour 60% mixed with the view colour.
    c.muted = over(with_alpha(p.view_bg.hsla(), 0.4), window);
    c.muted_foreground = dim(fg);
    c.accent = tint(0.08);
    c.accent_foreground = fg;
    c.danger = danger;
    c.danger_foreground = white;
    c.danger_hover = toward(danger, white, 0.1);
    c.danger_active = toward(danger, black, 0.1);
    c.border = border;
    c.input = border;
    c.ring = accent_text;
    // measure: the scrim (dialog dim), the selection tint and the drop shadow colour.
    c.overlay = with_alpha(black, 0.3);
    c.selection = with_alpha(accent_bg, 0.3);
    c.shadow = with_alpha(black, 0.25);
    t.shadow = ShadowTokens::elevations(t.colors.shadow);
    t.text = text();
    sizes(&mut t);
    t.radius.sm = px(6.);
    t.radius.md = px(6.);
    t.radius.lg = px(12.);
    t.material = surfaces(p, &t.colors);
    parts(&mut t);
    t.motion = motion(t.motion.clone());
    t.styles = sheets::styles(p, &t.colors);
    t
}

/// The type ramp. Body is 11 pt (the default interface font size). The font is named, not bundled: Adwaita Sans
/// (OFL) is a ~0.9 MB variable font per style, and GNOME desktops already ship it; Cantarell was its predecessor.
fn text() -> parallax::widgets::TextTokens {
    let mut t = parallax::widgets::TextTokens::NEUTRAL;
    t.font_family = Some("Adwaita Sans".into());
    t.font_fallbacks = Some(FontFallbacks::from_fonts(vec![
        "Cantarell".into(),
        "Inter".into(),
        "sans-serif".into(),
    ]));
    // measure: every size, weight and line height except `body`'s size: the style classes (.title-1 .. .title-4,
    // .heading, .body, .caption-heading, .caption) are named in the docs, their sizes are not.
    t.display = TypeStyle::new(BODY_PX * 1.8, FontWeight::BOLD, 1.2);
    t.title = TypeStyle::new(BODY_PX, FontWeight::BOLD, 1.2);
    t.body = TypeStyle::new(BODY_PX, FontWeight::NORMAL, 1.4);
    t.body_small = TypeStyle::new(BODY_PX * 0.9, FontWeight::NORMAL, 1.4);
    t.label_large = TypeStyle::new(BODY_PX, FontWeight::NORMAL, 1.);
    t.label = TypeStyle::new(BODY_PX, FontWeight::NORMAL, 1.);
    t.label_small = TypeStyle::new(BODY_PX * 0.82, FontWeight::NORMAL, 1.);
    t.caption = TypeStyle::new(BODY_PX * 0.82, FontWeight::NORMAL, 1.2);
    t.caption_small = TypeStyle::new(BODY_PX * 0.75, FontWeight::NORMAL, 1.);
    t
}

/// Control and navigation sizes. Rows with a figure in the look's parity table keep it; the rest keep the neutral
/// preset's size until the end phase measures them.
fn sizes(t: &mut Theme) {
    // measure: Small and Large heights, paddings, gaps and icon sizes (the table gives the 34 px default only).
    t.size.controls[ControlSize::Medium as usize].height = px(34.);
    t.size.border_width = px(1.); // the .frame style class
    // measure: the focus ring's width is 2 (parity table); its offset is in `parts`.
    t.size.focus_ring_width = px(2.);
    // The toolbar's 6 px margins and spacing (Style Classes, Toolbars).
    t.size.overlay_padding = px(6.);
    // measure: dialog width, tab bar, tab and segmented heights.
    let nav = &mut t.size.nav;
    nav.app_bar_height = px(47.); // measure
    nav.center_title = true; // measure: AdwHeaderBar centres its title
    t.lists.row_min_height = px(50.); // measure (boxed list rows)
    t.lists.inset_margin = px(12.); // measure
    // The overlay scrollbars: thin, wider when hovered (parity table; sizes measure).
    t.lists.scrollbar_thumb = px(3.);
    t.lists.scrollbar_thumb_active = px(8.);
    t.feedback.spinner.size = px(16.); // AdwSpinner: 16 to 64 px by the space it gets
}

/// Solid surfaces by role: the CSS-variables page's popover, dialog, header bar and sidebar colours.
fn surfaces(p: &Palette, colors: &ColorTokens) -> MaterialTokens {
    let mut m = MaterialTokens::solid(colors);
    let solid = |c: Paint| Material::Solid(c.hsla());
    m.surface = solid(p.dialog_bg);
    m.sheet = solid(p.dialog_bg);
    m.bar = solid(p.headerbar_bg);
    m.menu = solid(p.popover_bg);
    m.popover = solid(p.popover_bg);
    m.sidebar = solid(p.sidebar_bg);
    // measure: the slider handle.
    m.control = solid(p.active_toggle_bg);
    // measure: the dark OSD surface of tooltips and toasts (an opaque `dark-4` of the palette page).
    m.tooltip = Material::Solid(rgb(0x241f31).into());
    m.toast = Material::Solid(rgb(0x241f31).into());
    m
}

/// Part tokens: libadwaita has no ripple, press morph, thumb growth or floating label; its focus outline animates in.
fn parts(t: &mut Theme) {
    let p = &mut t.parts;
    p.ring.width = Some(px(2.));
    p.ring.offset = px(0.); // measure
    p.ring.animate = true;
    p.arrow.size = px(8.); // measure: the popover arrow
}

/// Timed ease-out-cubic (the Easing enum's `EASE_OUT_CUBIC`) at 250 ms, a spring for sheets and swipes.
fn motion(mut m: MotionTokens) -> MotionTokens {
    // measure: every duration (parity table: colours 200 ms, timed 250 ms) and the sheet spring.
    let timed = |ms| Timing::new(Duration::from_millis(ms), Curves::EASE_OUT_CUBIC);
    let spring = Spring::with_duration(Duration::from_millis(300), 1.);
    m.open = timed(250).into();
    m.close = timed(250).into();
    m.hover = timed(200).into();
    m.toggle = timed(250).into();
    m.indicator = timed(250).into();
    m.bar = timed(250).into();
    m.sheet = spring.into();
    m.swipe = spring.into();
    m
}
