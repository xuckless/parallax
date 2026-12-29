// Measured from GNOME 51's own widgets (GTK 4.24.2, libadwaita 1.10.0): refapps/gtk drawn by GTK's renderer under a
// headless mutter (scripts/gtk-ref.sh), its pixels and node bounds read by scripts/gtk-ref-measure.py. Values the
// pixels cannot give (transitions, springs), and the colour tables, come from libadwaita and GTK sources: values only,
// from libadwaita's src/stylesheet/*.scss and src/adw-*.c @ 1.10.0 and GTK's gtk/gtkswitch.c, gtkrevealer.c,
// gtkprogresstracker.c, gtkpopover.c @ 4.24.2, each cited by file where used (LGPL, read for facts by the owner
// decision of 2026-12-04; no code copied). Docs only: libadwaita's CSS Variables and style-classes pages. Ledger:
// third_party/libadwaita/PORTED.md.

//! The Donux look: GNOME's design language (libadwaita) as theme data. Everything is solid: libadwaita draws no glass,
//! so the scrim is the only translucent surface. See docs/looks-donux.md.

mod sheets;
#[cfg(test)]
mod tests;

use std::time::Duration;

use crate::colour::over;
use parallax::gpui::{FontWeight, Hsla, Rgba, px, rgb};
use parallax::motion::{Curves, Spring, Timing};
use parallax::platform::behaviour::Behaviour;
use parallax::platform::{Contrast, SystemColors};
use parallax::widgets::{
    Appearance, ColorTokens, Material, MaterialTokens, MotionTokens, ShadowTokens, TextTokens,
    Theme, TitleBarFill,
};

/// An sRGB colour with an alpha, as the CSS-variables page writes them (`rgb(0 0 6 / 80%)`).
#[derive(Clone, Copy)]
struct Paint(u32, f32);

