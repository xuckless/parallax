//! `parallax.toml`: the app's declarative build description. Reference: docs/cli.md; per-target tables in
//! docs/cli-android-release.md, docs/cli-ios.md, docs/cli-web.md and docs/cli-desktop.md.
//!
//! No ported code: the one value from Flutter it held, FlutterPlugin.kt's `versionCode` fallback, is in version.rs
//! with its header. `[android.release]` and the passwords' env vars are Parallax's own.

use std::path::PathBuf;

use serde::Deserialize;

use crate::android::{ABIS, Abi};
use crate::error::CliError;
use crate::macos::{ARCHS, Arch};
use crate::version;

/// Lowest `min_sdk` Parallax supports (AGENTS.md, Minimum OS: Android API 28).
const LOWEST_MIN_SDK: u32 = 28;

/// Lowest `ios.min_ios` major version Parallax supports (AGENTS.md, Minimum OS: iOS 17).
const LOWEST_MIN_IOS: u32 = 17;

// The `*_DEFAULTS` tables hold every default that is a value. A key whose default is "none" (app.icon, app.version,
// android.version_code, ios.team, web.title, web.index, web.assets) has no row: its field comment in `Config` and its
// target's doc say what none means. `[app]` has no value defaults.

/// `[android]` defaults. To add a key: add it here, to `AndroidToml`, `Android` and docs/cli-android.md.
const ANDROID_DEFAULTS: AndroidDefaults = AndroidDefaults {
    min_sdk: 28,
    target_sdk: 35,
    abis: &["arm64-v8a", "x86_64"],
};

struct AndroidDefaults {
    min_sdk: u32,
    target_sdk: u32,
    abis: &'static [&'static str],
}

/// `[ios]` defaults. To add a key: add it here, to `IosToml`, `Ios` and docs/cli-ios.md.
const IOS_DEFAULTS: IosDefaults = IosDefaults { min_ios: "17.0" };

struct IosDefaults {
    min_ios: &'static str,
}

/// `[web]` defaults. To add a key: add it here, to `WebToml`, `Web` and docs/cli-web.md.
const WEB_DEFAULTS: WebDefaults = WebDefaults {
    // The page behind the canvas until GPUI's first frame, and the manifest's colours.
    background: "#ffffff",
};

struct WebDefaults {
    background: &'static str,
}

/// `[macos]` defaults. To add a key: add it here, to `MacosToml`, `Macos` and docs/cli-desktop.md.
const MACOS_DEFAULTS: MacosDefaults = MacosDefaults {
    // AppKit's emulation (tap → click, pan → scroll) unless the app opts into raw touches
    // (docs/desktop-touch-macos-emulation.md).
    touch_native: false,
    archs: &["arm64"],
    // Ad-hoc signature, so the bundle launches without Gatekeeper's "damaged" prompt.
    codesign: true,
    dmg: false,
};

struct MacosDefaults {
    touch_native: bool,
    archs: &'static [&'static str],
    codesign: bool,
    dmg: bool,
}

