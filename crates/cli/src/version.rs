//! `app.version` (else the Cargo package version) → each platform's version fields, as flutter_tools turns pubspec's
//! `version: 1.2.3+4` into `FLUTTER_BUILD_NAME` / `FLUTTER_BUILD_NUMBER`: `flutter_manifest.dart` `buildName` /
//! `buildNumber` split at `+`; `validatedBuildNumberForPlatform` (build_info.dart) cleans the build number per
//! platform; `xcode_build_settings.dart` `parsedBuildNumber` falls back to the build name and
//! `_xcodeBuildSettingsLines` to `1.0.0` / `1`; Android's `versionName` is the build name as is, its `versionCode`
//! the build number unless `android.version_code` is set, else FlutterPlugin.kt's `1`.
//!
//! Ported from flutter/flutter packages/flutter_tools/lib/src/{flutter_manifest.dart,build_info.dart,
//! ios/xcode_build_settings.dart} and packages/flutter_tools/gradle/src/main/kotlin/FlutterPlugin.kt @ 3.50.1.
//! Copyright 2014 The Flutter Authors. BSD-3-Clause, see third_party/flutter/LICENSE.

use crate::error::CliError;

/// Highest `versionCode` Google Play accepts.
pub const HIGHEST_VERSION_CODE: u32 = 2_100_000_000;

/// `buildName`: the version up to `+`. Android's `versionName`.
pub fn build_name(version: &str) -> &str {
    version.split('+').next().unwrap_or(version)
}

/// `buildNumber`: the part after the first `+` (empty after a trailing `+`); `None` without a `+`.
fn build_number(version: &str) -> Option<&str> {
    version.split('+').nth(1)
}

/// (`CFBundleShortVersionString`, `CFBundleVersion`) for iOS and macOS.
pub fn apple(version: &str) -> (String, String) {
    let build_name = build_name(version);
    // Flutter's `parsedBuildNumber` also drops an empty result before falling back; the validator never returns one.
    let build_number = build_number(version)
        .and_then(validated_build_number)
        .or_else(|| validated_build_number(build_name));
    (
        validated_build_name(build_name).unwrap_or_else(|| "1.0.0".into()),
        build_number.unwrap_or_else(|| "1".into()),
    )
}

/// Android's `versionCode`: `explicit` (`android.version_code`) when set, else the version's build number as
/// `validatedBuildNumberForPlatform` cleans it for Android, else FlutterPlugin.kt's fallback `1`. Google Play takes
/// `1..=HIGHEST_VERSION_CODE`.
pub fn version_code(explicit: Option<u32>, version: &str) -> Result<u32, CliError> {
    let code = match (explicit, build_number(version)) {
        (Some(code), _) => u64::from(code),
        (None, Some(number)) => validated_version_code(number),
        (None, None) => 1,
    };
    u32::try_from(code)
        .ok()
        .filter(|code| (1..=HIGHEST_VERSION_CODE).contains(code))
        .ok_or(CliError::VersionCodeOutOfRange {
            version_code: code,
            highest: HIGHEST_VERSION_CODE,
        })
}

/// `validatedBuildNumberForPlatform`, Android branch: see versionCode at
/// https://developer.android.com/studio/publish/versioning. Digits only; nothing left, or 0, is 1. Dart's
/// `int.tryParse` fails past 64 bits, which Flutter also reads as 0.
fn validated_version_code(build_number: &str) -> u64 {
    let digits: String = build_number.chars().filter(char::is_ascii_digit).collect();
    digits.parse::<u64>().unwrap_or(0).max(1)
}

/// `validatedBuildNameForPlatform`, iOS/macOS branch: see CFBundleShortVersionString at
/// https://developer.apple.com/library/archive/documentation/General/Reference/InfoPlistKeyReference/Articles/CoreFoundationKeys.html
fn validated_build_name(build_name: &str) -> Option<String> {
    let mut segments = digit_segments(build_name)?;
    while segments.len() < 3 {
        segments.push("0".into());
    }
    Some(segments.join("."))
}

/// `validatedBuildNumberForPlatform`, iOS/macOS branch: see CFBundleVersion at the same page.
fn validated_build_number(build_number: &str) -> Option<String> {
    let mut segments = digit_segments(build_number)?;
    if segments.is_empty() {
        segments.push("0".into());
    }
    Some(segments.join("."))
}

