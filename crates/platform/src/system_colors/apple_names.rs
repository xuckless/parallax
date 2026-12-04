// Ported from facebook/react-native packages/react-native/React/Base/RCTConvert.mm (`RCTSemanticColorsMap`,
// `RCTColorFromSemanticColorName`) @ v0.88.1 (c30b7f86850d47422637a64c70508e7411dbd8ea), and from
// microsoft/react-native-macos packages/react-native/React/Base/RCTConvert.mm (its `TARGET_OS_OSX` map) @
// react-native-macos@0.83.0 (19f618c032c9f07967281ed5c462dc3259e8e7e1), Objective-C to Rust.
// Copyright (c) Meta Platforms, Inc. and affiliates (react-native-macos ships under the same licence). MIT, see
// third_party/react-native/LICENSE.

//! UIKit's and AppKit's semantic colour names, as React Native maps them to `UIColor` / `NSColor` class selectors,
//! and the rule that picks the selector (or fallback) a name reads. Pure: the shells (`ios.rs`, `macos.rs`) ask the
//! class whether it responds and make the call. To add a name: a row in its map.

/// What a name falls back to when the running OS's class lacks its selector.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Fallback {
    /// None: the selector exists on every supported OS version.
    None,
    /// RCTFallbackARGB: this colour (`0xAARRGGBB`).
    Argb(u32),
    /// RCTFallback: this other selector.
    Selector(&'static str),
}

/// One map row: RN's `@"name" : @{RCTSelector, RCTIndex, RCTFallback / RCTFallbackARGB}`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Entry {
    pub(crate) name: &'static str,
    /// RCTSelector: the class selector when it differs from the name.
    pub(crate) selector: Option<&'static str>,
    /// RCTIndex: the selector returns an array; this is the colour's index in it.
    pub(crate) index: Option<usize>,
    pub(crate) fallback: Fallback,
}

const fn name(name: &'static str) -> Entry {
    Entry {
        name,
        selector: None,
        index: None,
        fallback: Fallback::None,
    }
}

const fn argb(name: &'static str, argb: u32) -> Entry {
    Entry {
        fallback: Fallback::Argb(argb),
        ..self::name(name)
    }
}

const fn or(name: &'static str, fallback: &'static str) -> Entry {
    Entry {
        fallback: Fallback::Selector(fallback),
        ..self::name(name)
    }
}

const fn indexed(
    name: &'static str,
    selector: &'static str,
    index: usize,
    fallback: &'static str,
) -> Entry {
    Entry {
        name,
        selector: Some(selector),
        index: Some(index),
        fallback: Fallback::Selector(fallback),
    }
}