/// `parallax.toml` as written; `None` means "take the default".
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct ConfigToml {
    app: AppToml,
    #[serde(default)]
    android: AndroidToml,
    #[serde(default)]
    ios: IosToml,
    #[serde(default)]
    web: WebToml,
    #[serde(default)]
    macos: MacosToml,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct AppToml {
    name: String,
    id: String,
    icon: Option<String>,
    version: Option<String>,
}

#[derive(Deserialize, Default)]
#[serde(deny_unknown_fields)]
struct AndroidToml {
    min_sdk: Option<u32>,
    target_sdk: Option<u32>,
    abis: Option<Vec<String>>,
    version_code: Option<u32>,
    release: Option<ReleaseToml>,
}

/// `[android.release]`: the upload key. Passwords never go here (docs/cli-android-release.md).
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct ReleaseToml {
    keystore: Option<String>,
    key_alias: Option<String>,
}

#[derive(Deserialize, Default)]
#[serde(deny_unknown_fields)]
struct IosToml {
    min_ios: Option<String>,
    team: Option<String>,
}

#[derive(Deserialize, Default)]
#[serde(deny_unknown_fields)]
struct WebToml {
    title: Option<String>,
    background: Option<String>,
    index: Option<String>,
    assets: Option<Vec<String>>,
}

#[derive(Deserialize, Default)]
#[serde(deny_unknown_fields)]
struct MacosToml {
    touch_native: Option<bool>,
    archs: Option<Vec<String>>,
    codesign: Option<bool>,
    signing_identity: Option<String>,
    entitlements: Option<String>,
    notarize: Option<NotarizeToml>,
    dmg: Option<bool>,
}

/// `[macos] notarize = { keychain_profile = "…" }`: the name of a notarytool keychain profile, never credentials
/// (docs/cli-desktop.md).
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct NotarizeToml {
    keychain_profile: Option<String>,
}

/// `parallax.toml` with defaults filled in and every value checked.
#[derive(Debug, PartialEq)]
pub struct Config {
    /// Label shown under the launcher icon.
    pub name: String,
    /// Android application id (also the Gradle namespace) and Apple bundle id.
    pub id: String,
    /// App icon SVG, relative to `parallax.toml`; `None` → each platform's default icon.
    pub icon: Option<PathBuf>,
    /// `app.version`; `None` → the Cargo package version (`Config::version`).
    pub version: Option<String>,
    pub android: Android,
    pub ios: Ios,
    pub web: Web,
    pub macos: Macos,
}

#[derive(Debug, PartialEq)]
pub struct Android {
    pub min_sdk: u32,
    /// Also the `compileSdk`.
    pub target_sdk: u32,
    pub abis: Vec<&'static Abi>,
    /// `versionCode`; `None` → `app.version`'s build number, else 1 (`version::version_code`).
    pub version_code: Option<u32>,
    /// The key release builds are signed with; `None` until `[android.release]` is set.
    pub release: Option<ReleaseKey>,
}

#[derive(Debug, PartialEq)]
pub struct ReleaseKey {
    /// Keystore file, relative to `parallax.toml`.
    pub keystore: PathBuf,
    pub key_alias: String,
}

#[derive(Debug, PartialEq)]
pub struct Ios {
    /// `IPHONEOS_DEPLOYMENT_TARGET`, e.g. `17.0`.
    pub min_ios: String,
    /// Apple Developer team id (`DEVELOPMENT_TEAM`). Xcode signs device builds for it with the account signed in to
    /// Xcode; `parallax.toml` holds only the id, never credentials. `None` → simulator runs and unsigned device
    /// builds only.
    pub team: Option<String>,
}

#[derive(Debug, PartialEq)]
pub struct Web {
    /// The page's `<title>` and the web app manifest's name; `web.title`, else `app.name`.
    pub title: String,
    /// `#rgb` or `#rrggbb`.
    pub background: String,
    /// The app's own host page, relative to `parallax.toml`; `None` → cargo-parallax's templates/web/index.html.
    pub index: Option<PathBuf>,
    /// Files copied next to `index.html`, relative to `parallax.toml`; none by default.
    pub assets: Vec<PathBuf>,
}

#[derive(Debug, PartialEq)]
pub struct Macos {
    /// `NSIsTouchNative` in Info.plist: touches reach GPUI only as `TouchEvent`s, AppKit makes no mouse copies.
    pub touch_native: bool,
    /// One arch is copied into the bundle; several are joined with `lipo` into a universal binary.
    pub archs: Vec<&'static Arch>,
    /// How the finished bundle is signed (macos_sign.rs).
    pub sign: Sign,
    /// `macos.notarize.keychain_profile`: every `build macos` notarizes with this notarytool keychain profile.
    pub notarize: Option<String>,
    /// `build macos` also packs the bundle into `<app.name>.dmg`.
    pub dmg: bool,
}

/// The bundle's signature: one mode, from `macos.codesign` and `macos.signing_identity`.
#[derive(Debug, PartialEq)]
pub enum Sign {
    /// `codesign = false`.
    Unsigned,
    /// The default: `codesign --sign -`, trusted on this Mac only.
    AdHoc,
    /// `signing_identity`: a Developer ID certificate in the developer's own keychain, passed to codesign by name.
    /// Hardened runtime and a secure timestamp; `entitlements` relative to parallax.toml, none by default (GPUI
    /// needs none).
    DeveloperId {
        identity: String,
        entitlements: Option<PathBuf>,
    },
}

/// Names from `parallax.toml` (else `defaults`) looked up in a target's table by `name`; an empty list is `empty`.
fn lookup<T>(
    names: Option<Vec<String>>,
    defaults: &[&str],
    table: &'static [T],
    name: fn(&T) -> &str,
    empty: CliError,
    unknown: fn(String) -> CliError,
) -> Result<Vec<&'static T>, CliError> {
    let names = names.unwrap_or_else(|| defaults.iter().map(|s| s.to_string()).collect());
    if names.is_empty() {
        return Err(empty);
    }
    names
        .into_iter()
        .map(|n| table.iter().find(|row| name(row) == n).ok_or(unknown(n)))
        .collect()
}

