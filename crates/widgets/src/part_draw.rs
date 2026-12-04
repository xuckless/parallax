//! What the shared parts draw (docs/widgets-parts.md): the focus ring outside the border (G21), its animated overlay,
//! and the triangle behind the popover arrow (G23) and the scrollbar arrows (G28). Each is read from
//! [`PartTokens`](crate::part_tokens::PartTokens); the decisions are pure functions the tests drive.

use std::{cell::Cell, rc::Rc};

use gpui::{
    AnyElement, App, BorderStyle, Bounds, BoxShadow, Corners, Div, ElementId, FocusHandle, Hsla,
    InteractiveElement as _, IntoElement, ParentElement as _, PathBuilder, Pixels, Point,
    StyleRefinement, Styled, Window, canvas, div, point, px, quad, transparent_black,
};
use parallax_motion::{Motion, chain::Look};

use crate::part_tokens::{MenuOpen, RingTokens};
use crate::popup::OnPosition;
use crate::{ActiveTheme as _, Placement, ResolvedPosition, StyledExt as _, Theme};

/// The ring as box shadows: a gap in the page colour `offset` wide (none at zero), then the ring `width` wide.
pub(crate) fn ring_shadows(
    ring: RingTokens,
    width: Pixels,
    color: Hsla,
    page: Hsla,
) -> Vec<BoxShadow> {
    let spread =
        |spread: Pixels, color: Hsla| BoxShadow::new(px(0.), px(0.), color).spread_radius(spread);
    let ring_shadow = spread(ring.offset + width, color);
    match ring.offset > px(0.) {
        true => vec![ring_shadow, spread(ring.offset, page)],
        false => vec![ring_shadow],
    }
}

