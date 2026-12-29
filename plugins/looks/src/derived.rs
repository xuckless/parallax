//! Rows every look gives the widgets added for GNOME parity where the widget's own default is not the look, derived
//! from the look's own tokens until each look measures its own. Only rows that change the look: a level bar's round
//! trough and fill and a banner's accent strip are the widgets' defaults, and an expander's header and a spin
//! button's steppers are buttons, rounded by the look's button sheet. A look calls [`rows`] after building its sheet,
//! then overrides what it knows (Donux). To add a widget: a line here.

use std::time::Duration;

use parallax::gpui::{Pixels, Styled, px};
use parallax::motion::{Curves, Spring, Timing};
use parallax::widgets::text_field::TextFieldPart;
use parallax::widgets::{
    CardPart, CarouselPart, CheckDraw, ColorTokens, ControlSize, ExpanderPart, FeedbackTokens,
    FieldPart, ItemMark, MenuOpen, NavMetrics, NavigationDrawerPart, PressMorph, RadiusTokens,
    SearchBarPart, SplitButtonPart, StyleSheet, TabBarShape, Theme, ThemeStyles,
};

/// The neutral `theme` a look starts from, moving as it did when the looks were made: the neutral theme has since got
/// motion and corners of its own (docs/widgets-theme.md); the looks are frozen. A look's own rows go over it.
pub(crate) fn start(mut theme: Theme) -> Theme {
    let timed = |ms, curve| Timing::new(Duration::from_millis(ms), curve);
    let calm = |ms| Spring {
        overshoot_clamping: true,
        ..Spring::with_duration(Duration::from_millis(ms), 1.)
    };
    let m = &mut theme.motion;
    m.open = timed(150, Curves::EASE_OUT).into();
    m.close = timed(120, Curves::EASE_OUT).into();
    m.sheet = calm(300).into();
    m.sheet_close = m.close.clone();
    m.hover = timed(100, Curves::EASE).into();
    m.toggle = timed(150, Curves::EASE_OUT).into();
    m.glide = calm(150).into();
    m.fast_spatial = timed(150, Curves::EASE_OUT).into();
    m.indicator = timed(250, Curves::EASE_OUT).into();
    m.tab_bar = None;
    m.swipe = Spring::SNAPPY.into();
    m.refresh_snap = timed(150, Curves::EASE_OUT).into();
    m.refresh_dismiss = timed(120, Curves::EASE_OUT).into();
    theme.feedback = feedback(theme.feedback);
    theme.radius = RadiusTokens::CIRCULAR;
    let p = &mut theme.parts;
    p.press_morph = PressMorph::default();
    p.check = CheckDraw::default();
    p.centre_ink = false;
    p.menu_open = MenuOpen::FromAnchor {
        start_scale: 1. / std::f32::consts::GOLDEN_RATIO,
    };
    p.track.thumb_grows = None;
    theme
}

/// The neutral `tokens`, moving as they did when the looks were made ([`start`]).
pub(crate) fn feedback(mut tokens: FeedbackTokens) -> FeedbackTokens {
    let timed = |ms, curve| Timing::new(Duration::from_millis(ms), curve);
    let m = &mut tokens.motion;
    m.toast_enter = timed(400, Curves::EASE_OUT).into();
    m.toast_exit = timed(320, Curves::EASE_IN).into();
    m.toast_reflow = Spring::with_duration(Duration::from_millis(400), 1.).into();
    m.toast_settle = Spring::SNAPPY.into();
    m.progress = timed(250, Curves::EASE_OUT).into();
    tokens
}

/// `theme` with the sizes the looks were drawn at, under their own rows: a field as tall as the touch target, a search
/// bar and a drawer's rows the large control's. The neutral theme has since drawn them smaller; the looks are frozen.
pub(crate) fn kept(mut theme: Theme) -> Theme {
    let (size, styles) = (&theme.size, &mut theme.styles);
    let (medium, large) = (
        size.control(ControlSize::Medium),
        size.control(ControlSize::Large),
    );
    let touch = size.min_touch_target;
    let field = medium.height.max(touch);
    let corner = (theme.radius.md * (large.height / medium.height)).round();
    styles.text_field = StyleSheet::default()
        .part(TextFieldPart::Field, |s| s.min_h(field))
        .then(&styles.text_field);
    for sheet in [&mut styles.date_field, &mut styles.time_field] {
        *sheet = StyleSheet::default()
            .part(FieldPart::Field, |s| s.min_h(field))
            .then(sheet);
    }
    styles.search_bar = StyleSheet::default()
        .part(SearchBarPart::Root, |s| {
            s.min_h(large.height.max(touch))
                .px(large.padding_x)
                .gap(large.gap)
                .rounded(corner)
        })
        .then(&styles.search_bar);
    let (padding, between) = (large.padding_x, theme.lists.card_padding);
    theme.styles.navigation_drawer = StyleSheet::default()
        .part(NavigationDrawerPart::Item, |s| {
            s.min_h(large.height.max(touch)).px(padding).rounded(corner)
        })
        .part(NavigationDrawerPart::ItemIndicator, |s| s.rounded(corner))
        .then(&theme.styles.navigation_drawer);
    theme.styles.expander = StyleSheet::default()
        .part(ExpanderPart::Header, |s| s.py(px(0.)))
        .then(&theme.styles.expander);
    theme.styles.card = StyleSheet::default()
        .part(CardPart::Content, |s| s.pt(between))
        .then(&theme.styles.card);
    // The neutral bar floats and fills the chosen icon; a look's was docked, its mark a pill.
    if theme.size.nav.tab_bar_shape == NavMetrics::NEUTRAL.tab_bar_shape {
        theme.size.nav.tab_bar_shape = TabBarShape::Docked;
    }
    theme.size.nav.item_mark = ItemMark::Pill;
    theme
}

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
