//! What the shared parts draw (docs/widgets-parts.md): the focus ring outside the border (G21), its animated overlay,
//! and the triangle behind the popover arrow (G23) and the scrollbar arrows (G28). Each is read from
//! [`PartTokens`](crate::part_tokens::PartTokens); the decisions are pure functions the tests drive.

use gpui::{
    App, Bounds, BoxShadow, BorderStyle, Corners, ElementId, FocusHandle, Hsla, InteractiveElement as _,
    IntoElement, ParentElement as _, PathBuilder, Pixels, StyleRefinement, Styled, Window, canvas, div,
    point, px, quad, transparent_black,
};
use parallax_motion::Motion;

use crate::part_tokens::RingTokens;
use crate::{ActiveTheme as _, Placement, Theme};

/// The ring as box shadows: a gap in the page colour `offset` wide (none at zero), then the ring `width` wide.
pub(crate) fn ring_shadows(ring: RingTokens, width: Pixels, color: Hsla, page: Hsla) -> Vec<BoxShadow> {
    let spread = |spread: Pixels, color: Hsla| {
        BoxShadow::new(px(0.), px(0.), color).spread_radius(spread)
    };
    let ring_shadow = spread(ring.offset + width, color);
    match ring.offset > px(0.) {
        true => vec![ring_shadow, spread(ring.offset, page)],
        false => vec![ring_shadow],
    }
}

/// The style a keyboard-focused control takes: today's border colour, or (with `parts.ring.width`) the ring outside the
/// border. `overlaid`: the widget draws an animated [`ring_overlay`] when `animate` is set, so the style adds nothing.
pub(crate) fn ring_style(theme: &Theme, overlaid: bool) -> StyleRefinement {
    let ring = theme.parts.ring;
    match (ring.width, ring.animate && overlaid) {
        (None, _) => StyleRefinement::default().border_color(theme.colors.ring),
        (Some(_), true) => StyleRefinement::default(),
        (Some(width), false) => StyleRefinement {
            box_shadow: Some(ring_shadows(ring, width, theme.colors.ring, theme.colors.background)),
            ..Default::default()
        },
    }
}

/// Flutter-free ring animation frame: at progress `p` (0 hidden, 1 at rest) the ring is `p` opaque and `(1 - p) * width`
/// wider, so it shrinks to rest (a focus ring that animates in). (opacity, extra spread)
pub(crate) fn ring_frame(width: Pixels, p: f32) -> (f32, Pixels) {
    (p.clamp(0., 1.), width * (1. - p).clamp(0., 1.))
}

/// An animated focus ring for `handle`'s element, which must be `relative`: `None` unless the look sets a ring width
/// and `animate`. It draws only while the element is keyboard-focused or moving, and asks for frames only while it
/// moves. Pair it with [`ring_style`]`(theme, true)`.
pub(crate) fn ring_overlay(
    id: impl Into<ElementId>,
    handle: &FocusHandle,
    radius: Pixels,
    window: &mut Window,
    cx: &mut App,
) -> Option<impl IntoElement> {
    let theme = cx.theme();
    let (ring, color) = (theme.parts.ring, theme.colors.ring);
    let width = ring.width.filter(|_| ring.animate)?;
    let transition = theme.motion.hover.clone();
    let reduce = theme.motion.reduce_motion;
    let state = window.use_keyed_state(id.into(), cx, move |_, _| {
        Motion::new(0f32).with_reduce_motion(reduce)
    });
    let handle = handle.clone();
    Some(
        div().absolute().size_full().top_0().left_0().child(
            canvas(
                |_, _, _| {},
                move |bounds: Bounds<Pixels>, _, window, cx| {
                    let visible = handle.is_focused(window) && window.last_input_was_keyboard();
                    let p = state.update(cx, |motion, cx| {
                        motion.to(f32::from(u8::from(visible)), transition.clone());
                        motion.sample(window, cx)
                    });
                    if p <= 0. {
                        return;
                    }
                    let (opacity, grow) = ring_frame(width, p);
                    let reach = ring.offset + width + grow;
                    window.paint_quad(quad(
                        bounds.dilate(reach),
                        Corners::all(radius + reach),
                        transparent_black(),
                        width,
                        color.opacity(opacity),
                        BorderStyle::Solid,
                    ));
                },
            )
            .absolute()
            .size_full(),
        ),
    )
}

