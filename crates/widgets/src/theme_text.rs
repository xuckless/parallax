// Shape after Flutter's `TextTheme` (material/text_theme.dart: display, title, body and label roles, each a size,
// weight and line height). No code is ported; the neutral sizes are the ones widgets used before the ramp.
//
// The heading, code and prose rows: ported from radix-ui/themes packages/radix-ui-themes/src/styles/tokens/
// typography.css and components/code.css @ 3.3.0 (the font size and heading line height steps, the code size adjust
// and code family stack). Copyright (c) 2023 WorkOS. MIT, see third_party/radix-themes/LICENSE. And from
// tailwindlabs/tailwindcss-typography src/styles.js @ v0.5.20 (the prose measure, 65ch, and the paragraph gap, 20 px
// over 16). Copyright (c) Tailwind Labs, Inc. MIT, see third_party/tailwindcss-typography/LICENSE.

//! The type ramp: one [`TypeStyle`] per text role, read by every widget (docs/widgets-type-and-material.md).

use gpui::{FontFallbacks, FontWeight, Pixels, SharedString, Styled, px, relative};

use crate::ControlSize;

/// One text role: size, weight and line height (a multiple of the size).
#[derive(Debug, Clone, Copy, PartialEq)]
#[non_exhaustive]
pub struct TypeStyle {
    /// The font size before the OS text scale.
    pub size: Pixels,
    /// The font weight.
    pub weight: FontWeight,
    /// The line height as a multiple of the font size.
    pub line_height: f32,
}

impl TypeStyle {
    /// A role of `size` px at `weight`, lines `line_height` × the size apart.
    pub const fn new(size: f32, weight: FontWeight, line_height: f32) -> Self {
        Self {
            size: px(size),
            weight,
            line_height,
        }
    }

    /// The height of one line at the text scale `scale`, on the whole px GPUI lays lines out on.
    pub fn line(&self, scale: f32) -> Pixels {
        (self.size * scale * self.line_height).round()
    }
}

/// Radix Themes' text size 2 (`--font-size-2`, 14 px): its scale's UI text, which the neutral body matches, so the
/// heading rows below are Radix's steps as ratios over it.
const RADIX_BODY: f32 = 14.;

/// Radix Themes' heading rows over [`RADIX_BODY`]: `(--font-size-n, --heading-line-height-n)` px for h1, h2 and h3, its
/// steps 7, 6 and 5. Add a row (and a field) for an h4: step 4, (18, 24).
const RADIX_HEADINGS: [(f32, f32); 3] = [(28., 36.), (24., 30.), (20., 26.)];

/// Radix Themes' code size: `--code-font-size-adjust` (0.95) times code.css's own 0.95 for its variants.
const RADIX_CODE: f32 = 0.95 * 0.95;

/// Radix Themes' `--code-font-family` (Menlo, Consolas, Bitstream Vera Sans Mono), with each OS's own monospaced
/// family where Radix leaves it to CSS's `monospace`: DejaVu Sans Mono (Bitstream Vera's successor, on Linux), Droid
/// Sans Mono (Android's `monospace`), then Lilex (GPUI's `.ZedMono`). The window's [`Root`](crate::Root) picks the
/// first the text system has. Add a family where an OS has none of these.
const MONO_FAMILIES: &[&str] = &[
    "Menlo",
    "Consolas",
    "Bitstream Vera Sans Mono",
    "DejaVu Sans Mono",
    "Droid Sans Mono",
    "Lilex",
];

/// Tailwind Typography's `maxWidth: '65ch'`: the longest prose line, in widths of "0".
const PROSE_MEASURE: f32 = 65.;

/// Tailwind Typography's paragraph margin, `em(20, 16)`: the gap between paragraphs in em of the body size.
const PROSE_PARAGRAPH_GAP: f32 = 20. / 16.;

/// GPUI's default line height (`gpui::phi()`), kept by the roles for running text so text that inherited it before the
/// ramp keeps its lines.
const PHI: f32 = std::f32::consts::GOLDEN_RATIO;

/// The line height of titles, control labels and captions: room for descenders, and between the lines of one that wraps.
const LABEL: f32 = 1.2;

