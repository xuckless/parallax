//! More contrast: a theme for a person who asked the OS for it. See docs/widgets-theme.md.

use std::{cell::Cell, rc::Rc};

use gpui::{App, PaintQuad, Styled as _, Subscription, Window};
use parallax_platform::{Contrast, behaviour::Behaviour, observe_system_colors};

use crate::{
    ActiveTheme as _, Appearance, ButtonPart, ButtonVariant, SearchBarPart, Sizing, Theme,
    switch::elastic::mix,
    theme_tokens::{ColorTokens, MaterialTokens, ShadowRecipe, ShadowTokens},
};

/// How far muted text goes on its way to the full ink: past 7 : 1 in the neutral palettes, and still quieter.
const LOUDER: f32 = 1. / 3.;

/// The buttons whose fill is close to the page's, so that an edge has to show them. An elevated one has its shadow's.
const QUIET_BUTTONS: [ButtonVariant; 2] = [ButtonVariant::Secondary, ButtonVariant::Fab];

impl ColorTokens {
    /// These colours with more contrast: each quiet ink and line takes a louder one's place.
    fn louder(self) -> Self {
        Self {
            muted_foreground: mix(self.muted_foreground, self.foreground, LOUDER),
            disabled_foreground: self.muted_foreground,
            border: self.muted_foreground,
            input: self.foreground,
            slider_track: self.input,
            ring: self.foreground,
            ..self
        }
    }
}

impl Theme {
    /// This theme for the OS's contrast setting, as the last step of building it. [`Contrast::Standard`] returns it as it is.
    /// [`Contrast::More`] gives fields, quiet buttons and raised surfaces an edge, makes surfaces solid, rings the control
    /// the keyboard is on and strengthens muted text, all from the theme's own colours.
    pub fn with_contrast(mut self, contrast: Contrast) -> Self {
        if contrast == Contrast::Standard {
            return self;
        }
        let colors = self.colors.louder();
        self.colors = colors;
        self.material = MaterialTokens::solid(&colors);
        self.shadow = ShadowTokens::from_recipe(&ShadowRecipe {
            ring: colors.border,
            ring_width: self.size.border_width,
            ..ShadowRecipe::neutral(self.appearance)
        });
        self.parts.ring.visible = true;
        self.parts.edges = true;
        for variant in QUIET_BUTTONS {
            self.styles.button = self.styles.button.variant(variant, move |sheet| {
                sheet.part(ButtonPart::Surface, move |s| s.border_color(colors.input))
            });
        }
        let edge = self.size.border_width;
        self.styles.search_bar = self.styles.search_bar.part(SearchBarPart::Root, move |s| {
            s.border(edge).border_color(colors.input)
        });
        self.table.row_border = colors.border;
        self.table.head_foreground = colors.muted_foreground;
        self.dock.tab_foreground = colors.muted_foreground;
        self.code.line_number = colors.muted_foreground;
        self
    }

    /// The neutral look for `window`, kept in step with the OS: light or dark, the size of the screen, and more contrast.
    /// What [`parallax::app`](https://docs.rs/parallax) shows. It ends with the subscription, or with the window.
    ///
    /// ```ignore
    /// let row = parallax::platform::behaviour::device_behaviour()?;
    /// self.sync = Some(Theme::sync_neutral(window, cx, row));
    /// ```
    pub fn sync_neutral(window: &mut Window, cx: &mut App, behaviour: Behaviour) -> Subscription {
        Self::sync_window_and_contrast(window, cx, behaviour, move |appearance, sizing| {
            Theme::neutral_sized(appearance, &behaviour, &sizing)
        })
    }

    /// [`Theme::sync_window`] for an app with a theme of its own that also follows the OS's contrast setting: what `build`
    /// returns goes through [`Theme::with_contrast`]. For an OS look, which has contrast colours of its own, use
    /// `Look::theme_dynamic` instead.
    pub fn sync_window_and_contrast(
        window: &mut Window,
        cx: &mut App,
        behaviour: Behaviour,
        build: impl Fn(Appearance, Sizing) -> Theme + 'static,
    ) -> Subscription {
        let contrast = Rc::new(Cell::new(Contrast::Standard));
        let build = {
            let contrast = contrast.clone();
            Rc::new(move |appearance, sizing| {
                build(appearance, sizing).with_contrast(contrast.get())
            })
        };
        let again = build.clone();
        let colors = observe_system_colors(window, cx, move |colors, window, cx| {
            if contrast.replace(colors.contrast) != colors.contrast {
                let appearance = Appearance::of_window(window.appearance());
                again(appearance, Sizing::for_window(&behaviour, window, cx)).set(cx);
            }
        });
        let screen = Self::sync_window(window, cx, behaviour, move |appearance, sizing| {
            build(appearance, sizing)
        });
        Subscription::join(colors, screen)
    }
}

/// `quad`, a control that only its fill shows, with an edge in a theme that asks for one (`theme.parts.edges`).
pub(crate) fn edged(quad: PaintQuad, cx: &App) -> PaintQuad {
    let theme = cx.theme();
    match theme.parts.edges && !quad.background.is_transparent() {
        true => quad
            .border_widths(theme.size.border_width)
            .border_color(theme.colors.input),
        false => quad,
    }
}
