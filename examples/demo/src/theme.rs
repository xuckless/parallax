//! Paraphrase's theme as data: the Parallax brand (guide/brand.md) over X's UI. Black or white ground, X's hairline
//! dividers, brand Steel for secondary text, Tube as the accent where X uses its blue, X's like pink and repost green.
//! The look (Paraphrase's own, or one of parallax-looks' OS looks) and the appearance (light, dark, follow the OS)
//! switch live through [`ThemeChoice`] and [`apply`]; the settings screen owns the controls.
//!
//! Every colour the app paints comes from here: widgets read the `Theme`, the app's own elements read [`Palette`].

use parallax::gpui::{
    App, BoxShadow, CornerShape, FontWeight, Hsla, Styled, Subscription, Window, point, px, rgb,
};
use parallax::motion::ReduceMotion;
use parallax::platform::behaviour::Behaviour;
use parallax::widgets::{
    ActiveTheme as _, Appearance, Material, State, StatusColor, TabBarShape, TextTokens, Theme,
    ToastPart, TypeStyle, Typeset as _,
};
use parallax_looks::Look;

/// The brand colours for one appearance, as hex. To add a token: a field and a value in both rows.
struct Brand {
    ground: u32,
    text: u32,
    muted: u32,
    hairline: u32,
    /// Control outlines and off tracks (`input`): at least 3:1 on the ground (WCAG 1.4.11), where the hairline is not.
    input: u32,
    /// A raised fill: pills, search field, hover, skeleton.
    raised: u32,
    raised_hover: u32,
    accent: u32,
    accent_hover: u32,
    on_accent: u32,
    like: u32,
    repost: u32,
    /// The verified badge for organisations (X's gold).
    gold: u32,
    danger: u32,
}

/// Appearance → brand row. Dark is X's dim-black palette with Steel (#8A8A8A) for secondary text; light keeps X's
/// light greys and darkens Steel to #6E6E6E so secondary text stays readable on white.
const BRANDS: [(Appearance, Brand); 2] = [
    (
        Appearance::Dark,
        Brand {
            ground: 0x000000,
            text: 0xE7E9EA,
            muted: 0x8A8A8A,
            hairline: 0x2F3336,
            // X's off switch in dark.
            input: 0x536471,
            raised: 0x16181C,
            raised_hover: 0x1D1F23,
            accent: 0xFF4A1C,
            accent_hover: 0xE64017,
            on_accent: 0xFFFFFF,
            like: 0xF91880,
            repost: 0x00BA7C,
            gold: 0xE2B719,
            danger: 0xF4212E,
        },
    ),
    (
        Appearance::Light,
        Brand {
            ground: 0xFFFFFF,
            text: 0x0F1419,
            muted: 0x6E6E6E,
            hairline: 0xEFF3F4,
            // X's grey (#8B98A5) darkened to 3:1 on white.
            input: 0x8493A0,
            raised: 0xF7F9F9,
            raised_hover: 0xEFF3F4,
            accent: 0xFF4A1C,
            accent_hover: 0xE64017,
            on_accent: 0xFFFFFF,
            like: 0xF91880,
            repost: 0x00BA7C,
            gold: 0xE2B719,
            danger: 0xF4212E,
        },
    ),
];

fn brand(appearance: Appearance) -> &'static Brand {
    let row = BRANDS.iter().find(|(a, _)| *a == appearance);
    match row {
        Some((_, brand)) => brand,
        None => &BRANDS[0].1,
    }
}

fn hex(value: u32) -> Hsla {
    rgb(value).into()
}

/// The family the app sets its text in: Geist, loaded on every target (lib.rs), then the platform's own.
pub const FAMILY: &str = "Geist";
const FALLBACKS: &[&str] = &["Inter", "Helvetica", "Segoe UI", "Roboto", "Noto Sans"];

/// X's type ramp in Geist: (size, weight, line height) per role, in `TextTokens::with_ramp`'s order (display, title,
/// body, body_small, label_large, label, label_small, caption, caption_small). Post text and names are 15 px on
/// 20 px lines, metadata and counts 13 px.
const RAMP: [(f32, FontWeight, f32); 9] = [
    (31., FontWeight::EXTRA_BOLD, 1.2),
    (20., FontWeight::EXTRA_BOLD, 1.2),
    (15., FontWeight::NORMAL, 20. / 15.),
    (13., FontWeight::NORMAL, 16. / 13.),
    (17., FontWeight::BOLD, 1.),
    (15., FontWeight::BOLD, 1.),
    (13., FontWeight::BOLD, 1.),
    (13., FontWeight::NORMAL, 16. / 13.),
    (11., FontWeight::BOLD, 1.),
];