impl Config {
    pub fn parse(text: &str) -> Result<Config, CliError> {
        // Passwords first, before toml's own errors, which quote the offending line.
        let table: toml::Table = toml::from_str(text).map_err(|e| syntax_error(text, e))?;
        if let Some(key) = password_key(&table, "") {
            return Err(CliError::PasswordInConfig(key));
        }
        let raw: ConfigToml = toml::from_str(text).map_err(|e| syntax_error(text, e))?;
        if !is_application_id(&raw.app.id) {
            return Err(CliError::BadAppId(raw.app.id));
        }
        let version = raw.app.version;
        if version.as_deref() == Some("") {
            return Err(CliError::EmptyVersion);
        }

        let min_sdk = raw.android.min_sdk.unwrap_or(ANDROID_DEFAULTS.min_sdk);
        let target_sdk = raw
            .android
            .target_sdk
            .unwrap_or(ANDROID_DEFAULTS.target_sdk);
        if min_sdk < LOWEST_MIN_SDK {
            return Err(CliError::MinSdkTooLow {
                min_sdk,
                lowest: LOWEST_MIN_SDK,
            });
        }
        if target_sdk < min_sdk {
            return Err(CliError::TargetBelowMin {
                min_sdk,
                target_sdk,
            });
        }
        let abis = lookup(
            raw.android.abis,
            ANDROID_DEFAULTS.abis,
            &ABIS,
            |a| a.name,
            CliError::NoAbis,
            CliError::UnknownAbi,
        )?;
        let version_code = raw.android.version_code;
        if let Some(code) = version_code {
            // Checked here too, so a bad value fails before any build.
            version::version_code(Some(code), "")?;
        }
        let release = match raw.android.release {
            None => None,
            Some(release) => Some(ReleaseKey {
                keystore: PathBuf::from(
                    release
                        .keystore
                        .ok_or(CliError::ReleaseKeyIncomplete("keystore"))?,
                ),
                key_alias: release
                    .key_alias
                    .ok_or(CliError::ReleaseKeyIncomplete("key_alias"))?,
            }),
        };

        let min_ios = raw
            .ios
            .min_ios
            .unwrap_or_else(|| IOS_DEFAULTS.min_ios.to_string());
        match ios_major(&min_ios) {
            None => return Err(CliError::BadMinIos(min_ios)),
            Some(major) if major < LOWEST_MIN_IOS => {
                return Err(CliError::MinIosTooLow {
                    min_ios,
                    lowest: LOWEST_MIN_IOS,
                });
            }
            Some(_) => {}
        }
        let team = raw.ios.team;
        if let Some(team) = team.as_ref().filter(|t| !is_team_id(t)) {
            return Err(CliError::BadTeam(team.clone()));
        }

        let background = raw
            .web
            .background
            .unwrap_or_else(|| WEB_DEFAULTS.background.into());
        if !is_hex_colour(&background) {
            return Err(CliError::BadColour(background));
        }
        let web = Web {
            title: raw.web.title.unwrap_or_else(|| raw.app.name.clone()),
            background,
            index: raw.web.index.map(PathBuf::from),
            assets: raw
                .web
                .assets
                .unwrap_or_default()
                .into_iter()
                .map(PathBuf::from)
                .collect(),
        };

        let archs = lookup(
            raw.macos.archs,
            MACOS_DEFAULTS.archs,
            &ARCHS,
            |a| a.name,
            CliError::NoArchs,
            CliError::UnknownArch,
        )?;

        let sign = match (
            raw.macos.codesign.unwrap_or(MACOS_DEFAULTS.codesign),
            raw.macos.signing_identity,
            raw.macos.entitlements,
        ) {
            (false, Some(_), _) => return Err(CliError::SignConflict),
            (_, None, Some(_)) => return Err(CliError::EntitlementsNeedIdentity),
            (true, Some(identity), _) if identity.is_empty() || identity == "-" => {
                return Err(CliError::BadSigningIdentity(identity));
            }
            (true, Some(identity), entitlements) => Sign::DeveloperId {
                identity,
                entitlements: entitlements.map(PathBuf::from),
            },
            (true, None, None) => Sign::AdHoc,
            (false, None, None) => Sign::Unsigned,
        };
        let notarize = match raw.macos.notarize.map(|n| n.keychain_profile) {
            None => None,
            Some(None) => return Err(CliError::NoKeychainProfile),
            Some(Some(profile)) if profile.is_empty() => return Err(CliError::NoKeychainProfile),
            Some(Some(profile)) => Some(profile),
        };
        if notarize.is_some() && !matches!(sign, Sign::DeveloperId { .. }) {
            return Err(CliError::NotarizeNeedsIdentity);
        }

        Ok(Config {
            name: raw.app.name,
            id: raw.app.id,
            icon: raw.app.icon.map(PathBuf::from),
            version,
            android: Android {
                min_sdk,
                target_sdk,
                abis,
                version_code,
                release,
            },
            ios: Ios { min_ios, team },
            web,
            macos: Macos {
                touch_native: raw
                    .macos
                    .touch_native
                    .unwrap_or(MACOS_DEFAULTS.touch_native),
                archs,
                sign,
                notarize,
                dmg: raw.macos.dmg.unwrap_or(MACOS_DEFAULTS.dmg),
            },
        })
    }

