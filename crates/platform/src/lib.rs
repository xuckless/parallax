//! Picks the GPUI platform for the current target (desktop, web, iOS, Android) from one table.
//! How it works and how to extend it: `docs/platform.md`. The target → behaviour table: [`behaviour`].

#![warn(missing_docs)]

pub mod behaviour;
pub mod device_input;
#[doc(hidden)]
#[cfg(target_os = "ios")]
pub mod embedded;
mod system_colors;

pub use system_colors::{
    Contrast, DynamicColor, SystemColors, observe_system_colors, system_color,
};

use std::rc::Rc;

use gpui::Platform;

/// Browser panic hook and console logger. A web app calls it first in its `#[wasm_bindgen(start)]` function,
/// as upstream's web examples do; Android's `android_main!` does the same for logcat.
#[cfg(target_family = "wasm")]
pub use gpui_platform::web_init;

/// A target Parallax builds for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Target {
    /// macOS.
    MacOs,
    /// Windows.
    Windows,
    /// Linux (Wayland or X11).
    Linux,
    /// A browser (wasm32).
    Web,
    /// iOS.
    Ios,
    /// Android.
    Android,
}

impl Target {
    /// The target's name as `cargo parallax run <target>`, the check tables and the docs write it: `macos`,
    /// `windows`, `linux`, `web`, `ios`, `android`.
    pub fn name(self) -> &'static str {
        match self {
            Target::MacOs => "macos",
            Target::Windows => "windows",
            Target::Linux => "linux",
            Target::Web => "web",
            Target::Ios => "ios",
            Target::Android => "android",
        }
    }
}

/// Who provides a target's backend today.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Status {
    /// Upstream `gpui_platform::current_platform` builds it.
    Upstream,
    /// Upstream's backend, built with the arguments `gpui_platform::current_platform` gives it, with a Parallax crate
    /// installed as its accessibility host (gpui_web's and gpui_ios's host hook, patches 0077 and 0082).
    UpstreamWithHost { host: &'static str },
    /// A Parallax crate builds it (`parallax_android::current_platform`).
    Parallax,
}

/// One row of [`TABLE`]: a target, the crate that provides its backend, and that backend's status.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Row {
    pub(crate) target: Target,
    pub(crate) backend: &'static str,
    pub(crate) status: Status,
}

/// Target → backend. To add a target: add a `Target` variant, a row here, and its arm in [`CURRENT_TARGET`].
pub(crate) const TABLE: [Row; 6] = [
    Row {
        target: Target::MacOs,
        backend: "gpui_macos",
        status: Status::Upstream,
    },
    Row {
        target: Target::Windows,
        backend: "gpui_windows",
        status: Status::Upstream,
    },
    Row {
        target: Target::Linux,
        backend: "gpui_linux",
        status: Status::Upstream,
    },
    Row {
        target: Target::Web,
        backend: "gpui_web",
        status: Status::UpstreamWithHost {
            host: "parallax-web",
        },
    },
    Row {
        target: Target::Ios,
        backend: "gpui_ios",
        status: Status::UpstreamWithHost {
            host: "parallax-ios",
        },
    },
    Row {
        target: Target::Android,
        backend: "parallax-android",
        status: Status::Parallax,
    },
];

/// The target this build is for, `None` when Parallax has no platform for it. The only place that picks a target by `cfg`.
pub const CURRENT_TARGET: Option<Target> = cfg_select! {
    target_os = "macos" => Some(Target::MacOs),
    target_os = "windows" => Some(Target::Windows),
    target_os = "linux" => Some(Target::Linux),
    target_family = "wasm" => Some(Target::Web),
    target_os = "ios" => Some(Target::Ios),
    target_os = "android" => Some(Target::Android),
    _ => None,
};

/// Why Parallax has no platform, or no behaviour row, here. More variants may come in any release.
// Not comparable on Android: `parallax_android::Error` carries OS errors.
#[derive(Debug, thiserror::Error)]
#[cfg_attr(not(target_os = "android"), derive(Clone, Copy, PartialEq, Eq))]
#[non_exhaustive]
pub enum Error {
    /// The target has no row in Parallax's platform table (or no behaviour row, as the web's own).
    #[error("Parallax has no platform for this target (no row in parallax_platform's table)")]
    UnsupportedTarget,
    /// The target's backend is not built for this build target (an `Upstream` row on Android or iOS, which build
    /// their own).
    #[error("the {target:?} backend ({backend}) is not built yet")]
    NotYet {
        /// The target asked for.
        target: Target,
        /// The crate that will provide its backend.
        backend: &'static str,
    },
    /// parallax-android could not start (called before `JNI_OnLoad`, or off the main thread).
    #[cfg(target_os = "android")]
    #[error(transparent)]
    Android(#[from] parallax_android::Error),
}

/// Returns `target`'s row, or [`Error::UnsupportedTarget`] when it has none.
pub(crate) fn lookup(target: Option<Target>) -> Result<&'static Row, Error> {
    TABLE
        .iter()
        .find(|row| Some(row.target) == target)
        .ok_or(Error::UnsupportedTarget)
}

