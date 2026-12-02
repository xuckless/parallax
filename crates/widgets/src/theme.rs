// Ported from longbridge/gpui-kit crates/base/src/theme.rs @ 57db94a. Copyright 2024 - 2026 Longbridge. Apache-2.0,
// see third_party/gpui-kit/LICENSE.
//
// Dropped: the scrollbar, resizable, plot and cursor-blink themes (widgets not ported), `Default` and the silent
// fallback to it in `Theme::global` (the app sets a theme; reading none is `Error::NoTheme`), serde. Added: the
// size, motion and material groups, the neutral preset, `Theme::set`.

//! Theme as data: one [`Theme`] value of tokens in a GPUI global the app sets, read by every widget. See
//! docs/widgets-theme.md.

use gpui::{App, Global};
use parallax_platform::behaviour::Behaviour;

use crate::{
    Error,
    theme_tokens::{
        ColorTokens, MaterialTokens, MotionTokens, RadiusTokens, ShadowTokens, SizeTokens,
    },
};

/// Light or dark.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Appearance {
    Light,
    Dark,
}

/// Every look value a widget reads. Build one from a preset ([`Theme::neutral`]) and change any field; set it with
/// [`Theme::set`].
#[derive(Clone)]
pub struct Theme {
    pub appearance: Appearance,
    pub colors: ColorTokens,
    pub size: SizeTokens,
    pub radius: RadiusTokens,
    pub shadow: ShadowTokens,
    pub motion: MotionTokens,
    pub material: MaterialTokens,
}

impl Global for Theme {}

impl Theme {
    /// The neutral built-in preset (gpui-base's palette) in `appearance`, with the touch-target minimum of the
    /// platform behaviour row `behaviour` (`parallax_platform::behaviour::current_behaviour()?` for this target).
    pub fn neutral(appearance: Appearance, behaviour: &Behaviour) -> Self {
        // Preset table: appearance → palette. Add a palette as a `ColorTokens` const and a row here.
        let colors = match appearance {
            Appearance::Light => ColorTokens::NEUTRAL_LIGHT,
            Appearance::Dark => ColorTokens::NEUTRAL_DARK,
        };
        Theme {
            appearance,
            colors,
            size: SizeTokens::neutral(behaviour.min_touch_target),
            radius: RadiusTokens::NEUTRAL,
            shadow: ShadowTokens::elevations(colors.shadow),
            motion: MotionTokens::neutral(),
            material: MaterialTokens::solid(&colors),
        }
    }

    /// Makes `self` the app's theme and redraws every window.
    pub fn set(self, cx: &mut App) {
        cx.set_global(self);
        cx.refresh_windows();
    }

    /// The app's theme, or [`Error::NoTheme`] before [`Theme::set`].
    pub fn try_global(cx: &App) -> Result<&Theme, Error> {
        cx.try_global::<Theme>().ok_or(Error::NoTheme)
    }
}

/// How widgets read the theme while rendering: `cx.theme()`.
pub trait ActiveTheme {
    /// The app's theme. The app sets one with [`Theme::set`] before opening a window; like every GPUI global
    /// (`App::global`), reading it before then panics. Use [`Theme::try_global`] to check.
    fn theme(&self) -> &Theme;
}

impl ActiveTheme for App {
    fn theme(&self) -> &Theme {
        self.global::<Theme>()
    }
}

#[cfg(test)]
mod tests {
    use parallax_platform::{Target, behaviour::behaviour};

    use super::*;

    /// The touch-target minimum comes from each target's behaviour row, never from a default.
    #[test]
    fn neutral_reads_the_touch_target_from_the_behaviour_table() {
        let rows = [
            (Target::Android, 48.),
            (Target::Ios, 44.),
            (Target::MacOs, 36.),
            (Target::Linux, 48.),
        ];
        for (target, expected) in rows {
            let row = behaviour(Some(target)).expect("every target has a behaviour row");
            let theme = Theme::neutral(Appearance::Light, row);
            assert_eq!(
                theme.size.min_touch_target,
                gpui::px(expected),
                "{target:?}"
            );
        }
    }

    #[test]
    fn appearance_picks_the_palette_row() {
        let row = behaviour(Some(Target::Linux)).expect("linux row");
        let rows = [
            (Appearance::Light, ColorTokens::NEUTRAL_LIGHT),
            (Appearance::Dark, ColorTokens::NEUTRAL_DARK),
        ];
        for (appearance, colors) in rows {
            let theme = Theme::neutral(appearance, row);
            assert_eq!(theme.colors, colors, "{appearance:?}");
            assert_eq!(
                theme.material.surface.fill(),
                colors.surface,
                "{appearance:?}"
            );
        }
    }

    #[gpui::test]
    fn reading_before_set_is_an_error(cx: &mut gpui::TestAppContext) {
        cx.update(|cx| {
            assert_eq!(Theme::try_global(cx).err(), Some(Error::NoTheme));
            let row = behaviour(Some(Target::Linux)).expect("linux row");
            Theme::neutral(Appearance::Dark, row).set(cx);
            assert_eq!(cx.theme().appearance, Appearance::Dark);
        });
    }
}