    /// `app.version`, else `package_version` (the Cargo package's): what every platform's version fields come from
    /// (version.rs).
    pub fn version<'a>(&'a self, package_version: &'a str) -> &'a str {
        self.version.as_deref().unwrap_or(package_version)
    }
}

/// toml's error quotes the line it fails on; when the file mentions a password anywhere, only the message and line
/// number are shown, so a password typed into parallax.toml never reaches the terminal or a CI log.
fn syntax_error(text: &str, error: toml::de::Error) -> CliError {
    match text.to_ascii_lowercase().contains("password") {
        false => CliError::ConfigSyntax(error.to_string()),
        true => {
            let before = error
                .span()
                .and_then(|span| text.get(..span.start))
                .unwrap_or("");
            let line = before.matches('\n').count() + 1;
            CliError::ConfigSyntax(format!("line {line}: {}", error.message()))
        }
    }
}

/// The dotted path of the first key, in any table, whose name holds `password` (any case).
fn password_key(table: &toml::Table, at: &str) -> Option<String> {
    table.iter().find_map(|(key, value)| {
        let path = match at {
            "" => key.clone(),
            at => format!("{at}.{key}"),
        };
        if key.to_ascii_lowercase().contains("password") {
            return Some(path);
        }
        match value {
            toml::Value::Table(table) => password_key(table, &path),
            toml::Value::Array(items) => items.iter().find_map(|item| match item {
                toml::Value::Table(table) => password_key(table, &path),
                _ => None,
            }),
            _ => None,
        }
    })
}

/// The major version of `17`, `17.0` or `17.0.1`; `None` if the string is not an iOS version.
fn ios_major(version: &str) -> Option<u32> {
    let parts: Vec<&str> = version.split('.').collect();
    let numeric = |p: &&str| !p.is_empty() && p.chars().all(|c| c.is_ascii_digit());
    match parts.len() <= 3 && parts.iter().all(numeric) {
        true => parts[0].parse().ok(),
        false => None,
    }
}

/// Apple team ids are ten upper-case letters and digits (developer.apple.com → Account → Membership details).
fn is_team_id(team: &str) -> bool {
    team.len() == 10
        && team
            .chars()
            .all(|c| c.is_ascii_uppercase() || c.is_ascii_digit())
}

/// CSS hex colour: `#` then 3 or 6 hex digits (it lands in CSS and the manifest unescaped).
fn is_hex_colour(colour: &str) -> bool {
    colour.strip_prefix('#').is_some_and(|hex| {
        [3, 6].contains(&hex.len()) && hex.chars().all(|c| c.is_ascii_hexdigit())
    })
}

