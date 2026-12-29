//! What the shared parts draw (docs/widgets-parts.md): the focus ring round every widget (G21) and the triangle behind the popover arrow (G23) and the scrollbar arrows (G28). Each is read from
//! [`PartTokens`](crate::part_tokens::PartTokens); the decisions are pure functions the tests drive.

use std::{cell::Cell, rc::Rc};

use gpui::{
    AbsoluteLength, AnyElement, App, BorderStyle, Bounds, BoxShadow, CornerShape, Corners, Div,
    ElementId, FocusHandle, Hsla, InteractiveElement as _, IntoElement, ParentElement, PathBuilder,
    Pixels, Point, StyleRefinement, Styled, Window, canvas, div, point, px, quad,
    transparent_black,
};
use parallax_icons::{Icon, icon};
use parallax_motion::{Motion, chain::Look};

use crate::part_tokens::{MenuOpen, RingTokens};
use crate::popup::OnPosition;
use crate::unfold::{From, Unfolding, unfold};
use crate::{
    ActiveTheme as _, ControlSize, Placement, ResolvedPosition, SizeTokens, StyledExt as _, Theme,
};

/// The mark of every small close or clear button: the icon set's "x" at that button's icon size. A font's "×" sits small
/// and below the line.
pub(crate) fn close_mark(cx: &App) -> Icon {
    icon("x").size(cx.theme().size.control(ControlSize::Small).icon_size)
}

/// How wide what shows of a [`close_mark`] is: its strokes run from 5 to 19 of the icon's 24 units, their ends included.
pub(crate) fn close_mark_width(size: &SizeTokens) -> Pixels {
    size.control(ControlSize::Small).icon_size * 14. / 24.
}

/// A small control in a row of words: it takes `width` (its own by default) by `height` of the row and is centred on that
/// box, so what it shows sits on the line. The rest of its hit area lies over the room around it and is as large as ever.
pub(crate) fn inline_control(
    control: impl IntoElement,
    width: Option<Pixels>,
    height: Pixels,
) -> Div {
    let place = div().flex().flex_none().items_center().justify_center();
    match width {
        Some(width) => place.w(width),
        None => place,
    }
    .h(height)
    .child(div().flex_none().child(control))
}

/// How far the hit area of a control `shown` px long reaches past each end: what another control beside it keeps off it, so
/// neither covers the other's, and what may lie over the padding round it.
pub(crate) fn inline_reach(hit: Pixels, shown: Pixels) -> Pixels {
    ((hit - shown) / 2.).max(Pixels::ZERO)
}

/// Where a focus ring goes round its element.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum RingPlace {
    /// Outside its edge, across `theme.parts.ring.offset`: every control.
    Outside,
    /// Along the inside of its edge: rows, tabs and scroll areas, whose container clips what is outside them.
    Inside,
}

/// The ring's reach outside the element (none inside it) and its width.
fn ring_band(ring: RingTokens, focus_ring_width: Pixels, place: RingPlace) -> (Pixels, Pixels) {
    let width = ring.width.unwrap_or(focus_ring_width);
    match place {
        RingPlace::Outside => (ring.offset + width, width),
        RingPlace::Inside => (Pixels::ZERO, width),
    }
}

/// The ring for an element that clips what it holds (a card), as box shadows under it: the ring, then the gap in the
/// page's colour, then the element's own `shadows`.
pub(crate) fn ring_shadows(theme: &Theme, shadows: &[BoxShadow]) -> StyleRefinement {
    if !theme.parts.ring.visible {
        return StyleRefinement::default();
    }
    let (reach, width) = ring_band(
        theme.parts.ring,
        theme.size.focus_ring_width,
        RingPlace::Outside,
    );
    let band =
        |spread: Pixels, color: Hsla| BoxShadow::new(px(0.), px(0.), color).spread_radius(spread);
    let bands = [
        band(reach, theme.colors.ring),
        band(reach - width, theme.colors.background),
    ];
    StyleRefinement::default().shadow(bands.into_iter().chain(shadows.iter().cloned()).collect())
}

/// The ring at progress `p` (0 hidden, 1 at rest): `p` opaque and `(1 - p) * width` further out, so it shrinks to rest.
/// (opacity, extra reach)
pub(crate) fn ring_frame(width: Pixels, p: f32) -> (f32, Pixels) {
    (p.clamp(0., 1.), width * (1. - p).clamp(0., 1.))
}