/// RN's iOS map (https://developer.apple.com/documentation/uikit/uicolor/ui_element_colors). The ARGB fallbacks
/// are iOS 13's light values, for an OS without the selector. Added: `tintColor` (iOS 15), the window's tint.
pub(crate) const IOS: &[Entry] = &[
    // Label Colors
    argb("labelColor", 0xff000000),
    argb("secondaryLabelColor", 0x993c3c43),
    argb("tertiaryLabelColor", 0x4c3c3c43),
    argb("quaternaryLabelColor", 0x2d3c3c43),
    // Fill Colors
    argb("systemFillColor", 0x33787880),
    argb("secondarySystemFillColor", 0x28787880),
    argb("tertiarySystemFillColor", 0x1e767680),
    argb("quaternarySystemFillColor", 0x14747480),
    // Text Colors
    argb("placeholderTextColor", 0x4c3c3c43),
    // Standard Content Background Colors
    argb("systemBackgroundColor", 0xffffffff),
    argb("secondarySystemBackgroundColor", 0xfff2f2f7),
    argb("tertiarySystemBackgroundColor", 0xffffffff),
    // Grouped Content Background Colors
    argb("systemGroupedBackgroundColor", 0xfff2f2f7),
    argb("secondarySystemGroupedBackgroundColor", 0xffffffff),
    argb("tertiarySystemGroupedBackgroundColor", 0xfff2f2f7),
    // Separator Colors
    argb("separatorColor", 0x493c3c43),
    argb("opaqueSeparatorColor", 0xffc6c6c8),
    // Link Color
    argb("linkColor", 0xff007aff),
    // Nonadaptable Colors
    name("darkTextColor"),
    name("lightTextColor"),
    // https://developer.apple.com/documentation/uikit/uicolor/standard_colors
    // Adaptable Colors
    name("systemBlueColor"),
    argb("systemBrownColor", 0xffa2845e),
    name("systemCyanColor"),
    name("systemGreenColor"),
    argb("systemIndigoColor", 0xff5856d6),
    name("systemMintColor"),
    name("systemOrangeColor"),
    name("systemPinkColor"),
    name("systemPurpleColor"),
    name("systemRedColor"),
    name("systemTealColor"),
    name("systemYellowColor"),
    // Adaptable Gray Colors
    name("systemGrayColor"),
    argb("systemGray2Color", 0xffaeaeb2),
    argb("systemGray3Color", 0xffc7c7cc),
    argb("systemGray4Color", 0xffd1d1d6),
    argb("systemGray5Color", 0xffe5e5ea),
    argb("systemGray6Color", 0xfff2f2f7),
    // Transparent Color
    argb("clearColor", 0x00000000),
    // Added for Parallax: the tint (iOS 15+), systemBlue before.
    argb("tintColor", 0xff007aff),
];

/// react-native-macos's map (https://developer.apple.com/documentation/appkit/nscolor/ui_element_colors).
pub(crate) const MACOS: &[Entry] = &[
    // Label Colors
    name("labelColor"),
    name("secondaryLabelColor"),
    name("tertiaryLabelColor"),
    name("quaternaryLabelColor"),
    // Text Colors
    name("textColor"),
    name("placeholderTextColor"),
    name("selectedTextColor"),
    name("textBackgroundColor"),
    name("selectedTextBackgroundColor"),
    name("keyboardFocusIndicatorColor"),
    or("unemphasizedSelectedTextColor", "selectedTextColor"),
    or(
        "unemphasizedSelectedTextBackgroundColor",
        "textBackgroundColor",
    ),
    // Content Colors
    name("linkColor"),
    or("separatorColor", "gridColor"),
    or(
        "selectedContentBackgroundColor",
        "alternateSelectedControlColor",
    ),
    or(
        "unemphasizedSelectedContentBackgroundColor",
        "secondarySelectedControlColor",
    ),
    // Menu Colors
    name("selectedMenuItemTextColor"),
    // Table Colors
    name("gridColor"),
    name("headerTextColor"),
    indexed(
        "alternatingEvenContentBackgroundColor",
        "alternatingContentBackgroundColors",
        0,
        "controlAlternatingRowBackgroundColors",
    ),
    indexed(
        "alternatingOddContentBackgroundColor",
        "alternatingContentBackgroundColors",
        1,
        "controlAlternatingRowBackgroundColors",
    ),
    // Control Colors
    or("controlAccentColor", "controlColor"),
    name("controlColor"),
    name("controlBackgroundColor"),
    name("controlTextColor"),
    name("disabledControlTextColor"),
    name("selectedControlColor"),
    name("selectedControlTextColor"),
    name("alternateSelectedControlTextColor"),
    name("scrubberTexturedBackgroundColor"),
    // Window Colors
    name("windowBackgroundColor"),
    name("windowFrameTextColor"),
    name("underPageBackgroundColor"),
    // Highlights and Shadows
    or("findHighlightColor", "highlightColor"),
    name("highlightColor"),
    name("shadowColor"),
    // https://developer.apple.com/documentation/appkit/nscolor/standard_colors
    // Standard Colors
    name("systemBlueColor"),
    name("systemBrownColor"),
    name("systemGrayColor"),
    name("systemGreenColor"),
    name("systemOrangeColor"),
    name("systemPinkColor"),
    name("systemPurpleColor"),
    name("systemRedColor"),
    name("systemYellowColor"),
    // Transparent Color
    name("clearColor"),
];