/// The type ramp: a family and one [`TypeStyle`] per role. Widgets name a role, never a size; a preset fills every
/// role. Every role follows the OS text scale (`App::text_scale_factor`).
#[derive(Debug, Clone, PartialEq)]
#[non_exhaustive]
pub struct TextTokens {
    /// The font family every widget's text uses, set on the window's [`Root`](crate::Root); `None` keeps GPUI's.
    pub font_family: Option<SharedString>,
    /// Families tried, in order, for glyphs the family lacks; `None` keeps GPUI's.
    pub font_fallbacks: Option<FontFallbacks>,
    /// The largest text: an app bar's large title.
    pub display: TypeStyle,
    /// Titles: an app bar's toolbar title, a dialog's title.
    pub title: TypeStyle,
    /// Running text: a dialog's body, a list row's title.
    pub body: TypeStyle,
    /// Secondary running text: a list row's subtitle, a field's helper text, a section header.
    pub body_small: TypeStyle,
    /// A large control's label.
    pub label_large: TypeStyle,
    /// A medium control's label: buttons, fields, menus, tabs.
    pub label: TypeStyle,
    /// A small control's label.
    pub label_small: TypeStyle,
    /// Short captions: a tab bar item's label.
    pub caption: TypeStyle,
    /// The smallest text: a badge's count.
    pub caption_small: TypeStyle,
    /// A page's first heading, [`Heading::h1`](crate::Heading::h1). Derived: [`TextTokens::headings`].
    pub h1: TypeStyle,
    /// A section heading, [`Heading::h2`](crate::Heading::h2).
    pub h2: TypeStyle,
    /// A sub-section heading, [`Heading::h3`](crate::Heading::h3).
    pub h3: TypeStyle,
    /// Code and other monospaced text, [`Text::mono`](crate::Text::mono). Derived: [`TextTokens::code`].
    pub mono: TypeStyle,
    /// Monospaced families for [`TextTokens::mono`], tried in order; the window's [`Root`](crate::Root) sets the first
    /// the text system has, none: the window's family.
    pub mono_families: &'static [&'static str],
    /// The longest line of [`Prose`](crate::Prose), in widths of the body font's "0" (CSS's `ch`).
    pub measure: f32,
    /// The gap between [`Prose`](crate::Prose) paragraphs, in em of the body size.
    pub paragraph_gap: f32,
}

impl TextTokens {
    /// The neutral ramp: the sizes widgets used before the ramp (13, 14 and 16 px control labels, iOS's 17 and 34 pt
    /// bar titles, 12 px tab bar labels, Material's 11 px badge), the window's family.
    pub const NEUTRAL: TextTokens = TextTokens {
        font_family: None,
        font_fallbacks: None,
        display: TypeStyle::new(34., FontWeight::BOLD, LABEL),
        title: TypeStyle::new(17., FontWeight::SEMIBOLD, LABEL),
        body: TypeStyle::new(14., FontWeight::NORMAL, PHI),
        body_small: TypeStyle::new(13., FontWeight::NORMAL, PHI),
        label_large: TypeStyle::new(16., FontWeight::NORMAL, LABEL),
        label: TypeStyle::new(14., FontWeight::NORMAL, LABEL),
        label_small: TypeStyle::new(13., FontWeight::NORMAL, LABEL),
        caption: TypeStyle::new(12., FontWeight::NORMAL, LABEL),
        caption_small: TypeStyle::new(11., FontWeight::NORMAL, LABEL),
        h1: Self::headings(14.)[0],
        h2: Self::headings(14.)[1],
        h3: Self::headings(14.)[2],
        mono: Self::code(14., PHI),
        mono_families: MONO_FAMILIES,
        measure: PROSE_MEASURE,
        paragraph_gap: PROSE_PARAGRAPH_GAP,
    };

    /// Every role's size times `by`, on whole px; the lines keep their ratio to it.
    pub fn scaled(mut self, by: f32) -> TextTokens {
        for role in [
            &mut self.display,
            &mut self.title,
            &mut self.body,
            &mut self.body_small,
            &mut self.label_large,
            &mut self.label,
            &mut self.label_small,
            &mut self.caption,
            &mut self.caption_small,
            &mut self.h1,
            &mut self.h2,
            &mut self.h3,
            &mut self.mono,
        ] {
            role.size = (role.size * by).round();
        }
        self
    }