/// Both validators' shared start: drop `[^\d\.]`, `null` if nothing is left, then the non-empty `.` segments.
fn digit_segments(text: &str) -> Option<Vec<String>> {
    let kept: String = text
        .chars()
        .filter(|c| c.is_ascii_digit() || *c == '.')
        .collect();
    match kept.is_empty() {
        true => None,
        false => Some(
            kept.split('.')
                .filter(|s| !s.is_empty())
                .map(String::from)
                .collect(),
        ),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn validated_build_number_table() {
        // flutter_tools test/general.shard/build_info_test.dart @ 3.50.1, "Validate build number" /
        // "CFBundleVersion for iOS": one row per expect.
        let cases = [
            ("xyz", None),
            ("0.0.1", Some("0.0.1")),
            ("123.xyz", Some("123")),
            ("123.456.xyz", Some("123.456")),
        ];
        for (input, want) in cases {
            assert_eq!(
                validated_build_number(input).as_deref(),
                want,
                "CFBundleVersion for iOS: {input}"
            );
        }
    }

    #[test]
    fn validated_version_code_table() {
        // build_info_test.dart @ 3.50.1, "Validate build number" / "versionCode for Android": one row per expect.
        let cases = [("123.abc+-", 123), ("abc", 1)];
        for (input, want) in cases {
            assert_eq!(
                validated_version_code(input),
                want,
                "versionCode for Android: {input}"
            );
        }
    }

    #[test]
    fn validated_build_name_table() {
        // build_info_test.dart @ 3.50.1, "Validate build name" / "CFBundleShortVersionString for iOS".
        let cases = [
            ("xyz", None),
            ("0.0.1", Some("0.0.1")),
            ("123.456.xyz", Some("123.456.0")),
            ("123.xyz", Some("123.0.0")),
        ];
        for (input, want) in cases {
            assert_eq!(
                validated_build_name(input).as_deref(),
                want,
                "CFBundleShortVersionString for iOS: {input}"
            );
        }
    }

    #[test]
    fn versions_table() {
        // (row name, version, versionName, CFBundleShortVersionString, CFBundleVersion): the split at `+` and the
        // fallbacks around the two validators.
        let cases = [
            ("plain semver", "0.1.10", "0.1.10", "0.1.10", "0.1.10"),
            (
                "build metadata is the build number",
                "1.2.3+45",
                "1.2.3",
                "1.2.3",
                "45",
            ),
            (
                "pre-release letters dropped",
                "0.2.0-beta.1",
                "0.2.0-beta.1",
                "0.2.0.1",
                "0.2.0.1",
            ),
            (
                "build number letters dropped",
                "1.0.0+build.7",
                "1.0.0",
                "1.0.0",
                "7",
            ),
            (
                "letters-only build number falls back to the name",
                "1.0.0+abc",
                "1.0.0",
                "1.0.0",
                "1.0.0",
            ),
            (
                "empty build number falls back to the name",
                "1.0.0+",
                "1.0.0",
                "1.0.0",
                "1.0.0",
            ),
            (
                "second + ends the build number",
                "1.0.0+5+6",
                "1.0.0",
                "1.0.0",
                "5",
            ),
            (
                "short name padded to three segments",
                "2",
                "2",
                "2.0.0",
                "2",
            ),
            ("no digits at all", "abc", "abc", "1.0.0", "1"),
        ];
        for (name, version, android, short, bundle) in cases {
            assert_eq!(
                (build_name(version), apple(version)),
                (android, (short.to_string(), bundle.to_string())),
                "{name}"
            );
        }
    }

    #[test]
    fn version_code_table() {
        // (row name, android.version_code, version, expected versionCode or the error variant)
        type Case<'a> = (&'a str, Option<u32>, &'a str, Result<u32, &'a str>);
        let cases: [Case; 10] = [
            ("build number is the versionCode", None, "1.2.3+45", Ok(45)),
            ("no build number: FlutterPlugin's 1", None, "1.2.3", Ok(1)),
            ("empty build number: 1", None, "1.2.3+", Ok(1)),
            ("android.version_code wins", Some(7), "1.2.3+45", Ok(7)),
            (
                "android.version_code without a build number",
                Some(7),
                "1.2.3",
                Ok(7),
            ),
            ("letters dropped", None, "1.0.0+build.7", Ok(7)),
            ("zero is 1", None, "1.0.0+0", Ok(1)),
            (
                "Play's highest",
                None,
                "1.0.0+2100000000",
                Ok(2_100_000_000),
            ),
            (
                "above Play's limit",
                None,
                "1.0.0+2100000001",
                Err("VersionCodeOutOfRange"),
            ),
            (
                "past 64 bits is 1, as Dart's int.tryParse",
                None,
                "1.0.0+99999999999999999999999",
                Ok(1),
            ),
        ];
        for (name, explicit, version, want) in cases {
            let got = version_code(explicit, version).map_err(|e| e.variant());
            assert_eq!(got, want.map_err(String::from), "{name}");
        }
    }
}
