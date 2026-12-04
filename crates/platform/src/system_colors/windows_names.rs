// Ported from microsoft/react-native-windows vnext/Microsoft.ReactNative/Fabric/Composition/Theme.cpp
// (`Theme::TryGetPlatformColor`) @ react-native-windows_v0.85.0 (44614fd3529cdaeeadeaa97ab3d389587c6bd95a), C++ to
// Rust. Copyright (c) Microsoft Corporation and contributors. MIT, see third_party/react-native/LICENSE-WINDOWS.

//! Windows colour names as react-native-windows' `PlatformColor` resolves them: `UISettings` colour types (the
//! accent ramp), `UISettings` element colours, WinUI theme resources as fixed light/dark values or, in a high
//! contrast theme, element colours, and aliases between them. Pure: `windows.rs` reads `UISettings`. To add a
//! name: a row in the table it belongs to.

use super::{Contrast, Scheme};

/// A `UISettings` read: `GetColorValue(UIColorType(n))` or `UIElementColor(UIElementType(n))`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Ui {
    ColorType(i32),
    ElementType(i32),
}

/// https://learn.microsoft.com/en-us/uwp/api/windows.ui.viewmanagement.uicolortype (RNW's `s_uiColorTypes`).
const COLOR_TYPES: &[(&str, i32)] = &[
    ("Accent", 5),
    ("AccentDark1", 4),
    ("AccentDark2", 3),
    ("AccentDark3", 2),
    ("AccentLight1", 6),
    ("AccentLight2", 7),
    ("AccentLight3", 8),
    ("Background", 0),
    ("Complement", 9),
    ("Foreground", 1),
];

/// https://learn.microsoft.com/en-us/uwp/api/windows.ui.viewmanagement.uielementtype (RNW's `s_uiElementTypes`).
const ELEMENT_TYPES: &[(&str, i32)] = &[
    ("AccentColor", 1000),
    ("ActiveCaption", 0),
    ("Background", 1),
    ("ButtonFace", 2),
    ("ButtonText", 3),
    ("CaptionText", 4),
    ("GrayText", 5),
    ("Highlight", 6),
    ("HighlightText", 7),
    ("Hotlight", 8),
    ("InactiveCaption", 9),
    ("InactiveCaptionText", 10),
    ("NonTextHigh", 1005),
    ("NonTextLow", 1009),
    ("NonTextMedium", 1007),
    ("NonTextMediumHigh", 1006),
    ("NonTextMediumLow", 1008),
    ("OverlayOutsidePopup", 1012),
    ("PageBackground", 1010),
    ("PopupBackground", 1011),
    ("TextContrastWithHigh", 1004),
    ("TextHigh", 1001),
    ("TextLow", 1003),
    ("TextMedium", 1002),
    ("Window", 11),
    ("WindowText", 12),
];

/// A colour type with its alpha scaled: RNW's `AccentDark1@90`, `AccentDark1@80`, `Highlight@40`.
const SCALED: &[(&str, &str, f32)] = &[
    ("AccentDark1@90", "AccentDark1", 0.9),
    ("AccentDark1@80", "AccentDark1", 0.8),
    ("Highlight@40", "Highlight", 0.4),
];

const ELEMENT_WINDOW: i32 = 11;
const ELEMENT_WINDOW_TEXT: i32 = 12;
const ELEMENT_BUTTON_FACE: i32 = 2;
const ELEMENT_BUTTON_TEXT: i32 = 3;
const ELEMENT_GRAY_TEXT: i32 = 5;