impl Paint {
    fn hsla(self) -> Hsla {
        crate::colour::rgb(self.0, self.1)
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
    /// `.destructive-action`: a tint of the destructive colour with its standalone colour as the label, at rest,
    /// hovered and pressed (measured; libadwaita mixes it in Oklab, so it is not one alpha over the window).
    destructive_button: [Paint; 3],
    destructive_text: Paint,
    /// An entry in `.error` (measured).
    error_field: Paint,
    /// A switch's or slider's knob (measured: the dark knob is grey until hovered or checked).
    knob: Paint,
    /// The toast's surface (measured, the same in both appearances).
    toast_bg: Paint,
    /// A floating sheet's and a bottom sheet's surface: the window colour (measured; an alert uses `dialog_bg`).
    sheet_bg: Paint,
    /// AdwBanner's strip (measured).
    banner_bg: Paint,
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
    destructive_button: [
        Paint(0xf2d5d6, 1.),
        Paint(0xefc8c9, 1.),
        Paint(0xe7a3a3, 1.),
    ],
    destructive_text: Paint(0xc30000, 1.),
    error_field: Paint(0xf5e1e1, 1.),
    knob: Paint(0xffffff, 1.),
    toast_bg: Paint(0x505053, 1.),
    sheet_bg: Paint(0xfafafb, 1.),
    banner_bg: Paint(0xd5d5d7, 1.),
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
    destructive_button: [
        Paint(0x4c3335, 1.),
        Paint(0x59383a, 1.),
        Paint(0x83494a, 1.),
    ],
    destructive_text: Paint(0xff938c, 1.),
    error_field: Paint(0x3e2e30, 1.),
    knob: Paint(0xd2d2d2, 1.),
    toast_bg: Paint(0x505053, 1.),
    sheet_bg: Paint(0x222226, 1.),
    banner_bg: Paint(0x3d3d42, 1.),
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
/// `$focus_border_opacity` and its high-contrast twin (_colors.scss): the focus ring is the accent at this.
const FOCUS_OPACITY: [f32; 2] = [0.5, 0.8];

/// `$dialog_radius` (_common.scss): a floating dialog's and a bottom sheet's top corners, measured 15.
const WINDOW_RADIUS: f32 = 15.;
/// `$alert_radius` (_common.scss): an alert dialog's corners (measured 17–18 under the scrim's low contrast).
const ALERT_RADIUS: f32 = 18.;
/// `$button_radius` (_common.scss), measured 9 on buttons, entries, toggle groups and drop-downs.
const BUTTON_RADIUS: f32 = 9.;
/// `$popover_radius` (_common.scss), measured 15 on popovers and menus.
const POPOVER_RADIUS: f32 = 15.;
/// GNOME's default interface font is "Adwaita Sans 11" (adwaita-fonts README): 11 pt at 96 dpi.
const BODY_PX: f32 = 11. * 96. / 72.;
/// The scrim's opacity by appearance (light, dark), measured.
const SCRIM_OPACITY: [f32; 2] = [0.14, 0.5];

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
    let mut t = Theme::neutral_sized(
        appearance,
        behaviour,
        &parallax::widgets::Sizing::design(behaviour),
    );
    // Measured (buttons with `:hover` and `:active` forced): a button is the foreground at 10% over the window, 15%
    // hovered, 30% pressed (e6e6e7 / dcdcdd / bebec0 light, 39393c / 434346 / 646467 dark); the accent fill takes 10%
    // white hovered (4a91e7) and 20% black pressed (2a6ab7).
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
    c.primary_active = toward(accent_bg, black, 0.2);
    c.secondary = tint(0.1);
    c.secondary_foreground = fg;
    c.secondary_hover = tint(0.15);
    c.secondary_active = tint(0.3);
    // Compatibility colours page: `@insensitive_bg_color` is the window colour 60% mixed with the view colour.
    c.muted = over(with_alpha(p.view_bg.hsla(), 0.4), window);
    c.muted_foreground = dim(fg);
    c.accent = tint(0.08);
    c.accent_foreground = fg;
    c.danger = danger;
    c.danger_foreground = white;
    // The solid destructive colour (errors, a destructive alert response's text); the destructive button is a tint
    // with its own rows in the sheet.
    c.danger_hover = toward(danger, white, 0.1);
    c.danger_active = toward(danger, black, 0.2);
    c.border = border;
    c.input = border;
    // `$focus_border_color` (_colors.scss): the standalone accent at 50%, 80% in high contrast.
    c.ring = with_alpha(accent_text, FOCUS_OPACITY[level]);
    // The scrim behind dialogs and bottom sheets: measured as rgba(0 0 6 / 14%) light, 50% dark (fafafb → d7d7d9,
    // 222226 → 111116); the stylesheet's doubled shade colour (_dialogs.scss).
    let shade = rgb(0x000006).into();
    c.overlay = with_alpha(shade, SCRIM_OPACITY[appearance as usize]);
    // Selected rows and text: the accent at 25% (_lists.scss, _text-selection.scss).
    c.selection = with_alpha(accent_bg, 0.25);
    // The popover's and card's shadow layers are rgba(0 0 6 / 3–9%) (_common.scss); the elevations take the darkest.
    c.shadow = with_alpha(shade, 0.09);
    t.shadow = ShadowTokens::elevations(t.colors.shadow);
    t.text = TextTokens::with_ramp("Adwaita Sans", &FONT_FALLBACKS, TYPE_RAMP);
    sizes(&mut t);
    // Check boxes 6 (measured), buttons and fields 9 (measured), cards and boxed lists 12 (measured).
    t.radius.sm = px(6.);
    t.radius.md = px(BUTTON_RADIUS);
    t.radius.lg = px(12.);
    t.material = surfaces(p, &t.colors);
    // A client-decorated window's title bar is a header bar: headerbar_bg, not the window's ground.
    t.layout.scaffold.title_bar_fill = TitleBarFill::Bar;
    parts(&mut t);
    t.motion = motion(t.motion.clone());
    t.styles = sheets::styles(p, &t.colors);
    t
}

/// The type ramp, measured from labels in each style class (Pango's font and the layout's logical height): sizes are
/// the 11 pt body scaled by the stylesheet's percentages (_labels.scss), line heights the logical height over the
/// size. The font is named, not bundled: Adwaita Sans (OFL) is a ~0.9 MB variable font per style, and GNOME desktops
/// ship it. To retune a role: its row.
const TYPE_RAMP: [(f32, FontWeight, f32); 9] = [
    (26.547, FontWeight::EXTRA_BOLD, 1.24), // display: .title-1, 181%, 800
    (17.307, FontWeight::EXTRA_BOLD, 1.44), // title: an alert's heading (and .title-4's size), 800
    (BODY_PX, FontWeight::NORMAL, 1.23), // body: a plain label (rows, text); `.body`'s 1.4 is for paragraphs
    (12.223, FontWeight::NORMAL, 1.23),  // body_small: a row's subtitle (`smaller`)
    (BODY_PX, FontWeight::NORMAL, 1.23), // label_large: a large control's label (buttons are bold by sheet)
    (BODY_PX, FontWeight::NORMAL, 1.23), // label: a plain label
    (12.026, FontWeight::BOLD, 1.25),    // label_small: .caption-heading, 82%, 700
    (12.026, FontWeight::NORMAL, 1.41),  // caption: .caption, 82%
    (12.026, FontWeight::NORMAL, 1.25),  // caption_small: .caption's size, tight
];
const FONT_FALLBACKS: [&str; 3] = ["Cantarell", "Inter", "sans-serif"];

/// Control and navigation sizes, measured. To retune: the row or line.
fn sizes(t: &mut Theme) {
    // (height, padding_x, gap, icon) for small, medium, large: a toggle group's toggle (28, label 10 from its ends),
    // a button (34, text 17 from its ends, `AdwButtonContent`'s 6 gap and 16 icon), a `.pill` button (44, 32).
    for (row, (height, padding_x, gap, icon)) in t.size.controls.iter_mut().zip([
        (28., 10., 6., 16.),
        (34., 17., 6., 16.),
        (44., 32., 6., 16.),
    ]) {
        row.height = px(height);
        row.padding_x = px(padding_x);
        row.gap = px(gap);
        row.icon_size = px(icon);
    }
    // One switch, check and slider at every size: a 46 × 26 switch with a 20 knob 3 inside; 20 check boxes and radios
    // with a 14 mark (the icon); a 4 slider trough under a 20 knob.
    for row in &mut t.size.toggles {
        row.indicator = px(20.);
        row.mark = px(14.);
        row.switch_width = px(46.);
        row.switch_height = px(26.);
        row.switch_inset = px(3.);
        row.slider_track = px(4.);
        row.slider_thumb = px(20.);
    }
    t.size.border_width = px(1.); // the .frame style class
    t.size.focus_ring_width = px(2.); // _drawing.scss `$width`
    // The toolbar's 6 margins and spacing (_toolbars.scss).
    t.size.overlay_padding = px(6.);
    // An alert is 300 wide (measured; adw-alert-dialog.c's preferred width).
    t.size.dialogs.width = px(300.);
    let nav = &mut t.size.nav;
    // A header bar in a toolbar view is 46 high with its title centred; a tab bar 40 with 34 tabs; a toggle group 34
    // with its toggles 3 inside (measured).
    nav.app_bar_height = px(46.);
    nav.tab_bar_height = px(80.);
    nav.item_indicator_width = px(64.);
    nav.item_indicator_height = px(32.);
    nav.title_inset = None;
    nav.center_title = true;
    nav.tab_height = px(34.);
    nav.segmented_height = px(34.);
    nav.segmented_inset = px(3.);
    // Boxed-list rows are 54 high (plus a 1 separator), their text 14 from the edge (measured); groups keep the page's
    // 12 margin.
    t.lists.row_min_height = px(54.);
    t.lists.row_padding_x = px(14.);
    t.lists.row_padding_y = px(8.);
    t.lists.inset_margin = px(12.);
    // The overlay scrollbars: 3 idle, 8 hovered (_scrolling.scss).
    t.lists.scrollbar_thumb = px(3.);
    t.lists.scrollbar_thumb_active = px(8.);
    // Progress and level bars are 8 high (measured).
    t.feedback.progress.height = px(8.);
    t.feedback.spinner.size = px(16.); // AdwSpinner: 16 to 64 by the space it gets (measured at each)
    // A toast with a button is 46 high (measured) and AdwToastOverlay keeps one at a time, 5 s by default
    // (adw-toast.c).
    t.feedback.toast.max_visible = 1;
    t.feedback.toast.duration = Duration::from_secs(5);
    // A menu's rows are 32 high (measured); its width follows its rows.
    t.size.menu_max_width = px(320.);
}

/// Solid surfaces by role, measured: popovers and menus ffffff / 36363a, an alert fafafb / 36363a, floating and
/// bottom sheets the window colour, the header bar and sidebar their own, the toast 505053.
fn surfaces(p: &Palette, colors: &ColorTokens) -> MaterialTokens {
    let mut m = MaterialTokens::solid(colors);
    let solid = |c: Paint| Material::Solid(c.hsla());
    m.surface = solid(p.dialog_bg);
    m.sheet = solid(p.sheet_bg);
    m.bar = solid(p.headerbar_bg);
    m.menu = solid(p.popover_bg);
    m.popover = solid(p.popover_bg);
    m.sidebar = solid(p.sidebar_bg);
    m.control = solid(p.knob);
    m.toast = solid(p.toast_bg);
    // Tooltips: `.tooltip` is the foreground at 80% (rgba(0 0 6 / 80%), _tooltip.scss), opaque over the page.
    m.tooltip = Material::Solid(over(
        with_alpha(rgb(0x000006).into(), 0.8),
        colors.background,
    ));
    m
}

/// Part tokens: libadwaita has no ripple, press morph, thumb growth or floating label. Its focus outline is 2 wide,
/// inside the box (`outline-offset: -2px`, _drawing.scss) and animates in. A popover's tail is 12 (gtkpopover.c
/// `TAIL_HEIGHT`; measured 11–12).
fn parts(t: &mut Theme) {
    let p = &mut t.parts;
    p.ring.visible = true;
    p.ring.width = Some(px(2.));
    p.ring.offset = px(-2.);
    p.ring.animate = true;
    p.arrow.size = px(12.);
    p.menu_open = MenuOpen::InPlace;
}

/// Motion from the sources (the recordings in docs/looks-donux.md agree within a frame or two): CSS transitions
/// are 200 ms ease-out-quad (_common.scss), the switch 100 ms ease-out-cubic (gtkswitch.c), a revealer 250 ms
/// ease-out-cubic (gtkrevealer.c), dialogs a spring of damping ratio 0.62 and stiffness 500 (adw-floating-sheet.c), bottom
/// sheets 0.8 and 400 (adw-bottom-sheet.c), swipes (carousel) 1 at mass 0.5 and stiffness 500, so 1000 at mass 1
/// (adw-carousel.c).
fn motion(mut m: MotionTokens) -> MotionTokens {
    let timed = |ms, curve| Timing::new(Duration::from_millis(ms), curve);
    // Popovers, menus and other popups reveal on GtkRevealer's default (gtkrevealer.c: 250 ms ease-out-cubic);
    // dialogs spring (adw-floating-sheet.c: ratio 0.62, stiffness 500), opening and closing alike.
    m.open = timed(250, Curves::EASE_OUT_CUBIC).into();
    m.close = timed(250, Curves::EASE_OUT_CUBIC).into();
    m.dialog = Some(Spring::from_ratio_stiffness(0.62, 500.).into());
    m.hover = timed(200, Curves::EASE_OUT_QUAD).into();
    m.toggle = timed(100, Curves::EASE_OUT_CUBIC).into();
    m.tab_bar = None;
    m.indicator = timed(200, Curves::EASE_OUT_QUAD).into();
    m.bar = timed(250, Curves::EASE_OUT_CUBIC).into();
    m.sheet = Spring::from_ratio_stiffness(0.8, 400.).into();
    m.swipe = Spring::from_ratio_stiffness(1., 1000.).into();
    m
}