/// Paraphrase's own look: parallax-widgets' neutral theme with the brand's colours, Geist and X's ramp.
fn paraphrase(appearance: Appearance, behaviour: &Behaviour, accent: Option<Hsla>) -> Theme {
    let b = brand(appearance);
    let mut theme = Theme::neutral(appearance, behaviour);
    let c = &mut theme.colors;
    c.background = hex(b.ground);
    c.foreground = hex(b.text);
    c.surface = hex(b.ground);
    c.surface_foreground = hex(b.text);
    c.primary = hex(b.accent);
    c.primary_foreground = hex(b.on_accent);
    c.primary_hover = hex(b.accent_hover);
    c.primary_active = hex(b.accent_hover);
    c.secondary = hex(b.raised);
    c.secondary_foreground = hex(b.text);
    c.secondary_hover = hex(b.raised_hover);
    c.secondary_active = hex(b.raised_hover);
    c.muted = hex(b.raised);
    c.muted_foreground = hex(b.muted);
    c.accent = hex(b.raised);
    c.accent_foreground = hex(b.text);
    c.danger = hex(b.danger);
    c.border = hex(b.hairline);
    c.input = hex(b.input);
    c.ring = hex(b.accent);
    // The phone's tab bar is its own (nav.rs): docked over a hairline, no pill.
    theme.size.nav.tab_bar_shape = TabBarShape::Docked;
    theme.text = TextTokens::with_ramp(FAMILY, FALLBACKS, RAMP);
    // X's toast in Parallax's shape: an opaque white squircle with near-black semibold text in both appearances (the
    // neutral theme's frosted inverse reads as milky glass on black), a soft shadow so it holds on a white ground, no
    // border, compact.
    let (paper, ink) = (hex(0xFFFFFF), hex(0x0F1419));
    theme.material.toast = Material::Solid(paper);
    theme.feedback.status.neutral = StatusColor {
        fill: paper,
        foreground: ink,
    };
    // A hairline ring edges the toast on white; the soft drop lifts it off any ground.
    let ring = BoxShadow {
        color: Hsla {
            a: 0.08,
            ..hex(0x000000)
        },
        offset: point(px(0.), px(0.)),
        blur_radius: px(0.),
        spread_radius: px(1.),
        inset: false,
    };
    let shadow = BoxShadow {
        color: Hsla {
            a: 0.18,
            ..hex(0x000000)
        },
        offset: point(px(0.), px(6.)),
        blur_radius: px(24.),
        spread_radius: px(0.),
        inset: false,
    };
    // X's action is bare accent text and the close glyph sits on nothing; both take a faint ink wash under the
    // pointer, since the theme's own hover fills are drawn for the app's ground, not this white paper. The person's
    // accent (Settings › Display) wins over the brand's.
    let label = accent.unwrap_or(hex(b.accent));
    let wash = move |a| Hsla { a, ..ink };
    let sheet = std::mem::take(&mut theme.styles.toast)
        .part(ToastPart::Surface, move |s| {
            s.border_0()
                .rounded(px(16.))
                .corner_shape(CornerShape::Continuous)
                .px(px(16.))
                .py(px(12.))
                .shadow(vec![ring, shadow])
        })
        .part(ToastPart::Title, |s| s.font_weight(FontWeight::SEMIBOLD))
        .part(ToastPart::Action, move |s| s.text_color(label));
    // Both buttons: clear at rest, the wash under the pointer, a deeper one while held.
    theme.styles.toast =
        [ToastPart::Action, ToastPart::Close]
            .into_iter()
            .fold(sheet, |sheet, part| {
                sheet
                    .part(part, move |s| s.bg(wash(0.)).border_0().rounded_full())
                    .part_state(part, State::Hovered, move |s| s.bg(wash(0.06)))
                    .part_state(part, State::Pressed, move |s| s.bg(wash(0.1)))
            });
    theme
}

/// How light or dark: fixed, or following the OS.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mode {
    Light,
    Dark,
    System,
}

/// Mode names for the launch options and the settings screen. To add one: a row.
pub const MODES: [(&str, Mode); 3] = [
    ("light", Mode::Light),
    ("dark", Mode::Dark),
    ("system", Mode::System),
];

/// What the app is drawn in: a look (Neutral is Paraphrase's own), a mode, and the person's display settings laid
/// over the look (Settings › Display).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ThemeChoice {
    pub look: Look,
    pub mode: Mode,
    /// The accent in place of the look's primary colour (X's colour swatches); `None` keeps the look's.
    pub accent: Option<Hsla>,
    /// Every type role's size times this, on top of the OS text scale (Settings' text size, View › Zoom).
    pub text_scale: f32,
    pub reduce_motion: ReduceMotion,
}