/// RNW's `s_xamlAliasedColors`: WinUI control resources → the resource they show (light-theme values from WinUI's
/// `Common_themeresources_any.xaml`).
const ALIASES: &[(&str, &str)] = &[
    ("ButtonBackgroundPressed", "ControlFillColorTertiary"),
    ("ButtonForegroundPressed", "TextFillColorSecondary"),
    ("ButtonForegroundPointerOver", "TextFillColorPrimary"),
    ("ButtonBackground", "ControlFillColorDefault"),
    ("ButtonBorderBrush", "ButtonBorder"),
    ("ButtonBorder", "ControlElevationBorder"),
    // TODO (RNW) ControlElevationBorderBrush is actually gradient brush
    ("ControlElevationBorder", "ControlStrokeColorSecondary"),
    ("ButtonForeground", "TextFillColorPrimary"),
    (
        "SolidBackgroundFillColorBaseBrush",
        "SolidBackgroundFillColorBase",
    ),
    ("ButtonBackgroundDisabled", "ControlFillColorDisabled"),
    ("ButtonBorderBrushDisabled", "ButtonBorderDisabled"),
    ("ButtonBorderDisabled", "ControlStrokeColorDefault"),
    ("ButtonForegroundDisabled", "TextFillColorDisabled"),
    ("ButtonBackgroundPointerOver", "ControlFillColorSecondary"),
    ("ButtonBorderBrushPointerOver", "ButtonBorderPointerOver"),
    ("ButtonBorderPointerOver", "ControlElevationBorder"),
    ("ButtonBorderBrushPressed", "ButtonBorderPressed"),
    ("ButtonBorderPressed", "ControlFillColorTransparent"),
    ("ToggleSwitchFillOff", "ControlAltFillColorSecondary"),
    (
        "ToggleSwitchFillOffPointerOver",
        "ControlAltFillColorTertiary",
    ),
    (
        "ToggleSwitchFillOffPressed",
        "ControlAltFillColorQuarternary",
    ),
    ("ToggleSwitchFillOffDisabled", "ControlAltFillColorDisabled"),
    ("ToggleSwitchStrokeOff", "ControlStrongStrokeColorDefault"),
    (
        "ToggleSwitchStrokeOffPointerOver",
        "ControlStrongStrokeColorDefault",
    ),
    (
        "ToggleSwitchStrokeOffPressed",
        "ControlStrongStrokeColorDefault",
    ),
    (
        "ToggleSwitchStrokeOffDisabled",
        "ControlStrongStrokeColorDisabled",
    ),
    ("ToggleSwitchFillOn", "AccentFillColorDefault"),
    ("ToggleSwitchFillOnPointerOver", "AccentFillColorSecondary"),
    ("ToggleSwitchFillOnPressed", "AccentFillColorTertiary"),
    ("ToggleSwitchFillOnDisabled", "AccentFillColorDisabled"),
    ("ToggleSwitchStrokeOn", "AccentFillColorDefault"),
    (
        "ToggleSwitchStrokeOnPointerOver",
        "AccentFillColorSecondary",
    ),
    ("ToggleSwitchStrokeOnPressed", "AccentFillColorTertiary"),
    ("ToggleSwitchStrokeOnDisabled", "AccentFillColorDisabled"),
    ("ToggleSwitchKnobFillOff", "TextFillColorSecondary"),
    (
        "ToggleSwitchKnobFillOffPointerOver",
        "TextFillColorSecondary",
    ),
    ("ToggleSwitchKnobFillOffPressed", "TextFillColorSecondary"),
    ("ToggleSwitchKnobFillOffDisabled", "TextFillColorDisabled"),
    ("ToggleSwitchKnobFillOn", "TextOnAccentFillColorPrimary"),
    (
        "ToggleSwitchKnobFillOnPointerOver",
        "TextOnAccentFillColorPrimary",
    ),
    (
        "ToggleSwitchKnobFillOnPressed",
        "TextOnAccentFillColorPrimary",
    ),
    (
        "ToggleSwitchKnobFillOnDisabled",
        "TextOnAccentFillColorDisabled",
    ),
    ("ToggleSwitchKnobStrokeOn", "CircleElevationBorder"),
    ("AccentFillColorDefault", "AccentDark1"), // SystemAccentColorDark1
    ("AccentFillColorSecondary", "AccentDark1@90"), // SystemAccentColorDark1 + Opacity 0.9
    ("AccentFillColorTertiary", "AccentDark1@80"), // SystemAccentColorDark1 + Opacity 0.8
    // TODO (RNW) is actually a linear brush
    ("CircleElevationBorder", "ControlStrokeColorDefault"),
    ("ProgressRingForegroundTheme", "AccentFillColorDefault"),
    ("TextControlForeground", "TextFillColorPrimary"),
    ("ScrollBarButtonBackground", "SubtleFillColorTransparent"),
    (
        "ScrollBarButtonBackgroundPointerOver",
        "SubtleFillColorSecondary",
    ),
    (
        "ScrollBarButtonBackgroundPressed",
        "ControlStrongFillColorDefault",
    ),
    (
        "ScrollBarButtonBackgroundDisabled",
        "SubtleFillColorTransparent",
    ),
    (
        "ScrollBarButtonArrowForeground",
        "ControlStrongFillColorDefault",
    ),
    (
        "ScrollBarButtonArrowForegroundPointerOver",
        "TextFillColorSecondary",
    ),
    (
        "ScrollBarButtonArrowForegroundPressed",
        "TextFillColorSecondary",
    ),
    (
        "ScrollBarButtonArrowForegroundDisabled",
        "ControlStrongFillColorDisabled",
    ),
    ("ScrollBarThumbFill", "ControlStrongFillColorDefault"),
    (
        "ScrollBarThumbFillPointerOver",
        "ControlStrongFillColorDefault",
    ),
    ("ScrollBarThumbFillPressed", "ControlStrongFillColorDefault"),
    (
        "ScrollBarThumbFillDisabled",
        "ControlStrongFillColorDisabled",
    ),
    // TODO (RNW) make AcrylicInAppFillColorDefault a real acrylic brush
    ("ScrollBarTrackFill", "AcrylicInAppFillColorDefault"),
    ("ToolTipBackground", "SystemChromeMediumLowColor"),
    ("ToolTipForeground", "SystemControlForegroundBaseHighColor"),
    ("ToolTipBorderBrush", "SystemControlTransientBorderColor"),
];

