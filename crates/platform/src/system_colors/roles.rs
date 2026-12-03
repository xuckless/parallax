//! Target → role table: which OS colour fills each neutral role of [`SystemColors`], per light/dark, and the
//! fixed value used when the OS has no colour by that name. To add a role: a [`Role`] variant, a `SystemColors`
//! field, its arm in [`resolve`] and one row in every table (the `every_table_has_each_role_once` test checks).
//! To add a target: a table and its row in [`table`].
//!
//! Fixed values are facts from each OS's public documentation: Android's Material 3 baseline scheme
//! (material-components-android `m3_sys_color_*`, whose `values-v31` maps the dynamic roles to the `system_*`
//! names used here), WinUI's `Common_themeresources_any.xaml` (through react-native-windows' `Theme.cpp`, ported in
//! `windows_names.rs`), libadwaita's named colours, and Apple's documented semantic colours (React Native's
//! `RCTConvert` fallback ARGB values where it has them).

use gpui::{Hsla, Rgba};

use super::{Contrast, Scheme, SystemColors};
use crate::Target;

/// A neutral role of [`SystemColors`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Role {
    Accent,
    AccentText,
    Label,
    SecondaryLabel,
    Background,
    SecondaryBackground,
    Separator,
    Selection,
    Link,
}

/// Where one role's colour comes from in one appearance.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Source {
    /// The OS colour of this name (the target's [`super::system_color`] names), else the fixed `0xAARRGGBB`.
    Os(&'static str, u32),
    /// Always this `0xAARRGGBB`: the OS has no such colour.
    Fixed(u32),
}

/// One role's sources in light and dark appearance.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Row {
    pub(crate) role: Role,
    pub(crate) light: Source,
    pub(crate) dark: Source,
}

const fn row(role: Role, light: Source, dark: Source) -> Row {
    Row { role, light, dark }
}

use Role::*;
use Source::{Fixed, Os};

/// macOS: react-native-macos's `NSColor` names, read under the window's effective appearance.
const MACOS: [Row; 9] = [
    row(
        Accent,
        Os("controlAccentColor", 0xff007aff),
        Os("controlAccentColor", 0xff0a84ff),
    ),
    row(
        AccentText,
        Os("alternateSelectedControlTextColor", 0xffffffff),
        Os("alternateSelectedControlTextColor", 0xffffffff),
    ),
    row(
        Label,
        Os("labelColor", 0xd9000000),
        Os("labelColor", 0xd9ffffff),
    ),
    row(
        SecondaryLabel,
        Os("secondaryLabelColor", 0x80000000),
        Os("secondaryLabelColor", 0x8cffffff),
    ),
    row(
        Background,
        Os("windowBackgroundColor", 0xffececec),
        Os("windowBackgroundColor", 0xff323232),
    ),
    row(
        SecondaryBackground,
        Os("controlBackgroundColor", 0xffffffff),
        Os("controlBackgroundColor", 0xff1e1e1e),
    ),
    row(
        Separator,
        Os("separatorColor", 0x1a000000),
        Os("separatorColor", 0x1affffff),
    ),
    row(
        Selection,
        Os("selectedContentBackgroundColor", 0xff0064e1),
        Os("selectedContentBackgroundColor", 0xff0059d1),
    ),
    row(
        Link,
        Os("linkColor", 0xff0068da),
        Os("linkColor", 0xff419cff),
    ),
];

/// iOS: React Native's `UIColor` semantic names, resolved with the window's trait collection.
const IOS: [Row; 9] = [
    row(
        Accent,
        Os("tintColor", 0xff007aff),
        Os("tintColor", 0xff0a84ff),
    ),
    row(AccentText, Fixed(0xffffffff), Fixed(0xffffffff)),
    row(
        Label,
        Os("labelColor", 0xff000000),
        Os("labelColor", 0xffffffff),
    ),
    row(
        SecondaryLabel,
        Os("secondaryLabelColor", 0x993c3c43),
        Os("secondaryLabelColor", 0x99ebebf5),
    ),
    row(
        Background,
        Os("systemBackgroundColor", 0xffffffff),
        Os("systemBackgroundColor", 0xff000000),
    ),
    row(
        SecondaryBackground,
        Os("secondarySystemBackgroundColor", 0xfff2f2f7),
        Os("secondarySystemBackgroundColor", 0xff1c1c1e),
    ),
    row(
        Separator,
        Os("separatorColor", 0x493c3c43),
        Os("separatorColor", 0x99545458),
    ),
    row(
        Selection,
        Os("tintColor", 0xff007aff),
        Os("tintColor", 0xff0a84ff),
    ),
    row(
        Link,
        Os("linkColor", 0xff007aff),
        Os("linkColor", 0xff0984ff),
    ),
];