/// Returns the GPUI platform for the current target. Pass it to `gpui::Application::with_platform`.
pub fn current_platform(headless: bool) -> Result<Rc<dyn Platform>, Error> {
    #[cfg(target_os = "android")]
    let _ = headless;
    let row = lookup(CURRENT_TARGET)?;
    let not_built_here = Error::NotYet {
        target: row.target,
        backend: row.backend,
    };
    match row.status {
        // gpui_platform is not a dependency on Android or iOS (see Cargo.toml): an Upstream row there has nothing to
        // call.
        Status::Upstream => cfg_select! {
            any(target_os = "android", target_os = "ios") => Err(not_built_here),
            _ => Ok(gpui_platform::current_platform(headless)),
        },
        // The web gets parallax-web's semantics tree in `Auto` mode; `parallax::run` keeps the switch for the app.
        // iOS gets parallax-ios, AccessKit's iOS adapter: VoiceOver reads GPUI's tree (docs/ios-a11y.md). Both
        // backends ignore `headless`, as upstream's `current_platform` does.
        Status::UpstreamWithHost { .. } => cfg_select! {
            target_family = "wasm" => {{
                let _ = headless;
                Ok(web_platform(&parallax_web::Semantics::new()))
            }},
            target_os = "ios" => {{
                let _ = headless;
                Ok(Rc::new(ios_platform()))
            }},
            _ => Err(not_built_here),
        },
        // parallax-android is a dependency only on Android. It has no headless mode: the Activity owns the window.
        Status::Parallax => cfg_select! {
            target_os = "android" => Ok(parallax_android::current_platform()?),
            _ => Err(not_built_here),
        },
    }
}

/// gpui_ios with parallax-ios's VoiceOver adapter (docs/ios-a11y.md).
#[cfg(target_os = "ios")]
fn ios_platform() -> gpui_ios::IosPlatform {
    let platform = gpui_ios::IosPlatform::new();
    platform.set_a11y_host(parallax_ios::host_factory());
    platform
}

/// The web platform as `gpui_platform::current_platform` makes it, with `semantics` as its accessibility adapter
/// (gpui_web's host, patch 0077): the hidden ARIA tree screen readers read (docs/web-a11y.md). Hidden: the facade's
/// `parallax::run` makes it with the app's semantics switch; apps call that.
#[doc(hidden)]
#[cfg(target_family = "wasm")]
pub fn web_platform(semantics: &parallax_web::Semantics) -> Rc<dyn Platform> {
    let platform =
        gpui_web::WebPlatform::new_with_backend(true, gpui_web::WebBackendPreference::Auto);
    platform.set_a11y_host(semantics.host_factory());
    Rc::new(platform)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lookup_table() {
        // (row name, target, expected backend or error). Errors compare as text: on Android they are not `PartialEq`.
        let cases: [(&str, Option<Target>, Result<&str, Error>); 7] = [
            ("macos_upstream", Some(Target::MacOs), Ok("gpui_macos")),
            (
                "windows_upstream",
                Some(Target::Windows),
                Ok("gpui_windows"),
            ),
            ("linux_upstream", Some(Target::Linux), Ok("gpui_linux")),
            ("web_upstream_with_host", Some(Target::Web), Ok("gpui_web")),
            ("ios_upstream_with_host", Some(Target::Ios), Ok("gpui_ios")),
            (
                "android_parallax",
                Some(Target::Android),
                Ok("parallax-android"),
            ),
            ("unsupported_target", None, Err(Error::UnsupportedTarget)),
        ];
        for (name, target, expected) in cases {
            let actual = lookup(target).map(|row| row.backend);
            assert_eq!(
                actual.map_err(|error| error.to_string()),
                expected.map_err(|error| error.to_string()),
                "{name}"
            );
        }
    }
}