/// How a name is read on the running OS.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Read {
    /// Call this class selector; take `index` of the array it returns, if given.
    Selector {
        selector: &'static str,
        index: Option<usize>,
    },
    /// The OS lacks the selector: this fixed colour.
    Argb(u32),
}

/// RCTColorFromSemanticColorName with RN's Swift aliases: `name` is a map name, or one without its `Color` suffix
/// (`label` reads `labelColor`). `responds` asks the class whether it has a selector. `None`: not a semantic name,
/// or neither its selector nor its fallback exists (RN asserts there).
pub(crate) fn read(map: &[Entry], name: &str, responds: impl Fn(&str) -> bool) -> Option<Read> {
    let entry = map
        .iter()
        .find(|entry| entry.name == name || entry.name.strip_suffix("Color") == Some(name))?;
    let selector = entry.selector.unwrap_or(entry.name);
    if responds(selector) {
        return Some(Read::Selector {
            selector,
            index: entry.index,
        });
    }
    match entry.fallback {
        Fallback::Argb(argb) => Some(Read::Argb(argb)),
        Fallback::Selector(fallback) if responds(fallback) => Some(Read::Selector {
            selector: fallback,
            index: entry.index,
        }),
        Fallback::Selector(_) | Fallback::None => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_name_ends_in_color() {
        // RN asserts it when building the Swift aliases.
        for entry in IOS.iter().chain(MACOS) {
            assert!(entry.name.ends_with("Color"), "{}", entry.name);
        }
    }

    /// Which selectors the fake class has.
    #[derive(Clone, Copy)]
    enum Class {
        Current,
        Old,
        OldMacos,
    }

    impl Class {
        fn responds(self, selector: &str) -> bool {
            match self {
                Class::Current => true,
                Class::Old => false,
                Class::OldMacos => !matches!(
                    selector,
                    "controlAccentColor" | "alternatingContentBackgroundColors"
                ),
            }
        }
    }

    #[test]
    fn read_rows() {
        let selector = |selector, index| Some(Read::Selector { selector, index });
        // (row name, map, name asked, the class, expected)
        let rows = [
            (
                "objc name",
                IOS,
                "labelColor",
                Class::Current,
                selector("labelColor", None),
            ),
            (
                "swift alias",
                IOS,
                "label",
                Class::Current,
                selector("labelColor", None),
            ),
            ("unknown name", IOS, "notAColor", Class::Current, None),
            (
                "alias needs the suffix rule, not a prefix",
                IOS,
                "labelCol",
                Class::Current,
                None,
            ),
            (
                "old iOS: argb fallback",
                IOS,
                "systemBackgroundColor",
                Class::Old,
                Some(Read::Argb(0xffffffff)),
            ),
            (
                "old iOS, no fallback",
                IOS,
                "systemBlueColor",
                Class::Old,
                None,
            ),
            (
                "macOS 10.13: accent falls back to controlColor",
                MACOS,
                "controlAccentColor",
                Class::OldMacos,
                selector("controlColor", None),
            ),
            (
                "indexed selector",
                MACOS,
                "alternatingOddContentBackgroundColor",
                Class::Current,
                selector("alternatingContentBackgroundColors", Some(1)),
            ),
            (
                "indexed fallback keeps the index",
                MACOS,
                "alternatingEvenContentBackground",
                Class::OldMacos,
                selector("controlAlternatingRowBackgroundColors", Some(0)),
            ),
            (
                "iOS names are not macOS names",
                MACOS,
                "systemBackgroundColor",
                Class::Current,
                None,
            ),
        ];
        for (row, map, name, class, expected) in rows {
            assert_eq!(
                read(map, name, |selector| class.responds(selector)),
                expected,
                "{row}"
            );
        }
    }
}