/// Android: Material 3's dynamic roles as Android 12+ colour resources (`ColorPropConverter` paths); before API
/// 31 those names do not exist and the baseline scheme stands in.
const ANDROID: [Row; 9] = [
    row(
        Accent,
        Os("@android:color/system_accent1_600", 0xff6750a4),
        Os("@android:color/system_accent1_200", 0xffd0bcff),
    ),
    row(
        AccentText,
        Os("@android:color/system_accent1_0", 0xffffffff),
        Os("@android:color/system_accent1_800", 0xff381e72),
    ),
    row(
        Label,
        Os("@android:color/system_neutral1_900", 0xff1c1b1f),
        Os("@android:color/system_neutral1_100", 0xffe6e1e5),
    ),
    row(
        SecondaryLabel,
        Os("@android:color/system_neutral2_700", 0xff49454f),
        Os("@android:color/system_neutral2_200", 0xffcac4d0),
    ),
    row(
        Background,
        Os("@android:color/system_neutral1_10", 0xfffffbfe),
        Os("@android:color/system_neutral1_900", 0xff1c1b1f),
    ),
    row(
        SecondaryBackground,
        Os("@android:color/system_neutral2_100", 0xffe7e0ec),
        Os("@android:color/system_neutral2_700", 0xff49454f),
    ),
    row(
        Separator,
        Os("@android:color/system_neutral2_200", 0xffcac4d0),
        Os("@android:color/system_neutral2_700", 0xff49454f),
    ),
    row(
        Selection,
        Os("@android:color/system_accent2_100", 0xffe8def8),
        Os("@android:color/system_accent2_700", 0xff4a4458),
    ),
    row(
        Link,
        Os("@android:color/system_accent1_600", 0xff6750a4),
        Os("@android:color/system_accent1_200", 0xffd0bcff),
    ),
];

/// Windows: WinUI's theme resources through react-native-windows' resolver (`windows_names.rs`): the accent ramp
/// from `UISettings`, the rest WinUI's fixed values, high contrast `UIElementColor`s.
const WINDOWS: [Row; 9] = [
    row(
        Accent,
        Os("AccentFillColorDefault", 0xff005fb8),
        Os("AccentLight2", 0xff60cdff),
    ),
    row(
        AccentText,
        Os("TextOnAccentFillColorPrimary", 0xffffffff),
        Os("TextOnAccentFillColorPrimary", 0xff000000),
    ),
    row(
        Label,
        Os("TextFillColorPrimary", 0xe4000000),
        Os("TextFillColorPrimary", 0xffffffff),
    ),
    row(
        SecondaryLabel,
        Os("TextFillColorSecondary", 0x9e000000),
        Os("TextFillColorSecondary", 0xc5ffffff),
    ),
    row(
        Background,
        Os("SolidBackgroundFillColorBase", 0xfff3f3f3),
        Os("SolidBackgroundFillColorBase", 0xff202020),
    ),
    row(
        SecondaryBackground,
        Os("SystemChromeMediumLowColor", 0xfff2f2f2),
        Os("SystemChromeMediumLowColor", 0xff2b2b2b),
    ),
    row(
        Separator,
        Os("ControlStrokeColorDefault", 0x0f000000),
        Os("ControlStrokeColorDefault", 0x12ffffff),
    ),
    row(
        Selection,
        Os("AccentFillColorDefault", 0xff005fb8),
        Os("AccentLight2", 0xff60cdff),
    ),
    row(
        Link,
        Os("AccentDark2", 0xff003e92),
        Os("AccentLight3", 0xff99ebff),
    ),
];