/// RNW's `s_lightColors` / `s_darkColors`: (name, light `0xAARRGGBB`, dark `0xAARRGGBB`).
const THEME: &[(&str, u32, u32)] = &[
    ("SolidBackgroundFillColorBase", 0xFFF3F3F3, 0xFF202020),
    ("ControlFillColorDefault", 0xB3FFFFFF, 0x0FFFFFFF),
    ("ControlFillColorSecondary", 0x80F9F9F9, 0x15FFFFFF),
    ("ControlFillColorTertiary", 0x4DF9F9F9, 0x08FFFFFF),
    ("ControlFillColorDisabled", 0x4DF9F9F9, 0x0BFFFFFF),
    ("ControlFillColorTransparent", 0x00FFFFFF, 0x00FFFFFF),
    ("ControlStrokeColorDefault", 0x0F000000, 0x12FFFFFF),
    ("ControlStrokeColorSecondary", 0x29000000, 0x18FFFFFF),
    (
        "ControlStrokeColorOnAccentSecondary",
        0x66000000,
        0x23000000,
    ),
    ("TextFillColorPrimary", 0xE4000000, 0xFFFFFFFF),
    ("TextFillColorSecondary", 0x9E000000, 0xC5FFFFFF),
    ("TextFillColorDisabled", 0x5C000000, 0x5DFFFFFF),
    ("ControlAltFillColorTertiary", 0x0F000000, 0x0BFFFFFF),
    ("ControlAltFillColorQuarternary", 0x18000000, 0x12FFFFFF),
    ("ControlAltFillColorDisabled", 0x00FFFFFF, 0x00FFFFFF),
    ("ControlStrongStrokeColorDefault", 0x72000000, 0x8BFFFFFF),
    ("ControlStrongStrokeColorDisabled", 0x37000000, 0x28FFFFFF),
    ("AccentFillColorDisabled", 0x37000000, 0x28FFFFFF),
    ("TextOnAccentFillColorPrimary", 0xFFFFFFFF, 0xFF000000),
    ("TextOnAccentFillColorDisabled", 0xFFFFFFFF, 0x87FFFFFF),
    ("ControlAltFillColorSecondary", 0x06000000, 0x19000000),
    ("SubtleFillColorTransparent", 0x00000000, 0x00000000),
    ("SubtleFillColorSecondary", 0x09000000, 0x0FFFFFFF),
    ("ControlStrongFillColorDefault", 0x72000000, 0x8BFFFFFF),
    ("ControlStrongFillColorDisabled", 0x51000000, 0x3FFFFFFF),
    ("AcrylicInAppFillColorDefault", 0x9EFFFFFF, 0x9E000000),
    ("SystemChromeMediumLowColor", 0xFFF2F2F2, 0xFF2B2B2B),
    (
        "SystemControlForegroundBaseHighColor",
        0xFF000000,
        0xFFFFFFFF,
    ),
    ("SystemControlTransientBorderColor", 0x24000000, 0x5C000000),
    ("FocusVisualPrimary", 0xFF000000, 0xFFFFFFFF),
    // RNW writes the dark blue channel 0x00F, kept as it is.
    ("FocusVisualSecondary", 0x99FFFFFF, 0x9900000F),
];

/// What a resource shows in a high contrast theme (RNW's `s_contrastColors`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum HighContrast {
    Element(i32),
    Fixed(u32),
}