    /// h1, h2 and h3 for a body of `body` px: Radix Themes' heading steps scaled by `body` over Radix's 14 px text,
    /// on whole px, with Radix's heading line heights and its bold weight (14 px body: 28, 24 and 20 px).
    pub const fn headings(body: f32) -> [TypeStyle; 3] {
        let mut out = [TypeStyle::new(0., FontWeight::BOLD, 1.); 3];
        let mut i = 0;
        while i < out.len() {
            let (size, line) = RADIX_HEADINGS[i];
            out[i] = TypeStyle::new(
                (body * size / RADIX_BODY).round(),
                FontWeight::BOLD,
                line / size,
            );
            i += 1;
        }
        out
    }

    /// Code for a body of `body` px with lines `line_height` apart: Radix Themes' code size (0.95 × 0.95 of the text
    /// it sits in) on whole px, so lines of code keep the body's rhythm (14 px body: 13 px).
    pub const fn code(body: f32, line_height: f32) -> TypeStyle {
        let size = (body * RADIX_CODE).round();
        TypeStyle::new(size, FontWeight::NORMAL, line_height * body / size)
    }

    /// A ramp in `family` (then `fallbacks`): one `(size, weight, line height)` row per role, in field order (display,
    /// title, body, body_small, label_large, label, label_small, caption, caption_small). The headings and code are
    /// derived from the body row ([`TextTokens::headings`], [`TextTokens::code`]); set them after to change them.
    pub fn with_ramp(
        family: &str,
        fallbacks: &[&str],
        ramp: [(f32, FontWeight, f32); 9],
    ) -> TextTokens {
        let [
            display,
            title,
            body,
            body_small,
            label_large,
            label,
            label_small,
            caption,
            caption_small,
        ] = ramp.map(|(size, weight, line_height)| TypeStyle::new(size, weight, line_height));
        let body_size = body.size.as_f32();
        let [h1, h2, h3] = Self::headings(body_size);
        TextTokens {
            font_family: Some(family.to_string().into()),
            font_fallbacks: Some(FontFallbacks::from_fonts(
                fallbacks.iter().map(|f| f.to_string()).collect(),
            )),
            display,
            title,
            body,
            body_small,
            label_large,
            label,
            label_small,
            caption,
            caption_small,
            h1,
            h2,
            h3,
            mono: Self::code(body_size, body.line_height),
            mono_families: MONO_FAMILIES,
            measure: PROSE_MEASURE,
            paragraph_gap: PROSE_PARAGRAPH_GAP,
        }
    }

    /// The first of [`TextTokens::mono_families`] the text system has (`have`), none: `None` (the window's family).
    pub(crate) fn usable_mono(&self, have: &[String]) -> Option<SharedString> {
        self.mono_families
            .iter()
            .find(|family| have.iter().any(|name| name == *family))
            .map(|family| SharedString::from(*family))
    }

    /// The family a window's text is set in, given the families the text system has (`have`): the theme's own
    /// (`None`: GPUI's default) while GPUI can resolve it or fall back from it, else the first of the theme's fallbacks
    /// the text system has, else its first family. GPUI panics on a family it cannot resolve when none of its own
    /// last-resort families is installed either: a browser has only the fonts the app loaded, so `.SystemUIFont`,
    /// "Segoe UI Variable" and the like never resolve there (docs/widgets-type-and-material.md).
    pub(crate) fn usable_family(&self, have: &[String]) -> Option<SharedString> {
        let has = |name: &str| have.iter().any(|family| family == name);
        let wanted = self.font_family.as_deref().unwrap_or(GPUI_DEFAULT_FAMILY);
        if has(wanted) || GPUI_LAST_RESORT.iter().any(|family| has(family)) {
            return self.font_family.clone();
        }
        let fallbacks = self
            .font_fallbacks
            .as_ref()
            .map_or(&[][..], |f| f.fallback_list());
        fallbacks
            .iter()
            .find(|family| has(family))
            .or(have.first())
            .map(|family| SharedString::from(family.clone()))
            .or_else(|| self.font_family.clone())
    }