/// Android's rule: two or more dot-separated segments, each a letter followed by letters, digits or `_`.
fn is_application_id(id: &str) -> bool {
    let segments: Vec<&str> = id.split('.').collect();
    segments.len() >= 2
        && segments.iter().all(|s| {
            s.starts_with(|c: char| c.is_ascii_alphabetic())
                && s.chars().all(|c| c.is_ascii_alphanumeric() || c == '_')
        })
}

#[cfg(test)]
mod tests {
    use super::*;

    const ARM64: &Abi = &ABIS[0];
    const ARMV7: &Abi = &ABIS[1];
    const X86: &Abi = &ABIS[2];
    const X86_64: &Abi = &ABIS[3];
    const ARM64_MAC: &Arch = &ARCHS[0];
    const X86_64_MAC: &Arch = &ARCHS[1];

    fn config(min_sdk: u32, target_sdk: u32, abis: &[&'static Abi]) -> Config {
        Config {
            name: "Hello".into(),
            id: "io.github.xuckless.parallax.hello".into(),
            icon: None,
            version: None,
            android: Android {
                min_sdk,
                target_sdk,
                abis: abis.to_vec(),
                version_code: None,
                release: None,
            },
            ios: Ios {
                min_ios: "17.0".into(),
                team: None,
            },
            web: web("Hello", "#ffffff"),
            macos: macos(false, &[ARM64_MAC], true),
        }
    }

    fn ios(min_ios: &str, team: Option<&str>) -> Config {
        Config {
            ios: Ios {
                min_ios: min_ios.into(),
                team: team.map(String::from),
            },
            ..config(28, 35, &[ARM64, X86_64])
        }
    }

    fn web(title: &str, background: &str) -> Web {
        Web {
            title: title.into(),
            background: background.into(),
            index: None,
            assets: Vec::new(),
        }
    }

    fn macos(touch_native: bool, archs: &[&'static Arch], codesign: bool) -> Macos {
        Macos {
            touch_native,
            archs: archs.to_vec(),
            sign: if codesign {
                Sign::AdHoc
            } else {
                Sign::Unsigned
            },
            notarize: None,
            dmg: false,
        }
    }

    const DEV_ID: &str = "Developer ID Application: Jane Doe (ABCDE12345)";

    /// `[macos]` signed with `DEV_ID`, the rest default.
    fn developer_id(entitlements: Option<&str>, notarize: Option<&str>, dmg: bool) -> Config {
        Config {
            macos: Macos {
                sign: Sign::DeveloperId {
                    identity: DEV_ID.into(),
                    entitlements: entitlements.map(PathBuf::from),
                },
                notarize: notarize.map(String::from),
                dmg,
                ..macos(false, &[ARM64_MAC], true)
            },
            ..config(28, 35, &[ARM64, X86_64])
        }
    }

    const APP: &str = "[app]\nname = \"Hello\"\nid = \"io.github.xuckless.parallax.hello\"\n";

    #[test]
    fn parse_table() {
        let cases: Vec<(&str, String, Result<Config, &str>)> = vec![
            (
                "defaults when [android] is absent",
                APP.into(),
                Ok(config(28, 35, &[ARM64, X86_64])),
            ),
            (
                "every key set",
                format!(
                    "{APP}[android]\nmin_sdk = 30\ntarget_sdk = 36\nabis = [\"x86_64\", \"armeabi-v7a\", \"x86\"]\n"
                ),
                Ok(config(30, 36, &[X86_64, ARMV7, X86])),
            ),
            (
                "one key set, rest default",
                format!("{APP}[android]\ntarget_sdk = 36\n"),
                Ok(config(28, 36, &[ARM64, X86_64])),
            ),
            (
                "icon set",
                format!("{APP}icon = \"../../assets/icon.svg\"\n"),
                Ok(Config {
                    icon: Some("../../assets/icon.svg".into()),
                    ..config(28, 35, &[ARM64, X86_64])
                }),
            ),
            (
                "icon not a string",
                format!("{APP}icon = 1\n"),
                Err("ConfigSyntax"),
            ),
            (
                "missing [app]",
                "[android]\nmin_sdk = 28\n".into(),
                Err("ConfigSyntax"),
            ),
            (
                "missing app.id",
                "[app]\nname = \"Hello\"\n".into(),
                Err("ConfigSyntax"),
            ),
            (
                "unknown key in [app]",
                format!("{APP}lib = \"hello\"\n"),
                Err("ConfigSyntax"),
            ),
            (
                "unknown key in [android]",
                format!("{APP}[android]\nmin_api = 28\n"),
                Err("ConfigSyntax"),
            ),
            (
                "unknown table",
                format!("{APP}[tvos]\n"),
                Err("ConfigSyntax"),
            ),
            (
                "empty [ios] takes the defaults",
                format!("{APP}[ios]\n"),
                Ok(ios("17.0", None)),
            ),
            (
                "ios team and min_ios set",
                format!("{APP}[ios]\nteam = \"ABCDE12345\"\nmin_ios = \"18.2\"\n"),
                Ok(ios("18.2", Some("ABCDE12345"))),
            ),
            (
                "min_ios major only",
                format!("{APP}[ios]\nmin_ios = \"26\"\n"),
                Ok(ios("26", None)),
            ),
            (
                "min_ios below 17",
                format!("{APP}[ios]\nmin_ios = \"16.4\"\n"),
                Err("MinIosTooLow"),
            ),
            (
                "min_ios not a version",
                format!("{APP}[ios]\nmin_ios = \"17.x\"\n"),
                Err("BadMinIos"),
            ),
            (
                "min_ios empty part",
                format!("{APP}[ios]\nmin_ios = \"17.\"\n"),
                Err("BadMinIos"),
            ),
            (
                "team lower case",
                format!("{APP}[ios]\nteam = \"abcde12345\"\n"),
                Err("BadTeam"),
            ),
            (
                "team too short",
                format!("{APP}[ios]\nteam = \"ABCDE1234\"\n"),
                Err("BadTeam"),
            ),
            (
                "unknown key in [ios]",
                format!("{APP}[ios]\nprofile = \"dev\"\n"),
                Err("ConfigSyntax"),
            ),
            (
                "every [web] key set",
                format!(
                    "{APP}[web]\ntitle = \"Hi\"\nbackground = \"#102030\"\nindex = \"web/index.html\"\nassets = [\"frame.html\"]\n"
                ),
                Ok(Config {
                    web: Web {
                        index: Some("web/index.html".into()),
                        assets: vec!["frame.html".into()],
                        ..web("Hi", "#102030")
                    },
                    ..config(28, 35, &[ARM64, X86_64])
                }),
            ),
            (
                "short web.background",
                format!("{APP}[web]\nbackground = \"#fff\"\n"),
                Ok(Config {
                    web: web("Hello", "#fff"),
                    ..config(28, 35, &[ARM64, X86_64])
                }),
            ),
            (
                "web.background without #",
                format!("{APP}[web]\nbackground = \"ffffff\"\n"),
                Err("BadColour"),
            ),
            (
                "web.background a CSS name",
                format!("{APP}[web]\nbackground = \"red\"\n"),
                Err("BadColour"),
            ),
            (
                "web.background four digits",
                format!("{APP}[web]\nbackground = \"#ffff\"\n"),
                Err("BadColour"),
            ),
            (
                "unknown key in [web]",
                format!("{APP}[web]\nport = 8080\n"),
                Err("ConfigSyntax"),
            ),
            (
                "[macos] every key set",
                format!(
                    "{APP}[macos]\ntouch_native = true\narchs = [\"arm64\", \"x86_64\"]\ncodesign = false\n"
                ),
                Ok(Config {
                    macos: macos(true, &[ARM64_MAC, X86_64_MAC], false),
                    ..config(28, 35, &[ARM64, X86_64])
                }),
            ),
            (
                "[macos] touch_native only, rest default",
                format!("{APP}[macos]\ntouch_native = true\n"),
                Ok(Config {
                    macos: macos(true, &[ARM64_MAC], true),
                    ..config(28, 35, &[ARM64, X86_64])
                }),
            ),
            (
                "[macos] unknown key",
                format!("{APP}[macos]\nsign = true\n"),
                Err("ConfigSyntax"),
            ),
            (
                "[macos] touch_native not a bool",
                format!("{APP}[macos]\ntouch_native = \"yes\"\n"),
                Err("ConfigSyntax"),
            ),
            (
                "[macos] empty archs",
                format!("{APP}[macos]\narchs = []\n"),
                Err("NoArchs"),
            ),
            (
                "[macos] unknown arch",
                format!("{APP}[macos]\narchs = [\"aarch64\"]\n"),
                Err("UnknownArch"),
            ),
            (
                "[macos] Developer ID",
                format!("{APP}[macos]\nsigning_identity = \"{DEV_ID}\"\n"),
                Ok(developer_id(None, None, false)),
            ),
            (
                "[macos] Developer ID, entitlements, notarize, dmg",
                format!(
                    "{APP}[macos]\nsigning_identity = \"{DEV_ID}\"\nentitlements = \"macos/app.entitlements\"\nnotarize = {{ keychain_profile = \"notary\" }}\ndmg = true\n"
                ),
                Ok(developer_id(
                    Some("macos/app.entitlements"),
                    Some("notary"),
                    true,
                )),
            ),
            (
                "[macos] dmg, ad-hoc",
                format!("{APP}[macos]\ndmg = true\n"),
                Ok(Config {
                    macos: Macos {
                        dmg: true,
                        ..macos(false, &[ARM64_MAC], true)
                    },
                    ..config(28, 35, &[ARM64, X86_64])
                }),
            ),
            (
                "[macos] codesign = false with an identity",
                format!("{APP}[macos]\ncodesign = false\nsigning_identity = \"{DEV_ID}\"\n"),
                Err("SignConflict"),
            ),
            (
                "[macos] entitlements without an identity",
                format!("{APP}[macos]\nentitlements = \"app.entitlements\"\n"),
                Err("EntitlementsNeedIdentity"),
            ),
            (
                "[macos] identity \"-\" (ad-hoc is the default)",
                format!("{APP}[macos]\nsigning_identity = \"-\"\n"),
                Err("BadSigningIdentity"),
            ),
            (
                "[macos] empty identity",
                format!("{APP}[macos]\nsigning_identity = \"\"\n"),
                Err("BadSigningIdentity"),
            ),
            (
                "[macos] notarize without an identity",
                format!("{APP}[macos]\nnotarize = {{ keychain_profile = \"notary\" }}\n"),
                Err("NotarizeNeedsIdentity"),
            ),
            (
                "[macos] notarize without a profile",
                format!("{APP}[macos]\nsigning_identity = \"{DEV_ID}\"\nnotarize = {{}}\n"),
                Err("NoKeychainProfile"),
            ),
            (
                "[macos] notarize with an empty profile",
                format!(
                    "{APP}[macos]\nsigning_identity = \"{DEV_ID}\"\nnotarize = {{ keychain_profile = \"\" }}\n"
                ),
                Err("NoKeychainProfile"),
            ),
            (
                "[macos] notarize with credentials",
                format!(
                    "{APP}[macos]\nsigning_identity = \"{DEV_ID}\"\nnotarize = {{ keychain_profile = \"n\", apple_id = \"x\" }}\n"
                ),
                Err("ConfigSyntax"),
            ),
            (
                "wrong type",
                format!("{APP}[android]\nmin_sdk = \"28\"\n"),
                Err("ConfigSyntax"),
            ),
            (
                "one-segment id",
                "[app]\nname = \"Hello\"\nid = \"hello\"\n".into(),
                Err("BadAppId"),
            ),
            (
                "id segment starts with digit",
                "[app]\nname = \"H\"\nid = \"io.1hello\"\n".into(),
                Err("BadAppId"),
            ),
            (
                "id with dash",
                "[app]\nname = \"H\"\nid = \"io.hello-world\"\n".into(),
                Err("BadAppId"),
            ),
            (
                "min_sdk below 28",
                format!("{APP}[android]\nmin_sdk = 27\n"),
                Err("MinSdkTooLow"),
            ),
            (
                "target below min",
                format!("{APP}[android]\nmin_sdk = 30\ntarget_sdk = 29\n"),
                Err("TargetBelowMin"),
            ),
            (
                "empty abis",
                format!("{APP}[android]\nabis = []\n"),
                Err("NoAbis"),
            ),
            (
                "version and version_code",
                format!("{APP}version = \"2.3.1\"\n[android]\nversion_code = 42\n"),
                Ok(Config {
                    version: Some("2.3.1".into()),
                    android: Android {
                        version_code: Some(42),
                        ..config(28, 35, &[ARM64, X86_64]).android
                    },
                    ..config(28, 35, &[ARM64, X86_64])
                }),
            ),
            (
                "empty version",
                format!("{APP}version = \"\"\n"),
                Err("EmptyVersion"),
            ),
            (
                "version_code 0",
                format!("{APP}[android]\nversion_code = 0\n"),
                Err("VersionCodeOutOfRange"),
            ),
            (
                "version_code above Play's limit",
                format!("{APP}[android]\nversion_code = 2100000001\n"),
                Err("VersionCodeOutOfRange"),
            ),
            (
                "release key",
                format!(
                    "{APP}[android.release]\nkeystore = \"keys/upload.jks\"\nkey_alias = \"upload\"\n"
                ),
                Ok(Config {
                    android: Android {
                        release: Some(ReleaseKey {
                            keystore: "keys/upload.jks".into(),
                            key_alias: "upload".into(),
                        }),
                        ..config(28, 35, &[ARM64, X86_64]).android
                    },
                    ..config(28, 35, &[ARM64, X86_64])
                }),
            ),
            (
                "release key without alias",
                format!("{APP}[android.release]\nkeystore = \"upload.jks\"\n"),
                Err("ReleaseKeyIncomplete"),
            ),
            (
                "release key without keystore",
                format!("{APP}[android.release]\nkey_alias = \"upload\"\n"),
                Err("ReleaseKeyIncomplete"),
            ),
            (
                "password in parallax.toml is rejected",
                format!(
                    "{APP}[android.release]\nkeystore = \"k.jks\"\nkey_alias = \"u\"\npassword = \"x\"\n"
                ),
                Err("PasswordInConfig"),
            ),
            (
                "unknown abi",
                format!("{APP}[android]\nabis = [\"mips\"]\n"),
                Err("UnknownAbi"),
            ),
        ];
        for (name, text, want) in cases {
            let got = Config::parse(&text).map_err(|e| e.variant());
            assert_eq!(got, want.map_err(String::from), "{name}");
        }
    }

    #[test]
    fn password_never_echoed_table() {
        // (row name, parallax.toml, expected error variant, text the message must hold). The password is `hunter2`;
        // no message may show it.
        let cases = [
            (
                "store_password in [android.release]",
                format!(
                    "{APP}[android.release]\nkeystore = \"k.jks\"\nkey_alias = \"u\"\nstore_password = \"hunter2\"\n"
                ),
                "PasswordInConfig",
                "android.release.store_password",
            ),
            (
                "key_password in [android]",
                format!("{APP}[android]\nKey_Password = \"hunter2\"\n"),
                "PasswordInConfig",
                "android.Key_Password",
            ),
            (
                "password in [app]",
                "[app]\nname = \"H\"\nid = \"a.b\"\npassword = \"hunter2\"\n".to_string(),
                "PasswordInConfig",
                "app.password",
            ),
            (
                "password in an unknown table",
                format!("{APP}[signing]\npassword = \"hunter2\"\n"),
                "PasswordInConfig",
                "signing.password",
            ),
            (
                "password in an array of tables",
                format!("{APP}[[keys]]\npassword = \"hunter2\"\n"),
                "PasswordInConfig",
                "keys.password",
            ),
            (
                "syntax error on a password line",
                format!("{APP}[android.release]\npassword = \"hunter2\n"),
                "ConfigSyntax",
                "line 5",
            ),
            (
                "syntax error after a password line",
                format!("{APP}[android.release]\nkeystore_password = \"hunter2\"\nkey_alias = \n"),
                "ConfigSyntax",
                "line 6",
            ),
        ];
        for (name, text, variant, holds) in cases {
            let (got, message) = match Config::parse(&text) {
                Ok(_) => ("parsed".to_string(), String::new()),
                Err(e) => (e.variant(), e.to_string()),
            };
            assert_eq!(got, variant, "{name}: {message}");
            assert!(message.contains(holds), "{name}: {message}");
            assert!(!message.contains("hunter2"), "{name}: {message}");
        }
    }
}