/// Linux: the desktop portal gives only the accent; the rest are libadwaita's named colours.
const LINUX: [Row; 9] = [
    row(
        Accent,
        Os("accent-color", 0xff3584e4),
        Os("accent-color", 0xff3584e4),
    ),
    row(AccentText, Fixed(0xffffffff), Fixed(0xffffffff)),
    row(Label, Fixed(0xcc000006), Fixed(0xffffffff)),
    row(SecondaryLabel, Fixed(0x70000006), Fixed(0x8cffffff)),
    row(Background, Fixed(0xfffafafb), Fixed(0xff222226)),
    row(SecondaryBackground, Fixed(0xffffffff), Fixed(0xff1d1d20)),
    row(Separator, Fixed(0x26000006), Fixed(0x26ffffff)),
    row(
        Selection,
        Os("accent-color", 0xff3584e4),
        Os("accent-color", 0xff3584e4),
    ),
    row(Link, Fixed(0xff1c71d8), Fixed(0xff78aeed)),
];

/// The web: CSS system colours, read from a probe element in the window's colour scheme.
const WEB: [Row; 9] = [
    row(
        Accent,
        Os("AccentColor", 0xff0075ff),
        Os("AccentColor", 0xff99c8ff),
    ),
    row(
        AccentText,
        Os("AccentColorText", 0xffffffff),
        Os("AccentColorText", 0xff000000),
    ),
    row(
        Label,
        Os("CanvasText", 0xff000000),
        Os("CanvasText", 0xffffffff),
    ),
    row(
        SecondaryLabel,
        Os("GrayText", 0xff808080),
        Os("GrayText", 0xff808080),
    ),
    row(
        Background,
        Os("Canvas", 0xffffffff),
        Os("Canvas", 0xff121212),
    ),
    row(
        SecondaryBackground,
        Os("ButtonFace", 0xffefefef),
        Os("ButtonFace", 0xff6b6b6b),
    ),
    row(
        Separator,
        Os("ButtonBorder", 0xff767676),
        Os("ButtonBorder", 0xff6b6b6b),
    ),
    row(
        Selection,
        Os("Highlight", 0xffb4d5fe),
        Os("Highlight", 0xff3f638b),
    ),
    row(Link, Os("LinkText", 0xff0000ee), Os("LinkText", 0xff9e9eff)),
];

/// The target's table. A build with no target (none has `CURRENT_TARGET`) uses Linux's fixed values.
pub(crate) fn table(target: Option<Target>) -> &'static [Row; 9] {
    match target {
        Some(Target::MacOs) => &MACOS,
        Some(Target::Ios) => &IOS,
        Some(Target::Android) => &ANDROID,
        Some(Target::Windows) => &WINDOWS,
        Some(Target::Linux) | None => &LINUX,
        Some(Target::Web) => &WEB,
    }
}

/// `0xAARRGGBB` → GPUI's colour.
pub(crate) fn argb(argb: u32) -> Hsla {
    Hsla::from(Rgba {
        r: ((argb >> 16) & 0xff) as f32 / 255.,
        g: ((argb >> 8) & 0xff) as f32 / 255.,
        b: (argb & 0xff) as f32 / 255.,
        a: (argb >> 24) as f32 / 255.,
    })
}

