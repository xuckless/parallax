//! Live system colours and contrast: the OS's accent, label and background colours as one neutral snapshot, kept in
//! step with the OS. How it works and how to extend it: `docs/system-colors.md`.
//!
//! Three calls:
//! - [`observe_system_colors`]: a [`SystemColors`] snapshot for a window now and after every OS change (accent,
//!   light/dark, contrast), shaped like `parallax_widgets::Theme::sync_system_appearance`.
//! - [`system_color`]: one OS colour by its OS name, React Native's `PlatformColor`.
//! - [`DynamicColor`]: an app's own light/dark/high-contrast colour, React Native's `DynamicColorIOS`.

#[cfg_attr(
    not(test),
    allow(
        dead_code,
        reason = "each Apple shell reads one of its two maps; other targets neither"
    )
)]
mod apple_names;
mod convert;
#[cfg(any(target_os = "macos", target_os = "ios"))]
mod objc;
mod roles;
#[cfg_attr(
    not(any(windows, test)),
    allow(dead_code, reason = "the Windows shell reads it")
)]
mod windows_names;

#[cfg(target_os = "android")]
#[path = "system_colors/android.rs"]
mod os;
#[cfg(target_os = "ios")]
#[path = "system_colors/ios.rs"]
mod os;
#[cfg(target_os = "linux")]
#[path = "system_colors/linux.rs"]
mod os;
#[cfg(target_os = "macos")]
#[path = "system_colors/macos.rs"]
mod os;
#[cfg(target_family = "wasm")]
#[path = "system_colors/web.rs"]
mod os;
#[cfg(target_os = "windows")]
#[path = "system_colors/windows.rs"]
mod os;
#[cfg(not(any(
    target_os = "android",
    target_os = "ios",
    target_os = "linux",
    target_os = "macos",
    target_family = "wasm",
    target_os = "windows"
)))]
#[path = "system_colors/none.rs"]
mod os;

use futures::StreamExt as _;
use futures::channel::mpsc;
use gpui::{App, Hsla, Subscription, Window, WindowAppearance};
use raw_window_handle::{HandleError, HasWindowHandle};

use crate::CURRENT_TARGET;

/// The OS's contrast setting: "increase contrast" (macOS), "darker system colours" (iOS), the contrast level
/// (Android 14+), a high-contrast theme (Windows), the portal's `contrast` (Linux), `prefers-contrast: more` (web).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Contrast {
    /// The OS's normal colours.
    Standard,
    /// The user asked for more contrast.
    More,
}

/// The OS's colours as neutral roles, for one window's light/dark setting. Each target fills every role from its
/// own colour names (the role table, `docs/system-colors.md`); a role the OS cannot give (an older OS version, a
/// desktop without a portal) is that table's fixed value. More roles may come in any release.
#[derive(Debug, Clone, Copy, PartialEq)]
#[non_exhaustive]
pub struct SystemColors {
    /// The user's accent (macOS `controlAccentColor`, Android's dynamic primary, Windows' accent ramp, the portal's
    /// `accent-color`, CSS `AccentColor`).
    pub accent: Hsla,
    /// Text drawn on [`Self::accent`].
    pub accent_text: Hsla,
    /// Primary text.
    pub label: Hsla,
    /// Secondary text.
    pub secondary_label: Hsla,
    /// The window's background.
    pub background: Hsla,
    /// Grouped content and controls on [`Self::background`].
    pub secondary_background: Hsla,
    /// Hairlines between content.
    pub separator: Hsla,
    /// Selected text and content.
    pub selection: Hsla,
    /// Links.
    pub link: Hsla,
    /// The OS's contrast setting.
    pub contrast: Contrast,
}