impl ThemeChoice {
    /// Paraphrase's own look, dark, nothing changed.
    pub const DEFAULT: ThemeChoice = ThemeChoice {
        look: Look::Neutral,
        mode: Mode::Dark,
        accent: None,
        text_scale: 1.,
        reduce_motion: ReduceMotion::System,
    };

    /// The theme for `appearance`: Paraphrase's for the neutral look, the preset's for the others, then the person's
    /// accent, text size and motion over it.
    pub fn theme(&self, appearance: Appearance, behaviour: &Behaviour) -> Theme {
        let mut theme = match self.look {
            Look::Neutral => paraphrase(appearance, behaviour, self.accent),
            look => look.theme(appearance, behaviour),
        };
        if let Some(accent) = self.accent {
            let c = &mut theme.colors;
            let hover = Hsla {
                l: accent.l * 0.9,
                ..accent
            };
            (c.primary, c.primary_hover, c.primary_active, c.ring) = (accent, hover, hover, accent);
        }
        let t = &mut theme.text;
        for role in [
            &mut t.display,
            &mut t.title,
            &mut t.body,
            &mut t.body_small,
            &mut t.label_large,
            &mut t.label,
            &mut t.label_small,
            &mut t.caption,
            &mut t.caption_small,
            &mut t.h1,
            &mut t.h2,
            &mut t.h3,
            &mut t.mono,
        ] {
            role.size *= self.text_scale;
        }
        theme.motion.reduce_motion = self.reduce_motion;
        theme
    }
}

/// The accent swatches Settings › Display offers, X's six plus Parallax's Tube first: (name, colour). To add one: a
/// row.
pub const ACCENTS: [(&str, u32); 7] = [
    ("Tube", 0xFF4A1C),
    ("Blue", 0x1D9BF0),
    ("Yellow", 0xFFD400),
    ("Pink", 0xF91880),
    ("Purple", 0x7856FF),
    ("Orange", 0xFF7A00),
    ("Green", 0x00BA7C),
];

/// An `ACCENTS` colour.
pub fn accent(value: u32) -> Hsla {
    hex(value)
}

/// Sets `choice`'s theme now. With `Mode::System` the theme follows the OS while the returned subscription lives
/// (keep it in the app state; drop it to stop following).
pub fn apply(
    choice: ThemeChoice,
    behaviour: Behaviour,
    window: &mut Window,
    cx: &mut App,
) -> Option<Subscription> {
    let fixed = match choice.mode {
        Mode::Light => Appearance::Light,
        Mode::Dark => Appearance::Dark,
        Mode::System => {
            return Some(Theme::sync_system_appearance(
                window,
                cx,
                move |appearance| choice.theme(appearance, &behaviour),
            ));
        }
    };
    choice.theme(fixed, &behaviour).set(cx);
    None
}

/// The app's own colours for elements that are not widgets (post rows, the shell): read from the theme, so a look
/// or appearance change reaches them, plus X's like and repost colours.
#[derive(Clone, Copy)]
pub struct Palette {
    pub ground: Hsla,
    pub text: Hsla,
    pub muted: Hsla,
    pub hairline: Hsla,
    pub raised: Hsla,
    pub raised_hover: Hsla,
    pub accent: Hsla,
    pub on_accent: Hsla,
    pub like: Hsla,
    pub repost: Hsla,
    pub gold: Hsla,
    /// A scrim over media (chips on images, the video's controls).
    pub scrim: Hsla,
    /// Text and glyphs on the scrim, over pictures.
    pub on_media: Hsla,
    /// The bars beside a portrait picture or clip in a wider frame: black in both appearances, as X's.
    pub letterbox: Hsla,
}

impl Palette {
    pub fn of(cx: &App) -> Self {
        let theme = cx.theme();
        let (c, b) = (theme.colors, brand(theme.appearance));
        Palette {
            ground: c.background,
            text: c.foreground,
            muted: c.muted_foreground,
            hairline: c.border,
            raised: c.secondary,
            raised_hover: c.secondary_hover,
            accent: c.primary,
            on_accent: c.primary_foreground,
            like: hex(b.like),
            repost: hex(b.repost),
            gold: hex(b.gold),
            scrim: Hsla {
                a: 0.6,
                ..hex(0x000000)
            },
            on_media: hex(0xFFFFFF),
            letterbox: hex(0x000000),
        }
    }
}

/// Sets an element's text in a ramp role (size times the OS text scale, weight, line height), for rich text the
/// widgets' `Text` cannot hold (a post's highlighted links): parallax-widgets' `Typeset` with the OS scale read here.
pub fn typeset<E: Styled>(element: E, role: TypeStyle, cx: &App) -> E {
    element.typeset(role, cx.text_scale_factor())
}