/// How far outside a thumb the ring's box reaches, and the ring's width: today's (gap and band one focus-ring width
/// each) or the look's `offset + width` and `width`.
pub(crate) fn ring_band(ring: RingTokens, focus_ring_width: Pixels) -> (Pixels, Pixels) {
    match ring.width {
        None => (focus_ring_width * 2., focus_ring_width),
        Some(width) => (ring.offset + width, width),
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
            box_shadow: Some(ring_shadows(
                ring,
                width,
                theme.colors.ring,
                theme.colors.background,
            )),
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
/// and `animate`. It draws only while the element is focused (by keyboard, or any way when `keyboard_only` is false: a
/// text field) or moving, and asks for frames only while it moves. Pair it with [`ring_style`]`(theme, true)`.
pub(crate) fn ring_overlay(
    id: impl Into<ElementId>,
    handle: &FocusHandle,
    radius: Pixels,
    keyboard_only: bool,
    window: &mut Window,
    cx: &mut App,
) -> Option<AnyElement> {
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
        div()
            .absolute()
            .size_full()
            .top_0()
            .left_0()
            .child(
                canvas(
                    |_, _, _| {},
                    move |bounds: Bounds<Pixels>, _, window, cx| {
                        let visible = handle.is_focused(window)
                            && (!keyboard_only || window.last_input_was_keyboard());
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
            )
            .into_any_element(),
    )
}

/// Strokes `points` (a polyline in the unit box of `bounds`, mirrored left to right when `mirror`) in `color`: the
/// chevrons, ticks and glyphs the widgets draw because the web's embedded fonts have none.
pub(crate) fn stroke_polyline(
    window: &mut Window,
    bounds: Bounds<Pixels>,
    points: &[(f32, f32)],
    mirror: bool,
    stroke: Pixels,
    color: Hsla,
) {
    let at = |&(x, y): &(f32, f32)| {
        let x = if mirror { 1. - x } else { x };
        point(
            bounds.origin.x + bounds.size.width * x,
            bounds.origin.y + bounds.size.height * y,
        )
    };
    let mut path = PathBuilder::stroke(stroke);
    for (index, unit) in points.iter().enumerate() {
        match index {
            0 => path.move_to(at(unit)),
            _ => path.line_to(at(unit)),
        }
    }
    if let Ok(path) = path.build() {
        window.paint_path(path, color);
    }
}

/// A solid triangle filling its box, its tip toward `toward` (the popover arrow points at the anchor, the scrollbar's
/// start arrow up or left), turned about the box's centre by `turn` half turns (an expander's arrow turns from down to
/// up as it opens; 0 for a still arrow).
pub(crate) fn triangle(toward: Placement, turn: f32, color: Hsla) -> impl IntoElement + Styled {
    canvas(
        |_, _, _| {},
        move |bounds, _, window, _| {
            let centre = bounds.center();
            let (sin, cos) = (turn * std::f32::consts::PI).sin_cos();
            let at = |x: f32, y: f32| {
                let (dx, dy) = (
                    bounds.size.width * (x - 0.5),
                    bounds.size.height * (y - 0.5),
                );
                point(
                    centre.x + dx * cos - dy * sin,
                    centre.y + dx * sin + dy * cos,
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

/// Where a popup landed against what it opened from, as the positioner last resolved it (the popup reports it while
/// painting, so the next frame's render reads it): the popover arrow (G23) and the menu's grow-from-anchor start (G9).
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Anchored {
    /// The side of the anchor the popup is on; `None` for a popup placed at a corner of a point.
    pub placement: Option<Placement>,
    /// The trigger's bounds (a zero-size box at the point for a corner-placed popup).
    pub target: Bounds<Pixels>,
    /// The popup's resolved bounds.
    pub popup: Bounds<Pixels>,
}

/// One popup's [`Anchored`], shared between its render and its position callback.
pub(crate) type AnchoredCell = Rc<Cell<Option<Anchored>>>;

impl Anchored {
    pub(crate) fn new(position: ResolvedPosition, target: Bounds<Pixels>) -> Self {
        Self {
            placement: position.placement,
            target,
            popup: position.bounds,
        }
    }

    /// The point of the popup that stays put while it grows, in fractions of its size: on the edge facing the anchor,
    /// across from the anchor's centre (a corner-placed popup: the anchor point itself).
    pub(crate) fn grows_from(&self) -> Point<f32> {
        let along = |centre: Pixels, start: Pixels, length: Pixels| {
            (f32::from(centre - start) / f32::from(length).max(1.)).clamp(0., 1.)
        };
        let centre = self.target.center();
        let x = along(centre.x, self.popup.left(), self.popup.size.width);
        let y = along(centre.y, self.popup.top(), self.popup.size.height);
        match self.placement {
            Some(Placement::Bottom) => point(x, 0.),
            Some(Placement::Top) => point(x, 1.),
            Some(Placement::Right) => point(0., y),
            Some(Placement::Left) => point(1., y),
            None => point(x, y),
        }
    }
}

/// The callback that records where a popup landed in `cell`, then tells `then` (the app's own, if any).
pub(crate) fn record_anchor(cell: &AnchoredCell, then: Option<OnPosition>) -> OnPosition {
    let cell = cell.clone();
    Box::new(move |position, target| {
        cell.set(Some(Anchored::new(position, target)));
        if let Some(then) = &then {
            then(position, target);
        }
    })
}

/// G9: the scale a menu is at while it opens, `reveal` 0 to 1: from `start_scale` up to 1. `None` for a look that does
/// not grow (the default), so nothing is wrapped.
pub(crate) fn open_scale(open: MenuOpen, reveal: f32) -> Option<f32> {
    match open {
        MenuOpen::InPlace => None,
        MenuOpen::FromAnchor { start_scale } => {
            Some(start_scale + (1. - start_scale) * reveal.clamp(0., 1.))
        }
    }
}

/// G9: `content` growing from where it is anchored, as the theme's `menu_open` says; unchanged for the default look
/// or before the popup has reported its place.
pub(crate) fn grow_from_anchor(
    content: AnyElement,
    open: MenuOpen,
    reveal: f32,
    anchored: &AnchoredCell,
) -> AnyElement {
    match (open_scale(open, reveal), anchored.get()) {
        (Some(scale), Some(anchored)) => Look::Scale {
            scale,
            alignment: anchored.grows_from(),
        }
        .wrap(content),
        (None, _) | (_, None) => content,
    }
}

/// G23: where a popover's arrow sits.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct ArrowPlace {
    /// The way the tip points: at the anchor.
    pub toward: Placement,
    /// The arrow's centre along the popup's edge, from the edge's start.
    pub along: Pixels,
}

/// The arrow for a popup at `anchored`, `size` tall, kept `inset` clear of the popup's corners (its radius); `None`
/// for a corner-placed popup, which points at nothing.
pub(crate) fn arrow_place(anchored: Anchored, size: Pixels, inset: Pixels) -> Option<ArrowPlace> {
    let placement = anchored.placement?;
    let (centre, start, length) = match placement {
        Placement::Top | Placement::Bottom => (
            anchored.target.center().x,
            anchored.popup.left(),
            anchored.popup.size.width,
        ),
        Placement::Left | Placement::Right => (
            anchored.target.center().y,
            anchored.popup.top(),
            anchored.popup.size.height,
        ),
    };
    let reach = inset + size;
    Some(ArrowPlace {
        toward: placement.opposite(),
        along: (centre - start).max(reach).min((length - reach).max(reach)),
    })
}

/// G23: the arrow's element for `place`, positioned outside the popup's edge in a `relative` wrapper around it.
pub(crate) fn arrow_element(
    place: ArrowPlace,
    size: Pixels,
    color: Hsla,
    style: &StyleRefinement,
) -> Div {
    let wide = size * 2.;
    let glyph = |width, height| {
        div()
            .debug_selector(|| "popover-arrow".into())
            .absolute()
            .w(width)
            .h(height)
            .child(triangle(place.toward, 0., color).size_full())
    };
    match place.toward {
        Placement::Top => glyph(wide, size).top(-size).left(place.along - size),
        Placement::Bottom => glyph(wide, size).bottom(-size).left(place.along - size),
        Placement::Left => glyph(size, wide).left(-size).top(place.along - size),
        Placement::Right => glyph(size, wide).right(-size).top(place.along - size),
    }
    .refine_style(style)
}

/// G27: the width and height of the selection pill (Windows' 3 x 16 indicator); the part's style resizes or recolours it.
const PILL: (Pixels, Pixels) = (px(3.), px(16.));

/// G27: the pill on the leading edge of a selected row, which must be `relative`. Its colour is `primary`
/// unless the part's `style` sets one.
pub(crate) fn selection_pill(primary: Hsla, style: &StyleRefinement) -> impl IntoElement {
    div()
        .debug_selector(|| "selection-pill".into())
        .absolute()
        .left_0()
        .top_0()
        .bottom_0()
        .flex()
        .items_center()
        .child(
            div()
                .w(PILL.0)
                .h(PILL.1)
                .rounded_full()
                .bg(primary)
                .refine_style(style),
        )
}

/// A style's solid background, if it sets one.
pub(crate) fn solid_background(style: &StyleRefinement) -> Option<Hsla> {
    style
        .background
        .as_ref()
        .and_then(|fill| fill.color())
        .and_then(|background| background.as_solid())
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
            let ring = RingTokens {
                width: Some(px(width)),
                offset: px(offset),
                animate: false,
            };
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

    /// G21: the ring's box and band. (name, width, offset) → (outset, width)
    #[test]
    fn a_thumb_ring_follows_the_tokens() {
        let rows = [
            ("today", None, 0., (4., 2.)),
            ("width 3", Some(3.), 0., (3., 3.)),
            ("width 2 offset 2", Some(2.), 2., (4., 2.)),
        ];
        for (name, width, offset, (outset, band)) in rows {
            let ring = RingTokens {
                width: width.map(px),
                offset: px(offset),
                animate: false,
            };
            assert_eq!(ring_band(ring, px(2.)), (px(outset), px(band)), "{name}");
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
            (
                "ring with a gap and no overlay",
                Some(2.),
                true,
                false,
                false,
                1,
            ),
            (
                "animated: the overlay draws",
                Some(2.),
                true,
                true,
                false,
                0,
            ),
        ];
        for (name, width, animate, overlaid, border, shadows) in rows {
            theme.parts.ring = RingTokens {
                width: width.map(px),
                offset: px(0.),
                animate,
            };
            let style = ring_style(&theme, overlaid);
            assert_eq!(style.border_color.is_some(), border, "{name}");
            assert_eq!(style.box_shadow.map_or(0, |s| s.len()), shadows, "{name}");
        }
    }

    fn anchored(
        placement: Option<Placement>,
        target: (f32, f32, f32, f32),
        popup: (f32, f32, f32, f32),
    ) -> Anchored {
        let bounds = |(x, y, w, h): (f32, f32, f32, f32)| {
            Bounds::new(point(px(x), px(y)), gpui::size(px(w), px(h)))
        };
        Anchored {
            placement,
            target: bounds(target),
            popup: bounds(popup),
        }
    }

    /// G9: the fixed point of the grow, in fractions of the popup. (name, anchored, point)
    #[test]
    fn a_popup_grows_from_the_edge_facing_its_anchor() {
        let trigger = (50., 0., 20., 20.);
        let rows = [
            (
                "below, anchor centre at 40%",
                anchored(Some(Placement::Bottom), trigger, (20., 24., 100., 60.)),
                (0.4, 0.),
            ),
            (
                "above",
                anchored(Some(Placement::Top), trigger, (20., -64., 100., 60.)),
                (0.4, 1.),
            ),
            (
                "right of it",
                anchored(
                    Some(Placement::Right),
                    (0., 10., 20., 20.),
                    (24., 0., 100., 60.),
                ),
                (0., 0.333_333),
            ),
            (
                "left of it",
                anchored(
                    Some(Placement::Left),
                    (200., 10., 20., 20.),
                    (96., 0., 100., 60.),
                ),
                (1., 0.333_333),
            ),
            (
                "anchor past the popup clamps",
                anchored(
                    Some(Placement::Bottom),
                    (400., 0., 20., 20.),
                    (20., 24., 100., 60.),
                ),
                (1., 0.),
            ),
            (
                "corner of a point",
                anchored(None, (30., 40., 0., 0.), (30., 40., 100., 60.)),
                (0., 0.),
            ),
        ];
        for (name, anchored, (x, y)) in rows {
            let got = anchored.grows_from();
            assert!(
                (got.x - x).abs() < 1e-3 && (got.y - y).abs() < 1e-3,
                "{name}: {got:?}"
            );
        }
    }

    /// G9: the scale by (origin, start scale, reveal): `None` where the look does not grow.
    #[test]
    fn menus_scale_from_the_start_scale_to_one() {
        let grow = |start_scale| MenuOpen::FromAnchor { start_scale };
        let rows = [
            ("default look", MenuOpen::InPlace, 0.3, None),
            ("closed", grow(0.8), 0., Some(0.8)),
            ("half", grow(0.8), 0.5, Some(0.9)),
            ("open", grow(0.8), 1., Some(1.)),
            ("overshoot clamps", grow(0.8), 1.4, Some(1.)),
        ];
        for (name, open, reveal, scale) in rows {
            assert_eq!(open_scale(open, reveal), scale, "{name}");
        }
    }

    /// G23: the arrow points at the anchor and keeps clear of the corners. (name, anchored, toward, along)
    #[test]
    fn the_arrow_flips_with_the_placement_and_keeps_off_the_corners() {
        let trigger = (50., 0., 20., 20.);
        let rows = [
            (
                "popup below: tip up, centred on the trigger",
                anchored(Some(Placement::Bottom), trigger, (20., 24., 100., 60.)),
                Some((Placement::Top, 40.)),
            ),
            (
                "popup above flips: tip down",
                anchored(Some(Placement::Top), trigger, (20., -64., 100., 60.)),
                Some((Placement::Bottom, 40.)),
            ),
            (
                "popup right: tip left",
                anchored(
                    Some(Placement::Right),
                    (0., 10., 20., 20.),
                    (24., 0., 100., 60.),
                ),
                Some((Placement::Left, 20.)),
            ),
            (
                "popup left: tip right",
                anchored(
                    Some(Placement::Left),
                    (200., 10., 20., 20.),
                    (96., 0., 100., 60.),
                ),
                Some((Placement::Right, 20.)),
            ),
            (
                "trigger far left clamps to the corner's clearance",
                anchored(
                    Some(Placement::Bottom),
                    (0., 0., 10., 20.),
                    (20., 24., 100., 60.),
                ),
                Some((Placement::Top, 16.)),
            ),
            (
                "trigger far right clamps",
                anchored(
                    Some(Placement::Bottom),
                    (500., 0., 10., 20.),
                    (20., 24., 100., 60.),
                ),
                Some((Placement::Top, 84.)),
            ),
            (
                "a corner-placed popup points at nothing",
                anchored(None, (30., 40., 0., 0.), (30., 40., 100., 60.)),
                None,
            ),
        ];
        for (name, anchored, want) in rows {
            let got = arrow_place(anchored, px(8.), px(8.)).map(|p| (p.toward, f32::from(p.along)));
            assert_eq!(got, want, "{name}");
        }
    }
}