/// A solid triangle filling its box, its tip toward `toward` (the popover arrow points at the anchor, the scrollbar's
/// start arrow up or left).
pub(crate) fn triangle(toward: Placement, color: Hsla) -> impl IntoElement + Styled {
    canvas(
        |_, _, _| {},
        move |bounds, _, window, _| {
            let at = |x: f32, y: f32| {
                point(
                    bounds.origin.x + bounds.size.width * x,
                    bounds.origin.y + bounds.size.height * y,
                )
            };
            let [tip, a, b] = match toward {
                Placement::Top => [at(0.5, 0.), at(0., 1.), at(1., 1.)],
                Placement::Bottom => [at(0.5, 1.), at(0., 0.), at(1., 0.)],
                Placement::Left => [at(0., 0.5), at(1., 0.), at(1., 1.)],
                Placement::Right => [at(1., 0.5), at(0., 0.), at(0., 1.)],
            };
            let mut path = PathBuilder::fill();
            path.move_to(tip);
            path.line_to(a);
            path.line_to(b);
            path.close();
            if let Ok(path) = path.build() {
                window.paint_path(path, color);
            }
        },
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    /// G21: the shadows a ring draws. (name, offset, width) → (spreads outermost first)
    #[test]
    fn the_ring_is_a_gap_then_a_band() {
        let rows = [
            ("flush", 0., 2., vec![2.]),
            ("offset 2", 2., 2., vec![4., 2.]),
            ("offset 3 wide 3", 3., 3., vec![6., 3.]),
        ];
        for (name, offset, width, spreads) in rows {
            let ring = RingTokens { width: Some(px(width)), offset: px(offset), animate: false };
            let got: Vec<f32> = ring_shadows(ring, px(width), Hsla::default(), Hsla::default())
                .iter()
                .map(|shadow| f32::from(shadow.spread_radius))
                .collect();
            assert_eq!(got, spreads, "{name}");
        }
    }

    /// G21: the animation frame. (name, progress) → (opacity, extra spread)
    #[test]
    fn the_ring_shrinks_to_rest() {
        let rows = [
            ("hidden", 0., 0., 2.),
            ("half", 0.5, 0.5, 1.),
            ("at rest", 1., 1., 0.),
            ("overshoot clamps", 1.5, 1., 0.),
        ];
        for (name, p, opacity, grow) in rows {
            assert_eq!(ring_frame(px(2.), p), (opacity, px(grow)), "{name}");
        }
    }

    /// G21: the style by (ring width, animate, overlaid): which of border colour, shadows or nothing.
    #[test]
    fn the_style_follows_the_ring_tokens() {
        let mut theme = crate::Theme::neutral(
            crate::Appearance::Light,
            parallax_platform::behaviour::behaviour(Some(parallax_platform::Target::Linux))
                .expect("every target has a row"),
        );
        // (name, width, animate, overlaid, border colour set, shadows)
        let rows = [
            ("today", None, false, false, true, 0),
            ("today ignores animate", None, true, true, true, 0),
            ("ring", Some(2.), false, false, false, 1),
            ("ring with a gap and no overlay", Some(2.), true, false, false, 1),
            ("animated: the overlay draws", Some(2.), true, true, false, 0),
        ];
        for (name, width, animate, overlaid, border, shadows) in rows {
            theme.parts.ring = RingTokens { width: width.map(px), offset: px(0.), animate };
            let style = ring_style(&theme, overlaid);
            assert_eq!(style.border_color.is_some(), border, "{name}");
            assert_eq!(style.box_shadow.map_or(0, |s| s.len()), shadows, "{name}");
        }
    }
}
