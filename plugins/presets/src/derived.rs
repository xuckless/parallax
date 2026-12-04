//! Rows every look gives the widgets added for GNOME parity where the widget's own default is not the look, derived
//! from the look's own tokens until each look measures its own. Only rows that change the look: a level bar's round
//! trough and fill and a banner's accent strip are the widgets' defaults, and an expander's header and a spin
//! button's steppers are buttons, rounded by the look's button sheet. A look calls [`rows`] after building its sheet,
//! then overrides what it knows (Donux). To add a widget: a line here.

use parallax::gpui::{Pixels, Styled};
use parallax::widgets::{CarouselPart, ColorTokens, SplitButtonPart, ThemeStyles};

/// `styles` with the parity widgets' rows from `colors` and the look's control radius `radius`.
pub(crate) fn rows(mut styles: ThemeStyles, colors: &ColorTokens, radius: Pixels) -> ThemeStyles {
    // The split line in the look's border colour, not the widget's faded label colour.
    styles.split_button = styles
        .split_button
        .part(SplitButtonPart::Separator, |s| s.bg(colors.border));
    // Pages clipped to the look's control corners (the widget's viewport is square).
    styles.carousel = styles
        .carousel
        .part(CarouselPart::Viewport, |s| s.rounded(radius));
    styles
}