/// The snapshot for `scheme`: each row's OS name through `read`, its fixed value when `read` has none.
pub(crate) fn resolve(
    rows: &[Row; 9],
    scheme: Scheme,
    contrast: Contrast,
    read: impl Fn(&str) -> Option<Hsla>,
) -> SystemColors {
    let color = |role: Role| -> Hsla {
        let source = rows
            .iter()
            .find(|row| row.role == role)
            .map(|row| match scheme {
                Scheme::Light => row.light,
                Scheme::Dark => row.dark,
            });
        match source {
            Some(Os(name, fixed)) => read(name).unwrap_or_else(|| argb(fixed)),
            Some(Fixed(fixed)) => argb(fixed),
            // Impossible by construction: every table has each role (`every_table_has_each_role_once`).
            None => argb(0),
        }
    };
    SystemColors {
        accent: color(Accent),
        accent_text: color(AccentText),
        label: color(Label),
        secondary_label: color(SecondaryLabel),
        background: color(Background),
        secondary_background: color(SecondaryBackground),
        separator: color(Separator),
        selection: color(Selection),
        link: color(Link),
        contrast,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const ROLES: [Role; 9] = [
        Accent,
        AccentText,
        Label,
        SecondaryLabel,
        Background,
        SecondaryBackground,
        Separator,
        Selection,
        Link,
    ];

    const TARGETS: [Target; 6] = [
        Target::MacOs,
        Target::Windows,
        Target::Linux,
        Target::Web,
        Target::Ios,
        Target::Android,
    ];

    #[test]
    fn every_table_has_each_role_once() {
        for target in TARGETS {
            let rows = table(Some(target));
            for role in ROLES {
                let count = rows.iter().filter(|row| row.role == role).count();
                assert_eq!(count, 1, "{target:?} {role:?}");
            }
        }
    }

    #[test]
    fn argb_rows() {
        // (row name, 0xAARRGGBB, expected rgba)
        let rows = [
            ("opaque white", 0xffffffff, (1., 1., 1., 1.)),
            ("transparent", 0x00000000, (0., 0., 0., 0.)),
            ("half black", 0x80000000, (0., 0., 0., 128. / 255.)),
            ("channels in order", 0xff336699, (0.2, 0.4, 0.6, 1.)),
        ];
        for (name, value, (r, g, b, a)) in rows {
            let rgba = argb(value).to_rgb();
            for (got, want) in [(rgba.r, r), (rgba.g, g), (rgba.b, b), (rgba.a, a)] {
                assert!((got - want).abs() < 1e-3, "{name}: {rgba:?}");
            }
        }
    }

    #[test]
    fn resolve_rows() {
        let blue = argb(0xff0000ff);
        // (row name, target, scheme, what the OS answers, expected accent)
        let rows = [
            (
                "macOS accent read",
                Target::MacOs,
                Scheme::Light,
                Some(blue),
                blue,
            ),
            (
                "macOS accent fallback light",
                Target::MacOs,
                Scheme::Light,
                None,
                argb(0xff007aff),
            ),
            (
                "macOS accent fallback dark",
                Target::MacOs,
                Scheme::Dark,
                None,
                argb(0xff0a84ff),
            ),
            (
                "Android API 28-30: baseline primary",
                Target::Android,
                Scheme::Light,
                None,
                argb(0xff6750a4),
            ),
            (
                "Windows dark accent fallback",
                Target::Windows,
                Scheme::Dark,
                None,
                argb(0xff60cdff),
            ),
            (
                "Linux portal accent",
                Target::Linux,
                Scheme::Dark,
                Some(blue),
                blue,
            ),
            (
                "Linux no portal: Adwaita blue",
                Target::Linux,
                Scheme::Light,
                None,
                argb(0xff3584e4),
            ),
            (
                "web AccentColor",
                Target::Web,
                Scheme::Light,
                Some(blue),
                blue,
            ),
        ];
        for (name, target, scheme, answer, expected) in rows {
            let colors = resolve(table(Some(target)), scheme, Contrast::Standard, |_| answer);
            assert_eq!(colors.accent, expected, "{name}");
        }
    }

    #[test]
    fn fixed_rows_ignore_the_os_and_each_scheme_reads_its_own_name() {
        let asked = std::cell::RefCell::new(Vec::new());
        let read = |name: &str| {
            asked.borrow_mut().push(name.to_string());
            None
        };
        let colors = resolve(
            table(Some(Target::Linux)),
            Scheme::Dark,
            Contrast::More,
            read,
        );
        assert_eq!(
            colors.label,
            argb(0xffffffff),
            "Linux label is libadwaita's dark fg"
        );
        assert_eq!(colors.contrast, Contrast::More, "contrast passes through");
        assert_eq!(
            *asked.borrow(),
            ["accent-color", "accent-color"],
            "only the accent and selection rows ask the portal"
        );
        asked.borrow_mut().clear();
        resolve(
            table(Some(Target::Android)),
            Scheme::Dark,
            Contrast::Standard,
            read,
        );
        assert_eq!(
            asked.borrow()[0],
            "@android:color/system_accent1_200",
            "dark reads the dark name"
        );
    }
}