    /// The label role of a control of `size`.
    pub fn control(&self, size: ControlSize) -> TypeStyle {
        // Control size → label role.
        match size {
            ControlSize::Small => self.label_small,
            ControlSize::Medium => self.label,
            ControlSize::Large => self.label_large,
        }
    }
}

/// The family GPUI's text style names when none is set.
const GPUI_DEFAULT_FAMILY: &str = ".SystemUIFont";

/// GPUI's own last resort (`TextSystem::new`'s `fallback_font_stack`, its `.ZedMono` and `.ZedSans` as the families
/// they stand for): with one of these installed a missing family falls back instead of panicking. A mirror of
/// upstream's list: re-check it at every sync.
const GPUI_LAST_RESORT: [&str; 10] = [
    "Lilex",
    "IBM Plex Sans",
    "Helvetica",
    "Segoe UI",
    "Ubuntu",
    "Adwaita Sans",
    "Cantarell",
    "Noto Sans",
    "DejaVu Sans",
    "Arial",
];

/// Sets an element's text to a ramp role, as the widgets set theirs: `div().typeset(cx.theme().text.body,
/// cx.text_scale_factor())` for rich text `Text` cannot hold.
pub trait Typeset: Styled + Sized {
    /// The text size (times the OS text `scale`), weight and line height of `role`.
    fn typeset(self, role: TypeStyle, scale: f32) -> Self {
        self.text_size(role.size * scale)
            .font_weight(role.weight)
            .line_height(relative(role.line_height))
    }
}

impl<E: Styled> Typeset for E {}

#[cfg(test)]
mod tests {
    use super::*;

    /// Control size → label role, in `ControlSize` order.
    #[test]
    fn control_sizes_read_their_label_role() {
        let text = TextTokens::NEUTRAL;
        let rows = [
            (ControlSize::Small, text.label_small),
            (ControlSize::Medium, text.label),
            (ControlSize::Large, text.label_large),
        ];
        for (size, role) in rows {
            assert_eq!(text.control(size), role, "{size:?}");
        }
    }

    /// (name, the theme's family, its fallbacks, the families the text system has, the family set).
    type FamilyRow = (
        &'static str,
        Option<&'static str>,
        &'static [&'static str],
        &'static [&'static str],
        Option<&'static str>,
    );

    #[test]
    fn the_family_set_is_one_the_text_system_resolves() {
        let rows: [FamilyRow; 7] = [
            (
                "an installed family is kept",
                Some("Geist"),
                &[],
                &["Geist"],
                Some("Geist"),
            ),
            (
                "GPUI falls back on its own",
                Some("Segoe UI Variable"),
                &[],
                &["Arial"],
                Some("Segoe UI Variable"),
            ),
            (
                "no family, GPUI falls back",
                None,
                &[],
                &["DejaVu Sans"],
                None,
            ),
            (
                "a browser: the first fallback it has",
                Some("Segoe UI Variable"),
                &["Nope", "Inter"],
                &["Geist", "Inter"],
                Some("Inter"),
            ),
            (
                "a browser: its first family",
                Some(".SystemUIFont"),
                &[],
                &["Geist", "Geist Mono"],
                Some("Geist"),
            ),
            (
                "a browser, no family: its first family",
                None,
                &[],
                &["Geist"],
                Some("Geist"),
            ),
            (
                "no fonts at all: unchanged",
                Some("Geist"),
                &[],
                &[],
                Some("Geist"),
            ),
        ];
        for (name, family, fallbacks, have, set) in rows {
            let text = TextTokens {
                font_family: family.map(SharedString::from),
                font_fallbacks: Some(FontFallbacks::from_fonts(
                    fallbacks.iter().map(|f| f.to_string()).collect(),
                )),
                ..TextTokens::NEUTRAL
            };
            let have: Vec<String> = have.iter().map(|f| f.to_string()).collect();
            assert_eq!(text.usable_family(&have).as_deref(), set, "{name}");
        }
    }
}