/// An app's own colour that follows the window's light/dark and contrast settings, React Native's
/// `DynamicColorIOS({light, dark, highContrastLight, highContrastDark})` on every target.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DynamicColor {
    /// The colour in light appearance.
    pub light: Hsla,
    /// The colour in dark appearance.
    pub dark: Hsla,
    /// The light colour under [`Contrast::More`]; `None` keeps [`Self::light`].
    pub high_contrast_light: Option<Hsla>,
    /// The dark colour under [`Contrast::More`]; `None` keeps [`Self::dark`].
    pub high_contrast_dark: Option<Hsla>,
}

impl DynamicColor {
    /// The colour for `appearance` and `contrast`: RCTConvert's dynamic provider (`docs/system-colors.md`).
    pub fn resolve(&self, appearance: WindowAppearance, contrast: Contrast) -> Hsla {
        let (normal, high) = match Scheme::of(appearance) {
            Scheme::Light => (self.light, self.high_contrast_light),
            Scheme::Dark => (self.dark, self.high_contrast_dark),
        };
        match contrast {
            Contrast::Standard => normal,
            Contrast::More => high.unwrap_or(normal),
        }
    }
}

/// Light or dark: what picks a role row's column. GPUI's vibrant appearances are their plain ones here.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Scheme {
    Light,
    Dark,
}

impl Scheme {
    pub(crate) fn of(appearance: WindowAppearance) -> Scheme {
        match appearance {
            WindowAppearance::Light | WindowAppearance::VibrantLight => Scheme::Light,
            WindowAppearance::Dark | WindowAppearance::VibrantDark => Scheme::Dark,
        }
    }
}

/// One OS colour by its OS name, read for `window`'s appearance now, or `None` when the OS has no colour by that
/// name. React Native's `PlatformColor(name)`; the names per target:
///
/// | Target | Names |
/// |---|---|
/// | iOS | `UIColor` semantic names and their Swift forms (`labelColor`, `label`, `systemBlueColor`, `tintColor`, …) |
/// | macOS | `NSColor` semantic names (`controlAccentColor`, `labelColor`, `windowBackgroundColor`, …) |
/// | Android | resource paths: `?android:attr/textColorPrimary`, `@android:color/system_accent1_600`, `?attr/…` |
/// | Windows | `UIColorType` and `UIElementType` names and WinUI theme resources (`Accent`, `AccentDark1`, `Highlight`, `TextFillColorPrimary`, …) |
/// | Web | CSS system colours (`AccentColor`, `Canvas`, `CanvasText`, `Highlight`, `GrayText`, …) |
/// | Linux | none: the desktop portal names no colours; its accent reaches [`observe_system_colors`] |
///
/// A window of GPUI's test platform has no OS behind it: `None` for every name.
pub fn system_color(window: &Window, name: &str) -> Option<Hsla> {
    match Behind::of(window) {
        Behind::Os => os::read(window, &os::INITIAL, name),
        Behind::Nothing => None,
    }
}

/// What a window's colours come from: its OS, or nothing (GPUI's test platform, whose windows have no native window
/// at all, so the role table's fixed values stand and no OS watcher starts).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Behind {
    Os,
    Nothing,
}

impl Behind {
    /// The test platform's window answers `NotSupported` for its native handle; a real one has a handle, or (Android,
    /// whose surface comes and goes) `Unavailable`.
    fn of(window: &Window) -> Behind {
        match HasWindowHandle::window_handle(window) {
            Err(HandleError::NotSupported) => Behind::Nothing,
            Ok(_) | Err(_) => Behind::Os,
        }
    }
}

/// What reaches the snapshot task: the window's appearance changed, or the OS reported (with its new state).
enum Signal {
    Appearance,
    #[cfg_attr(
        any(target_os = "android", target_os = "ios"),
        allow(dead_code, reason = "their changes all arrive as appearance changes")
    )]
    Os(os::State),
}

