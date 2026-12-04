//! Rows every look gives the widgets added for GNOME parity (level bar, banner, expander, spin button, split button,
//! carousel), derived from the look's own tokens until each look measures its own. A look calls [`rows`] after
//! building its sheet, then overrides what it knows (Donux). To add a widget: a line here and a row in the test.

use parallax::gpui::{Pixels, Styled};
use parallax::widgets::{
    BannerPart, CarouselPart, ColorTokens, ExpanderPart, LevelBarPart, SpinButtonPart,
    SplitButtonPart, ThemeStyles,
};

/// `styles` with the parity widgets' rows from `colors` and the look's control radius `radius`.
pub(crate) fn rows(mut styles: ThemeStyles, colors: &ColorTokens, radius: Pixels) -> ThemeStyles {
    let s = &mut styles;
    s.level_bar = s
        .level_bar
        .clone()
        .part(LevelBarPart::Trough, |s| s.rounded_full())
        .part(LevelBarPart::Fill, |s| s.rounded_full());
    s.banner = s.banner.clone().part(BannerPart::Strip, |s| {
        s.bg(colors.accent).text_color(colors.accent_foreground)
    });
    s.expander = s
        .expander
        .clone()
        .part(ExpanderPart::Header, |s| s.rounded(radius));
    s.spin_button = s
        .spin_button
        .clone()
        .part(SpinButtonPart::Stepper, |s| s.rounded(radius));
    s.split_button = s
        .split_button
        .clone()
        .part(SplitButtonPart::Separator, |s| s.bg(colors.border));
    s.carousel = s
        .carousel
        .clone()
        .part(CarouselPart::Viewport, |s| s.rounded(radius));
    styles
}

#[cfg(test)]
mod tests {
    use parallax::gpui::StyleRefinement;
    use parallax::platform::behaviour::current_behaviour;
    use parallax::widgets::Appearance;

    use super::*;
    use crate::{LOOKS, Look};

    /// Every look but the neutral one (whose sheet is empty by the styling contract) gives each parity widget a
    /// row, in both appearances.
    #[test]
    fn every_look_styles_the_parity_widgets() {
        let behaviour = current_behaviour().expect("the host target has a behaviour row");
        let blank = format!("{:?}", StyleRefinement::default());
        for (name, look) in LOOKS.into_iter().filter(|(_, l)| *l != Look::Neutral) {
            for appearance in [Appearance::Light, Appearance::Dark] {
                let s = look.theme(appearance, &behaviour).styles;
                let rows = [
                    ("level bar", s.level_bar.resolve(LevelBarPart::Fill, &[])),
                    ("banner", s.banner.resolve(BannerPart::Strip, &[])),
                    ("expander", s.expander.resolve(ExpanderPart::Header, &[])),
                    (
                        "spin button",
                        s.spin_button.resolve(SpinButtonPart::Stepper, &[]),
                    ),
                    (
                        "split button",
                        s.split_button.resolve(SplitButtonPart::Separator, &[]),
                    ),
                    ("carousel", s.carousel.resolve(CarouselPart::Viewport, &[])),
                ];
                for (widget, style) in rows {
                    assert_ne!(
                        format!("{style:?}"),
                        blank,
                        "{name} {appearance:?}: {widget}"
                    );
                }
            }
        }
    }
}