/// RNW's `s_contrastColors`.
const CONTRAST: &[(&str, HighContrast)] = &[
    (
        "SolidBackgroundFillColorBase",
        HighContrast::Element(ELEMENT_WINDOW),
    ),
    (
        "ControlFillColorDefault",
        HighContrast::Element(ELEMENT_BUTTON_FACE),
    ),
    (
        "ControlFillColorSecondary",
        HighContrast::Element(ELEMENT_BUTTON_FACE),
    ),
    (
        "ControlFillColorTertiary",
        HighContrast::Element(ELEMENT_BUTTON_FACE),
    ),
    (
        "ControlFillColorDisabled",
        HighContrast::Element(ELEMENT_BUTTON_FACE),
    ),
    (
        "ControlFillColorTransparent",
        HighContrast::Fixed(0x00FFFFFF),
    ),
    (
        "SubtleFillColorTransparent",
        HighContrast::Fixed(0x00FFFFFF),
    ),
    (
        "ControlStrokeColorDefault",
        HighContrast::Element(ELEMENT_BUTTON_TEXT),
    ),
    (
        "ControlStrokeColorSecondary",
        HighContrast::Element(ELEMENT_BUTTON_TEXT),
    ),
    (
        "ControlStrokeColorOnAccentSecondary",
        HighContrast::Element(ELEMENT_BUTTON_TEXT),
    ),
    (
        "TextFillColorPrimary",
        HighContrast::Element(ELEMENT_WINDOW_TEXT),
    ),
    (
        "TextFillColorSecondary",
        HighContrast::Element(ELEMENT_WINDOW_TEXT),
    ),
    (
        "TextFillColorDisabled",
        HighContrast::Element(ELEMENT_GRAY_TEXT),
    ),
    (
        "ControlAltFillColorTertiary",
        HighContrast::Element(ELEMENT_BUTTON_FACE),
    ),
    (
        "ControlAltFillColorQuarternary",
        HighContrast::Element(ELEMENT_BUTTON_FACE),
    ),
    (
        "ControlAltFillColorDisabled",
        HighContrast::Element(ELEMENT_BUTTON_FACE),
    ),
    (
        "ControlStrongStrokeColorDefault",
        HighContrast::Element(ELEMENT_BUTTON_TEXT),
    ),
    (
        "ControlStrongStrokeColorDisabled",
        HighContrast::Element(ELEMENT_BUTTON_TEXT),
    ),
    (
        "AccentFillColorDisabled",
        HighContrast::Element(ELEMENT_WINDOW),
    ),
    (
        "TextOnAccentFillColorPrimary",
        HighContrast::Element(ELEMENT_WINDOW_TEXT),
    ),
    (
        "TextOnAccentFillColorDisabled",
        HighContrast::Element(ELEMENT_GRAY_TEXT),
    ),
    (
        "ControlAltFillColorSecondary",
        HighContrast::Element(ELEMENT_BUTTON_FACE),
    ),
    (
        "SubtleFillColorSecondary",
        HighContrast::Element(ELEMENT_BUTTON_FACE),
    ),
    (
        "ControlStrongFillColorDefault",
        HighContrast::Element(ELEMENT_BUTTON_FACE),
    ),
    (
        "ControlStrongFillColorDisabled",
        HighContrast::Element(ELEMENT_BUTTON_FACE),
    ),
    (
        "SystemChromeMediumLowColor",
        HighContrast::Element(ELEMENT_BUTTON_FACE),
    ),
    (
        "SystemControlForegroundBaseHighColor",
        HighContrast::Element(ELEMENT_BUTTON_TEXT),
    ),
    (
        "SystemControlTransientBorderColor",
        HighContrast::Element(ELEMENT_BUTTON_TEXT),
    ),
    (
        "FocusVisualPrimary",
        HighContrast::Element(ELEMENT_BUTTON_TEXT),
    ),
    (
        "FocusVisualSecondary",
        HighContrast::Element(ELEMENT_BUTTON_FACE),
    ),
];

fn find<T: Copy>(table: &[(&str, T)], name: &str) -> Option<T> {
    table
        .iter()
        .find(|(key, _)| *key == name)
        .map(|&(_, value)| value)
}