/// Calls `f` with `window`'s [`SystemColors`] now, and again each time the OS changes them (accent, light/dark,
/// contrast) while the returned subscription lives; drop it to stop. The same shape as
/// `Theme::sync_system_appearance`, so a look builds its theme from both:
///
/// ```ignore
/// let sync = parallax_platform::observe_system_colors(window, cx, move |colors, window, cx| {
///     my_look::theme(Appearance::of_window(window.appearance()), &row, &colors).set(cx)
/// });
/// ```
///
/// On Linux the first call carries the role table's fixed accent: the portal answers asynchronously, and its
/// accent and contrast arrive in the next call.
pub fn observe_system_colors(
    window: &mut Window,
    cx: &mut App,
    f: impl Fn(SystemColors, &mut Window, &mut App) + 'static,
) -> Subscription {
    let mut state = os::INITIAL;
    f(snapshot(window, &state), window, cx);
    let (send, mut signals) = mpsc::unbounded();
    let watch = match Behind::of(window) {
        Behind::Os => Some(os::watch(window, cx, send.clone())),
        Behind::Nothing => None,
    };
    let appearance = window.observe_window_appearance(move |_, _| {
        // The receiver lives as long as this observer's subscription (both are dropped together below).
        let _ = send.unbounded_send(Signal::Appearance);
    });
    let task = window.spawn(cx, async move |cx| {
        while let Some(signal) = signals.next().await {
            if let Signal::Os(next) = signal {
                state = next;
            }
            let delivered = cx.update(|window, cx| f(snapshot(window, &state), window, cx));
            if delivered.is_err() {
                break; // The window is gone.
            }
        }
    });
    Subscription::join(appearance, Subscription::new(move || drop((task, watch))))
}

/// `window`'s snapshot: this target's role table, each OS name read through the target's shell.
fn snapshot(window: &Window, state: &os::State) -> SystemColors {
    let scheme = Scheme::of(window.appearance());
    let rows = roles::table(CURRENT_TARGET);
    match Behind::of(window) {
        Behind::Os => roles::resolve(rows, scheme, os::contrast(window, state), |name| {
            os::read(window, state, name)
        }),
        Behind::Nothing => roles::resolve(rows, scheme, Contrast::Standard, |_| None),
    }
}

#[cfg(test)]
mod tests {
    use gpui::rgb;

    use super::*;

    #[test]
    fn dynamic_color_rows() {
        let (light, dark, hc_light, hc_dark) = (
            Hsla::from(rgb(0xffffff)),
            Hsla::from(rgb(0x000000)),
            Hsla::from(rgb(0xff0000)),
            Hsla::from(rgb(0x00ff00)),
        );
        let full = DynamicColor {
            light,
            dark,
            high_contrast_light: Some(hc_light),
            high_contrast_dark: Some(hc_dark),
        };
        let plain = DynamicColor {
            high_contrast_light: None,
            high_contrast_dark: None,
            ..full
        };
        // (row name, colour, appearance, contrast, expected): RCTConvert's provider, high contrast only when given.
        let rows = [
            (
                "light",
                full,
                WindowAppearance::Light,
                Contrast::Standard,
                light,
            ),
            (
                "vibrant light",
                full,
                WindowAppearance::VibrantLight,
                Contrast::Standard,
                light,
            ),
            (
                "dark",
                full,
                WindowAppearance::Dark,
                Contrast::Standard,
                dark,
            ),
            (
                "vibrant dark",
                full,
                WindowAppearance::VibrantDark,
                Contrast::Standard,
                dark,
            ),
            (
                "high contrast light",
                full,
                WindowAppearance::Light,
                Contrast::More,
                hc_light,
            ),
            (
                "high contrast dark",
                full,
                WindowAppearance::Dark,
                Contrast::More,
                hc_dark,
            ),
            (
                "no high contrast light keeps light",
                plain,
                WindowAppearance::Light,
                Contrast::More,
                light,
            ),
            (
                "no high contrast dark keeps dark",
                plain,
                WindowAppearance::Dark,
                Contrast::More,
                dark,
            ),
        ];
        for (name, color, appearance, contrast, expected) in rows {
            assert_eq!(color.resolve(appearance, contrast), expected, "{name}");
        }
    }
}