/// Whether `handle`'s element has focus from the keyboard (CSS `:focus-visible`): when a theme that shows a focus ring
/// draws one.
pub fn focus_visible(handle: &FocusHandle, window: &Window) -> bool {
    handle.is_focused(window) && window.last_input_was_keyboard()
}

/// The mark on the item inside a widget that the keyboard is on (a tab, a day, a swatch) in a theme that shows no ring:
/// `hover`, the item's hover look. A whole widget (a button, a field, a card) gets no mark.
pub(crate) fn key_fill(theme: &Theme, hover: StyleRefinement) -> Option<StyleRefinement> {
    (!theme.parts.ring.visible).then_some(hover)
}

/// Whether a generic widget draws its ring part: [`focus_visible`], in a theme that shows the ring.
pub(crate) fn ring_visible(handle: &FocusHandle, window: &Window, cx: &App) -> bool {
    cx.theme().parts.ring.visible && focus_visible(handle, window)
}

/// Whether a generic widget marks the item the keyboard is on by a fill: [`focus_visible`], in a theme that shows no
/// ring.
pub(crate) fn key_visible(handle: &FocusHandle, window: &Window, cx: &App) -> bool {
    !cx.theme().parts.ring.visible && focus_visible(handle, window)
}

/// `element` with the theme's focus ring round it while `shown` (mostly [`focus_visible`]); unchanged in a theme that
/// shows no ring (`theme.parts.ring.visible`, off in the neutral look). Call it last, on the element
/// whose shape the ring follows: it reads the corners and border the element's style has by then. The ring is drawn over
/// the page, so it takes no room and an element that clips its children needs [`RingPlace::Inside`].
///
/// ```ignore
/// let shown = parallax::widgets::focus_visible(&handle, window);
/// focus_ring(div().rounded(px(8.)).child("Play"), "play-ring", shown, RingPlace::Outside, window, cx)
/// ```
pub fn focus_ring<E: ParentElement + Styled>(
    mut element: E,
    id: impl Into<ElementId>,
    shown: bool,
    place: RingPlace,
    window: &mut Window,
    cx: &mut App,
) -> E {
    let theme = cx.theme();
    if !shown || !theme.parts.ring.visible {
        return element;
    }
    let (ring, color, squircles) = (theme.parts.ring, theme.colors.ring, theme.radius.shape);
    let (reach, width) = ring_band(ring, theme.size.focus_ring_width, place);
    let p = match ring.animate {
        false => 1.,
        true => {
            let transition = theme.motion.hover.clone();
            let reduce = theme.motion.reduce_motion;
            let state = window.use_keyed_state(id.into(), cx, move |_, _| {
                Motion::new(0f32).with_reduce_motion(reduce).keeping_speed()
            });
            state.update(cx, |motion, cx| {
                motion.to(1., transition);
                motion.sample(window, cx)
            })
        }
    };
    let (opacity, grow) = ring_frame(width, p);
    let reach = match place {
        RingPlace::Outside => reach + grow,
        RingPlace::Inside => reach,
    };
    let rem = window.rem_size();
    let style = element.style();
    let length = |length: Option<AbsoluteLength>| length.map_or(px(0.), |l| l.to_pixels(rem));
    let (radii, shape) = (style.corner_radii.clone(), style.corner_shape);
    // Parallel to the element's own: `RadiusTokens::within`, outwards. An OS look whose theme is circular keeps its ring,
    // whatever shape it gives a control.
    let further = match (squircles, shape) {
        (CornerShape::Continuous, Some(CornerShape::Continuous)) => reach * 1.2,
        (_, _) => reach,
    };
    let round = |corner| match length(corner) {
        square if square <= px(0.) => reach,
        radius => (radius + further).max(px(0.)),
    };
    let radii = Corners {
        top_left: round(radii.top_left),
        top_right: round(radii.top_right),
        bottom_right: round(radii.bottom_right),
        bottom_left: round(radii.bottom_left),
    };
    // A child's box is inside the border: the ring starts from the element's outer edge.
    let border = style.border_widths.clone();
    let [top, right, bottom, left] =
        [border.top, border.right, border.bottom, border.left].map(|side| -length(side) - reach);
    if style.position.is_none() {
        element = element.relative();
    }
    element.child(
        div()
            .debug_selector(|| "focus-ring".into())
            .absolute()
            .top(top)
            .right(right)
            .bottom(bottom)
            .left(left)
            .child(
                canvas(
                    |_, _, _| {},
                    move |bounds: Bounds<Pixels>, _, window, _| {
                        window.paint_quad(
                            quad(
                                bounds,
                                radii.clamp_radii_for_quad_size(bounds.size),
                                transparent_black(),
                                width,
                                color.opacity(opacity),
                                BorderStyle::Solid,
                            )
                            .corner_shape(shape.unwrap_or_default()),
                        );
                    },
                )
                .size_full(),
            ),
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

/// How large a chevron is when two share a control's height (stacked steppers), over the control's own icon.
pub(crate) const STACKED_MARK: f32 = 0.75;

/// A solid triangle filling its box, its tip toward `toward` (the popover arrow points at the anchor, the scrollbar's
/// start arrow up or left).
pub(crate) fn triangle(toward: Placement, color: Hsla) -> impl IntoElement + Styled {
    canvas(
        |_, _, _| {},
        move |bounds, _, window, _| {
            let at = |x: f32, y: f32| {
                point(
                    bounds.left() + bounds.size.width * x,
                    bounds.top() + bounds.size.height * y,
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

/// The arrow of what opens a list, `turned` of the way from down (closed) to up (open), whichever way the list opens.
pub(crate) fn list_arrow(turned: f32) -> Icon {
    match turned.clamp(0., 1.) {
        0. => icon("chevron-down"),
        turned => Icon::morph("chevron-down", "chevron-up", turned),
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
        MenuOpen::InPlace | MenuOpen::FromTrigger => None,
        MenuOpen::FromAnchor { start_scale } => {
            Some(start_scale + (1. - start_scale) * reveal.clamp(0., 1.))
        }
    }
}

/// G9: `content` growing from where it is anchored, as the theme's `menu_open` says; unchanged for the default look
/// or before the popup has reported its place. `rows`: the edge the rows of `content` follow ([`by_edge`]).
///
/// [`by_edge`]: crate::unfold::by_edge
pub(crate) fn grow_from_anchor<E: Styled + IntoElement>(
    content: E,
    open: MenuOpen,
    reveal: f32,
    anchored: &AnchoredCell,
    rows: Option<&Unfolding>,
    cx: &App,
) -> AnyElement {
    match (open, open_scale(open, reveal), anchored.get()) {
        (_, Some(scale), Some(anchored)) => Look::Scale {
            scale,
            alignment: anchored.grows_from(),
        }
        .wrap(content.into_any_element()),
        (MenuOpen::FromTrigger, _, Some(anchored)) if reveal < 1. => unfold(
            content,
            reveal,
            From::Trigger(anchored, cx.theme().radius.md),
            rows,
        )
        .into_any_element(),
        (_, _, _) => {
            if let Some(rows) = rows {
                rows.rest();
            }
            content.into_any_element()
        }
    }
}

impl MenuOpen {
    /// The scale a tooltip, or a popover with an arrow, opens from where menus open out of their trigger: the generic
    /// tooltip's first size, 1/φ.
    const SCALED: Self = MenuOpen::FromAnchor {
        start_scale: 1. / std::f32::consts::GOLDEN_RATIO,
    };

    /// How a panel opens that is not its trigger grown larger.
    pub(crate) fn scaled(self) -> Self {
        match self {
            MenuOpen::FromTrigger => Self::SCALED,
            MenuOpen::InPlace | MenuOpen::FromAnchor { .. } => self,
        }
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
            .child(triangle(place.toward, color).size_full())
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

    /// G21: the animation frame. (name, progress) → (opacity, extra reach)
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

    /// G21: the ring's reach and width. (name, width, offset, place) → (reach, width)
    #[test]
    fn the_band_follows_the_tokens() {
        let rows = [
            (
                "the theme's width, flush",
                None,
                0.,
                RingPlace::Outside,
                (2., 2.),
            ),
            (
                "a width of its own",
                Some(3.),
                0.,
                RingPlace::Outside,
                (3., 3.),
            ),
            ("across a gap", None, 4., RingPlace::Outside, (6., 2.)),
            ("inside", None, 4., RingPlace::Inside, (0., 2.)),
        ];
        for (name, width, offset, place, (reach, band)) in rows {
            let ring = RingTokens {
                visible: true,
                width: width.map(px),
                offset: px(offset),
                animate: false,
            };
            assert_eq!(
                ring_band(ring, px(2.), place),
                (px(reach), px(band)),
                "{name}"
            );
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