/// `TryGetPlatformColor`: `name` as `0xAARRGGBB` for the theme (`scheme`, `contrast`), reading `UISettings`
/// through `read`. Its order: scaled names, colour types, element types, aliases (followed), then the high contrast
/// table or the light/dark one. `None` for an unknown name or a failed read.
pub(crate) fn resolve(
    name: &str,
    scheme: Scheme,
    contrast: Contrast,
    read: &dyn Fn(Ui) -> Option<u32>,
) -> Option<u32> {
    if let Some(&(_, base, scale)) = SCALED.iter().find(|(key, _, _)| *key == name) {
        let color = resolve(base, scheme, contrast, read)?;
        let alpha = ((color >> 24) as f32 * scale) as u32;
        return Some((alpha << 24) | (color & 0x00FF_FFFF));
    }
    if let Some(n) = find(COLOR_TYPES, name) {
        return read(Ui::ColorType(n));
    }
    if let Some(n) = find(ELEMENT_TYPES, name) {
        return read(Ui::ElementType(n));
    }
    if let Some(target) = find(ALIASES, name) {
        return resolve(target, scheme, contrast, read);
    }
    match contrast {
        Contrast::More => match find(CONTRAST, name)? {
            HighContrast::Element(n) => read(Ui::ElementType(n)),
            HighContrast::Fixed(argb) => Some(argb),
        },
        Contrast::Standard => {
            THEME
                .iter()
                .find(|(key, _, _)| *key == name)
                .map(|&(_, light, dark)| match scheme {
                    Scheme::Light => light,
                    Scheme::Dark => dark,
                })
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A fake `UISettings`: colour type n is 0xFF0000nn, element type n is 0xFF00nn00 (n < 256).
    fn settings(ui: Ui) -> Option<u32> {
        Some(match ui {
            Ui::ColorType(n) => 0xFF00_0000 | n as u32,
            Ui::ElementType(n) => 0xFF00_0000 | ((n as u32 & 0xFF) << 8),
        })
    }

    #[test]
    fn resolve_rows() {
        use Contrast::{More, Standard};
        use Scheme::{Dark, Light};
        // (row name, name, scheme, contrast, expected)
        let rows = [
            (
                "colour type",
                "AccentDark1",
                Light,
                Standard,
                Some(0xFF000004),
            ),
            (
                "element type",
                "Highlight",
                Dark,
                Standard,
                Some(0xFF000600),
            ),
            (
                "scaled alpha",
                "AccentDark1@80",
                Light,
                Standard,
                Some(0xCC000004),
            ),
            (
                "alias to a colour type",
                "AccentFillColorDefault",
                Light,
                Standard,
                Some(0xFF000004),
            ),
            (
                "alias to a scaled name",
                "AccentFillColorSecondary",
                Light,
                Standard,
                Some(0xE5000004),
            ),
            (
                "alias chain",
                "ButtonBorderBrush",
                Light,
                Standard,
                Some(0x29000000),
            ),
            (
                "theme light",
                "TextFillColorPrimary",
                Light,
                Standard,
                Some(0xE4000000),
            ),
            (
                "theme dark",
                "TextFillColorPrimary",
                Dark,
                Standard,
                Some(0xFFFFFFFF),
            ),
            (
                "high contrast element",
                "TextFillColorPrimary",
                Dark,
                More,
                Some(0xFF000C00),
            ),
            (
                "high contrast fixed",
                "SubtleFillColorTransparent",
                Light,
                More,
                Some(0x00FFFFFF),
            ),
            (
                "not in the high contrast table",
                "AcrylicInAppFillColorDefault",
                Light,
                More,
                None,
            ),
            (
                "colour types ignore contrast",
                "Accent",
                Light,
                More,
                Some(0xFF000005),
            ),
            ("unknown", "NotAColour", Light, Standard, None),
        ];
        for (row, name, scheme, contrast, expected) in rows {
            assert_eq!(
                resolve(name, scheme, contrast, &settings),
                expected,
                "{row}"
            );
        }
    }

    #[test]
    fn every_alias_resolves() {
        for (alias, _) in ALIASES {
            for scheme in [Scheme::Light, Scheme::Dark] {
                assert!(
                    resolve(alias, scheme, Contrast::Standard, &settings).is_some(),
                    "{alias} {scheme:?}"
                );
            }
        }
    }

    #[test]
    fn a_failed_read_is_none() {
        let broken = |_: Ui| None;
        assert_eq!(
            resolve("Accent", Scheme::Light, Contrast::Standard, &broken),
            None
        );
        assert_eq!(
            resolve("AccentDark1@90", Scheme::Light, Contrast::Standard, &broken),
            None
        );
    }
}
