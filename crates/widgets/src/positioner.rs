// Ported from longbridge/gpui-kit crates/base/src/positioner.rs @ 57db94a. Copyright 2024 - 2026 Longbridge.
// Apache-2.0, see third_party/gpui-kit/LICENSE.
//
// Changed: the margin also keeps clear of the window's insets (safe area and on-screen keyboard), and the resolved
// position reports the room on its side (`available`, `max_size`), ported from React Aria
// packages/react-aria/src/overlays/calculatePosition.ts (`getAvailableSpace`, `getMaxHeight`) @ 0621b6d. Copyright
// 2020 Adobe. Apache-2.0, see third_party/react-aria/LICENSE. A side-placed popup can follow a moving trigger
// (`tracked_trigger_bounds`, in place of gpui-base's tracked corner). Its tests are the spec: one row per source test.

//! Shared popup positioning: placement on a side of a trigger, flipping to the opposite side, alignment, and
//! clamping into the window (or a boundary).
//!
//! Every anchored surface resolves its position here so that flipping,
//! alignment, and viewport clamping cannot drift apart between popups,
//! tooltips, and menus.

use gpui::{
    Anchor, AnyElement, App, Bounds, Decorations, Display, Edges, Element, GlobalElementId,
    Half as _, HitboxBehavior, InspectorElementId, LayoutId, ParentElement, Pixels, Point,
    Position, Size, Style, Window, point, px,
};

use crate::{LayoutDirection, Placement, layout_direction::Mirror};
use std::{cell::Cell, rc::Rc};

/// Alignment of a popup along the side it is placed on.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub enum Align {
    /// Align with the trigger's leading edge.
    Start,
    /// Center on the trigger.
    #[default]
    Center,
    /// Align with the trigger's trailing edge.
    End,
}

/// How a popup derives its position.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Strategy {
    /// Place `anchor`'s corner of the popup at `position`, then clamp into the
    /// viewport. This reproduces GPUI's `anchored` corner behavior and does not
    /// flip to the opposite side.
    Corner {
        anchor: Anchor,
        position: Point<Pixels>,
    },
    /// Place the popup on `placement`'s side of the trigger, flipping to the
    /// opposite side when it does not fit, then clamp into the viewport.
    Side {
        trigger_bounds: Bounds<Pixels>,
        placement: Option<Placement>,
        align: Align,
        offset: Pixels,
    },
}

/// `Start` is the left edge in LTR and the right edge in RTL: [`LayoutDirection::mirror`] gives the physical one.
impl Mirror for Align {
    fn mirrored(self) -> Self {
        match self {
            Align::Start => Align::End,
            Align::Center => Align::Center,
            Align::End => Align::Start,
        }
    }
}

/// The bounds a popup resolved to, and the side it ended up on.
#[derive(Clone, Copy, Debug, PartialEq)]
#[non_exhaustive]
pub struct ResolvedPosition {
    /// Final popup bounds in window coordinates.
    pub bounds: Bounds<Pixels>,
    /// The side the popup was placed on. `None` for corner positioning, which
    /// has no notion of a side.
    pub placement: Option<Placement>,
    /// The room for the popup: along its side, from the trigger (plus the offset) to the margin; across it, the span
    /// between the margins. A corner-placed popup gets the whole span inside the margins. Content taller or wider
    /// than this scrolls (see [`crate::Popup`]).
    pub available: Size<Pixels>,
}

/// An unstyled element that positions its children as an anchored popup.
///
/// This owns measurement, side selection, alignment, and viewport clamping. It
/// installs no presentation of its own and adds no wrapper element around its
/// children.
pub struct Positioner {
    strategy: Strategy,
    tracked: Option<Tracked>,
    on_position: Option<Box<dyn Fn(ResolvedPosition)>>,
    margin: Pixels,
    boundary: Option<Bounds<Pixels>>,
    occlude: bool,
    children: Vec<AnyElement>,
}

#[doc(hidden)]
pub struct PositionerState {
    child_layout_ids: Vec<LayoutId>,
}

impl Positioner {
    /// Places the popup on a side of `trigger_bounds`, flipping when needed.
    pub fn side(trigger_bounds: Bounds<Pixels>) -> Self {
        Self {
            strategy: Strategy::Side {
                trigger_bounds,
                placement: None,
                align: Align::Center,
                offset: px(0.),
            },
            tracked: None,
            on_position: None,
            margin: px(4.),
            boundary: None,
            occlude: false,
            children: Vec::new(),
        }
    }

    /// Places `anchor`'s corner of the popup at `position`.
    ///
    /// This is the corner-anchoring path used by triggers that were written
    /// against GPUI's `anchored` element. It clamps into the viewport without
    /// changing the requested anchor.
    pub fn corner(anchor: Anchor, position: Point<Pixels>) -> Self {
        Self {
            strategy: Strategy::Corner { anchor, position },
            tracked: None,
            on_position: None,
            margin: px(4.),
            boundary: None,
            occlude: false,
            children: Vec::new(),
        }
    }

    /// Updates the requested corner position.
    ///
    /// This is useful when an animation moves an already-composed popup. It
    /// has no effect on a side-positioned popup.
    pub fn position(mut self, position: Point<Pixels>) -> Self {
        if let Strategy::Corner {
            position: current, ..
        } = &mut self.strategy
        {
            *current = position;
        }
        self
    }

    /// Sets the preferred side. Only meaningful for [`Positioner::side`].
    pub fn placement(mut self, placement: Placement) -> Self {
        if let Strategy::Side {
            placement: slot, ..
        } = &mut self.strategy
        {
            *slot = Some(placement);
        }
        self
    }

    /// Sets the alignment along the chosen side. Only meaningful for
    /// [`Positioner::side`].
    pub fn align(mut self, align: Align) -> Self {
        if let Strategy::Side { align: slot, .. } = &mut self.strategy {
            *slot = align;
        }
        self
    }

    /// Sets the gap between the trigger and the popup. Only meaningful for
    /// [`Positioner::side`].
    pub fn offset(mut self, offset: Pixels) -> Self {
        if let Strategy::Side { offset: slot, .. } = &mut self.strategy {
            *slot = offset;
        }
        self
    }

    // Read after trigger prepaint so an open popup follows a moving trigger.
    pub(crate) fn tracked_trigger_bounds(mut self, bounds: Rc<Cell<Bounds<Pixels>>>) -> Self {
        self.tracked = Some(Tracked::TriggerBounds(bounds));
        self
    }

    /// Observe resolved geometry before children prepaint.
    pub fn on_position(mut self, callback: impl Fn(ResolvedPosition) + 'static) -> Self {
        self.on_position = Some(Box::new(callback));
        self
    }

    /// Blocks the mouse over the positioned popup.
    ///
    /// Off by default, because a tooltip that swallowed the pointer would
    /// un-hover the very trigger keeping it open. An interactive surface — a
    /// popover, a menu, a dropdown — wants it on: what the surface covers is
    /// the surface's, not the panel underneath.
    pub fn occlude(mut self) -> Self {
        self.occlude = true;
        self
    }

    /// Sets the minimum distance kept between the popup and the viewport edge.
    pub fn margin(mut self, margin: Pixels) -> Self {
        self.margin = margin;
        self
    }

    /// Keeps the popup inside `boundary`, in window coordinates, instead of
    /// the whole viewport: it flips and clamps against the boundary's edges.
    /// The viewport's margin still applies where the boundary reaches it.
    pub fn boundary(mut self, boundary: Bounds<Pixels>) -> Self {
        self.boundary = Some(boundary);
        self
    }
}

/// A value of the strategy that a trigger's prepaint updates in the same frame, read when the popup is placed.
enum Tracked {
    TriggerBounds(Rc<Cell<Bounds<Pixels>>>),
}

/// The distance a popup keeps from each window edge: `margin` plus the window's frame (client-side decorations) and
/// its insets (safe area, on-screen keyboard), grown to keep clear of what lies outside `boundary`.
///
/// React Aria bounds the overlay by the visual viewport, which shrinks under the on-screen keyboard; GPUI reports the
/// keyboard as an inset instead, so it is one more margin here.
pub(crate) fn window_margin(
    window: &Window,
    margin: Pixels,
    boundary: Option<Bounds<Pixels>>,
) -> Edges<Pixels> {
    let frame = frame_insets(
        window.window_decorations(),
        window.client_inset().unwrap_or(px(0.)),
    );
    let margin = inset_margin(margin, frame, window.insets().effective());
    match boundary {
        Some(boundary) => boundary_margin(margin, boundary, window.viewport_size()),
        None => margin,
    }
}

/// `margin` on top of the window's frame and its insets, per edge.
fn inset_margin(margin: Pixels, frame: Edges<Pixels>, insets: Edges<Pixels>) -> Edges<Pixels> {
    Edges {
        top: frame.top + insets.top + margin,
        right: frame.right + insets.right + margin,
        bottom: frame.bottom + insets.bottom + margin,
        left: frame.left + insets.left + margin,
    }
}

/// The room for a popup on `placement`'s side of `trigger_bounds`, `offset` away from it, inside `margin`.
///
/// Along the side it is React Aria's `getAvailableSpace` (trigger edge to boundary, less the offset); across it, the
/// whole span between the margins, since the popup is shifted along that axis to fit.
pub fn available_size(
    trigger_bounds: Bounds<Pixels>,
    placement: Placement,
    offset: Pixels,
    viewport_size: Size<Pixels>,
    margin: Edges<Pixels>,
) -> Size<Pixels> {
    let inner = inner_size(viewport_size, margin);
    let room = |space: Pixels| (space - offset).max(px(0.));
    match placement {
        Placement::Top => Size::new(inner.width, room(trigger_bounds.top() - margin.top)),
        Placement::Bottom => Size::new(
            inner.width,
            room(viewport_size.height - margin.bottom - trigger_bounds.bottom()),
        ),
        Placement::Left => Size::new(room(trigger_bounds.left() - margin.left), inner.height),
        Placement::Right => Size::new(
            room(viewport_size.width - margin.right - trigger_bounds.right()),
            inner.height,
        ),
    }
}

/// The largest popup that still fits beside `trigger_bounds` once placed: per axis, the roomier of `placement`'s
/// side and the opposite one.
///
/// A popup capped at this before it is measured lands where the placement rule puts it with no overflow: on the
/// preferred side when it fits there, else on the side it was capped to.
pub fn max_size(
    trigger_bounds: Bounds<Pixels>,
    placement: Placement,
    offset: Pixels,
    viewport_size: Size<Pixels>,
    margin: Edges<Pixels>,
) -> Size<Pixels> {
    let room = |placement| available_size(trigger_bounds, placement, offset, viewport_size, margin);
    let (preferred, opposite) = (room(placement), room(placement.opposite()));
    Size::new(
        preferred.width.max(opposite.width),
        preferred.height.max(opposite.height),
    )
}

/// The viewport less the margins.
fn inner_size(viewport_size: Size<Pixels>, margin: Edges<Pixels>) -> Size<Pixels> {
    Size::new(
        (viewport_size.width - margin.left - margin.right).max(px(0.)),
        (viewport_size.height - margin.top - margin.bottom).max(px(0.)),
    )
}

/// `margin` grown so that it also keeps clear of what lies outside
/// `boundary`.
fn boundary_margin(
    margin: Edges<Pixels>,
    boundary: Bounds<Pixels>,
    viewport_size: Size<Pixels>,
) -> Edges<Pixels> {
    Edges {
        top: margin.top.max(boundary.top()),
        right: margin.right.max(viewport_size.width - boundary.right()),
        bottom: margin.bottom.max(viewport_size.height - boundary.bottom()),
        left: margin.left.max(boundary.left()),
    }
}

/// The part of the window's viewport that is frame rather than content, per
/// side.
///
/// A window drawn with client-side decorations pads its content by the client
/// inset to make room for a shadow, except along an edge that is tiled against
/// the screen, where the frame draws no shadow and the content runs to the
/// viewport edge. `Window::client_inset` is the one value on every side (the
/// platform needs it stable across tiling changes to size the window), so the
/// tiling is what says where it actually applies. A server-decorated window
/// has no frame of its own.
pub(crate) fn frame_insets(decorations: Decorations, client_inset: Pixels) -> Edges<Pixels> {
    match decorations {
        Decorations::Server => Edges::default(),
        Decorations::Client { tiling } => Edges {
            top: if tiling.top { px(0.) } else { client_inset },
            right: if tiling.right { px(0.) } else { client_inset },
            bottom: if tiling.bottom { px(0.) } else { client_inset },
            left: if tiling.left { px(0.) } else { client_inset },
        },
    }
}

/// Resolves the bounds of a popup of `popup_size`.
///
/// Side placement picks the preferred side when the popup fits, otherwise the
/// opposite side, otherwise whichever side has more room. The result is always
/// clamped into the viewport, keeping `margin` from each edge.
#[cfg(test)]
fn resolve(
    strategy: Strategy,
    popup_size: Size<Pixels>,
    viewport_size: Size<Pixels>,
    margin: Edges<Pixels>,
) -> ResolvedPosition {
    resolve_in(
        strategy,
        popup_size,
        viewport_size,
        margin,
        LayoutDirection::Ltr,
    )
}

/// [`resolve`] for a layout direction: horizontal [`Align::Start`] and
/// [`Align::End`] follow it, while [`Placement`] sides stay physical.
fn resolve_in(
    strategy: Strategy,
    popup_size: Size<Pixels>,
    viewport_size: Size<Pixels>,
    margin: Edges<Pixels>,
    direction: LayoutDirection,
) -> ResolvedPosition {
    match strategy {
        Strategy::Corner { anchor, position } => ResolvedPosition {
            bounds: clamp(
                Bounds::from_anchor_and_size(anchor, position, popup_size),
                viewport_size,
                margin,
            ),
            placement: None,
            available: inner_size(viewport_size, margin),
        },
        Strategy::Side {
            trigger_bounds,
            placement,
            align,
            offset,
        } => {
            let placement = resolve_placement(
                trigger_bounds,
                popup_size,
                viewport_size,
                margin,
                offset,
                placement,
            );
            let origin = side_origin(
                trigger_bounds,
                popup_size,
                placement,
                align,
                offset,
                direction,
            );
            ResolvedPosition {
                bounds: clamp(Bounds::new(origin, popup_size), viewport_size, margin),
                placement: Some(placement),
                available: available_size(trigger_bounds, placement, offset, viewport_size, margin),
            }
        }
    }
}

/// Where a popup of `size` that its own widget draws goes: under `trigger`, `offset` away and centred on it; above it
/// when only there it fits; always `margin` inside the window.
pub(crate) fn below(
    trigger: Bounds<Pixels>,
    size: Size<Pixels>,
    offset: Pixels,
    margin: Pixels,
    window: &Window,
    cx: &App,
) -> Bounds<Pixels> {
    resolve_in(
        Strategy::Side {
            trigger_bounds: trigger,
            placement: Some(Placement::Bottom),
            align: Align::Center,
            offset,
        },
        size,
        window.viewport_size(),
        window_margin(window, margin, None),
        LayoutDirection::global(cx),
    )
    .bounds
}

/// Preferred side → which side a tie in room goes to. With no preference a popup prefers `Top`. Add a side with a row.
const TIES: [(Placement, Placement); 4] = [
    (Placement::Top, Placement::Bottom),
    (Placement::Bottom, Placement::Bottom),
    (Placement::Left, Placement::Left),
    (Placement::Right, Placement::Right),
];

/// The side a popup goes on: the preferred side if it fits, else the opposite if that fits, else the roomier one
/// (a tie by [`TIES`]). The room on each side leaves `offset` for the gap (as `available_size`, and React Aria's
/// flip check).
fn resolve_placement(
    trigger_bounds: Bounds<Pixels>,
    popup_size: Size<Pixels>,
    viewport_size: Size<Pixels>,
    margin: Edges<Pixels>,
    offset: Pixels,
    preferred: Option<Placement>,
) -> Placement {
    let right_limit = (viewport_size.width - margin.right).max(margin.left);
    let bottom_limit = (viewport_size.height - margin.bottom).max(margin.top);
    let room = |side: Placement| {
        let room = match side {
            Placement::Left => trigger_bounds.left() - margin.left,
            Placement::Right => right_limit - trigger_bounds.right(),
            Placement::Top => trigger_bounds.top() - margin.top,
            Placement::Bottom => bottom_limit - trigger_bounds.bottom(),
        };
        (room - offset).max(px(0.))
    };
    let extent = |side: Placement| match side {
        Placement::Left | Placement::Right => popup_size.width,
        Placement::Top | Placement::Bottom => popup_size.height,
    };
    let side = preferred.unwrap_or(Placement::Top);
    let opposite = side.opposite();
    let tie = TIES
        .iter()
        .find_map(|(preferred, tie)| (*preferred == side).then_some(*tie))
        .unwrap_or(side);
    let fits = |side: Placement| extent(side) <= room(side);
    match (fits(side), fits(opposite)) {
        (true, _) => side,
        (false, true) => opposite,
        (false, false) => match room(side).partial_cmp(&room(opposite)) {
            Some(std::cmp::Ordering::Greater) => side,
            Some(std::cmp::Ordering::Less) => opposite,
            Some(std::cmp::Ordering::Equal) | None => tie,
        },
    }
}

fn side_origin(
    trigger_bounds: Bounds<Pixels>,
    popup_size: Size<Pixels>,
    placement: Placement,
    align: Align,
    offset: Pixels,
    direction: LayoutDirection,
) -> Point<Pixels> {
    let aligned_x = match direction.mirror(align) {
        Align::Start => trigger_bounds.left(),
        Align::Center => trigger_bounds.center().x - popup_size.width.half(),
        Align::End => trigger_bounds.right() - popup_size.width,
    };
    let aligned_y = match align {
        Align::Start => trigger_bounds.top(),
        Align::Center => trigger_bounds.center().y - popup_size.height.half(),
        Align::End => trigger_bounds.bottom() - popup_size.height,
    };

    match placement {
        Placement::Top => point(aligned_x, trigger_bounds.top() - popup_size.height - offset),
        Placement::Bottom => point(aligned_x, trigger_bounds.bottom() + offset),
        Placement::Left => point(trigger_bounds.left() - popup_size.width - offset, aligned_y),
        Placement::Right => point(trigger_bounds.right() + offset, aligned_y),
    }
}

fn clamp(
    mut bounds: Bounds<Pixels>,
    viewport_size: Size<Pixels>,
    margin: Edges<Pixels>,
) -> Bounds<Pixels> {
    let right_limit = (viewport_size.width - margin.right).max(margin.left);
    let bottom_limit = (viewport_size.height - margin.bottom).max(margin.top);

    if bounds.right() > right_limit {
        bounds.origin.x -= bounds.right() - right_limit;
    }
    if bounds.left() < margin.left {
        bounds.origin.x = margin.left;
    }
    if bounds.bottom() > bottom_limit {
        bounds.origin.y -= bounds.bottom() - bottom_limit;
    }
    if bounds.top() < margin.top {
        bounds.origin.y = margin.top;
    }

    bounds
}

impl ParentElement for Positioner {
    fn extend(&mut self, elements: impl IntoIterator<Item = AnyElement>) {
        self.children.extend(elements);
    }
}

impl Element for Positioner {
    type RequestLayoutState = PositionerState;
    type PrepaintState = ();

    fn id(&self) -> Option<gpui::ElementId> {
        None
    }

    fn source_location(&self) -> Option<&'static core::panic::Location<'static>> {
        None
    }

    fn request_layout(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        window: &mut Window,
        cx: &mut App,
    ) -> (LayoutId, Self::RequestLayoutState) {
        let child_layout_ids = self
            .children
            .iter_mut()
            .map(|child| child.request_layout(window, cx))
            .collect::<Vec<_>>();
        let layout_id = window.request_layout(
            Style {
                position: Position::Absolute,
                display: Display::Flex,
                ..Style::default()
            },
            child_layout_ids.iter().copied(),
            cx,
        );

        (layout_id, PositionerState { child_layout_ids })
    }

    fn prepaint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        bounds: Bounds<Pixels>,
        request_layout: &mut Self::RequestLayoutState,
        window: &mut Window,
        cx: &mut App,
    ) {
        if request_layout.child_layout_ids.is_empty() {
            return;
        }

        let mut child_min = point(Pixels::MAX, Pixels::MAX);
        let mut child_max = Point::default();
        for child_layout_id in &request_layout.child_layout_ids {
            let child_bounds = window.layout_bounds(*child_layout_id);
            child_min = child_min.min(&child_bounds.origin);
            child_max = child_max.max(&child_bounds.bottom_right());
        }

        let popup_size = (child_max - child_min).into();
        let mut strategy = self.strategy;
        match (&mut strategy, &self.tracked) {
            (Strategy::Side { trigger_bounds, .. }, Some(Tracked::TriggerBounds(tracked))) => {
                *trigger_bounds = tracked.get();
            }
            (Strategy::Corner { .. }, Some(Tracked::TriggerBounds(_))) | (_, None) => {}
        }
        let position = resolve_in(
            strategy,
            popup_size,
            window.viewport_size(),
            window_margin(window, self.margin, self.boundary),
            LayoutDirection::global(cx),
        );
        if let Some(callback) = &self.on_position {
            callback(position);
        }
        // Ahead of the children so it blocks what is behind the popup without
        // blocking the popup's own content.
        if self.occlude {
            window.insert_hitbox(position.bounds, HitboxBehavior::BlockMouse);
        }

        let offset = position.bounds.origin - bounds.origin;
        // On whole device pixels, so a popup of half a pixel's height keeps its distance from the trigger.
        let offset = window.pixel_snap_point(offset);

        window.with_element_offset(offset, |window| {
            for child in &mut self.children {
                child.prepaint(window, cx);
            }
        });
    }

    fn paint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        _: Bounds<Pixels>,
        _: &mut Self::RequestLayoutState,
        _: &mut Self::PrepaintState,
        window: &mut Window,
        cx: &mut App,
    ) {
        for child in &mut self.children {
            child.paint(window, cx);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use gpui::Tiling;

    const MARGIN: Pixels = px(4.);

    fn trigger(x: f32, y: f32, w: f32, h: f32) -> Bounds<Pixels> {
        Bounds::new(point(px(x), px(y)), Size::new(px(w), px(h)))
    }

    fn viewport() -> Size<Pixels> {
        Size::new(px(500.), px(400.))
    }

    fn side(
        trigger_bounds: Bounds<Pixels>,
        placement: Option<Placement>,
        align: Align,
        popup: Size<Pixels>,
    ) -> ResolvedPosition {
        resolve(
            Strategy::Side {
                trigger_bounds,
                placement,
                align,
                offset: px(0.),
            },
            popup,
            viewport(),
            Edges::all(MARGIN),
        )
    }

    #[test]
    fn prefers_the_requested_side_when_it_fits() {
        let position = side(
            trigger(200., 200., 40., 20.),
            Some(Placement::Top),
            Align::Center,
            Size::new(px(80.), px(30.)),
        );

        assert_eq!(position.placement, Some(Placement::Top));
        assert_eq!(position.bounds.bottom(), px(200.));
    }

    /// The side rule as rows, on the 500×400 viewport with a 4 px margin: (name, trigger, popup height or width,
    /// preferred, offset, side).
    #[test]
    fn placement_fits_then_flips_then_takes_the_roomier_side() {
        type Row = (
            &'static str,
            Bounds<Pixels>,
            f32,
            Option<Placement>,
            f32,
            Placement,
        );
        let rows: [Row; 7] = [
            (
                "the preferred side fits",
                trigger(200., 200., 40., 20.),
                30.,
                Some(Placement::Top),
                0.,
                Placement::Top,
            ),
            (
                "else the opposite",
                trigger(200., 10., 40., 20.),
                60.,
                Some(Placement::Top),
                0.,
                Placement::Bottom,
            ),
            (
                "no preference prefers the top",
                trigger(200., 200., 40., 20.),
                30.,
                None,
                0.,
                Placement::Top,
            ),
            (
                "neither fits: the roomier",
                trigger(200., 100., 40., 20.),
                300.,
                Some(Placement::Bottom),
                0.,
                Placement::Bottom,
            ),
            (
                "a vertical tie goes below",
                trigger(200., 190., 40., 20.),
                300.,
                Some(Placement::Top),
                0.,
                Placement::Bottom,
            ),
            (
                "a horizontal tie keeps the side",
                trigger(240., 100., 20., 20.),
                300.,
                Some(Placement::Right),
                0.,
                Placement::Right,
            ),
            (
                "the room leaves the gap (review A2 #4): 100 px below, a 4 px gap, 98 px tall flips",
                trigger(200., 276., 40., 20.),
                98.,
                Some(Placement::Bottom),
                4.,
                Placement::Top,
            ),
        ];
        for (name, trigger_bounds, extent, preferred, offset, expected) in rows {
            let popup = match preferred {
                Some(Placement::Left | Placement::Right) => Size::new(px(extent), px(10.)),
                Some(Placement::Top | Placement::Bottom) | None => Size::new(px(10.), px(extent)),
            };
            let placement = resolve_placement(
                trigger_bounds,
                popup,
                viewport(),
                Edges::all(MARGIN),
                px(offset),
                preferred,
            );
            assert_eq!(placement, expected, "{name}");
        }
    }

    #[test]
    fn flips_to_the_opposite_side_when_the_preferred_side_does_not_fit() {
        let position = side(
            trigger(200., 10., 40., 20.),
            Some(Placement::Top),
            Align::Center,
            Size::new(px(80.), px(60.)),
        );

        assert_eq!(position.placement, Some(Placement::Bottom));
        assert_eq!(position.bounds.top(), px(30.));
    }

    #[test]
    fn clamps_into_the_viewport_while_keeping_the_flipped_side() {
        let position = side(
            trigger(480., 200., 40., 20.),
            Some(Placement::Bottom),
            Align::Center,
            Size::new(px(120.), px(30.)),
        );

        assert_eq!(position.placement, Some(Placement::Bottom));
        assert_eq!(position.bounds.right(), viewport().width - MARGIN);
    }

    #[test]
    fn alignment_selects_the_leading_center_or_trailing_edge() {
        let trigger_bounds = trigger(200., 200., 100., 20.);
        let popup = Size::new(px(40.), px(30.));

        let start = side(trigger_bounds, Some(Placement::Bottom), Align::Start, popup);
        let center = side(
            trigger_bounds,
            Some(Placement::Bottom),
            Align::Center,
            popup,
        );
        let end = side(trigger_bounds, Some(Placement::Bottom), Align::End, popup);

        assert_eq!(start.bounds.left(), px(200.));
        assert_eq!(center.bounds.left(), px(230.));
        assert_eq!(end.bounds.left(), px(260.));
    }

    #[test]
    fn rtl_aligns_start_with_the_right_edge_of_the_trigger() {
        let strategy = |align| Strategy::Side {
            trigger_bounds: trigger(200., 200., 100., 20.),
            placement: Some(Placement::Bottom),
            align,
            offset: px(0.),
        };
        let popup = Size::new(px(40.), px(30.));
        let resolve_rtl = |align| {
            resolve_in(
                strategy(align),
                popup,
                viewport(),
                Edges::all(MARGIN),
                LayoutDirection::Rtl,
            )
        };

        assert_eq!(resolve_rtl(Align::Start).bounds.right(), px(300.));
        assert_eq!(resolve_rtl(Align::Center).bounds.left(), px(230.));
        assert_eq!(resolve_rtl(Align::End).bounds.left(), px(200.));
    }

    #[test]
    fn side_offset_adds_a_gap_between_trigger_and_popup() {
        let position = resolve(
            Strategy::Side {
                trigger_bounds: trigger(200., 200., 40., 20.),
                placement: Some(Placement::Bottom),
                align: Align::Center,
                offset: px(8.),
            },
            Size::new(px(40.), px(30.)),
            viewport(),
            Edges::all(MARGIN),
        );

        assert_eq!(position.bounds.top(), px(228.));
    }

    #[test]
    fn corner_positioning_places_the_named_corner_and_never_reports_a_side() {
        let position = resolve(
            Strategy::Corner {
                anchor: Anchor::TopLeft,
                position: point(px(100.), px(100.)),
            },
            Size::new(px(40.), px(30.)),
            viewport(),
            Edges::all(MARGIN),
        );

        assert_eq!(position.placement, None);
        assert_eq!(position.bounds.origin, point(px(100.), px(100.)));
    }

    #[test]
    fn corner_positioning_clamps_but_does_not_flip() {
        let position = resolve(
            Strategy::Corner {
                anchor: Anchor::TopLeft,
                position: point(px(480.), px(390.)),
            },
            Size::new(px(40.), px(30.)),
            viewport(),
            Edges::all(MARGIN),
        );

        assert_eq!(position.placement, None);
        assert_eq!(position.bounds.right(), viewport().width - MARGIN);
        assert_eq!(position.bounds.bottom(), viewport().height - MARGIN);
    }

    /// A popup wider than the room beside its anchor is clamped into the
    /// boundary, not merely into the window.
    #[test]
    fn a_boundary_keeps_the_popup_inside_it() {
        let boundary = trigger(100., 0., 300., 400.);
        let margin = boundary_margin(Edges::all(MARGIN), boundary, viewport());
        let corner = |x| Strategy::Corner {
            anchor: Anchor::TopRight,
            position: point(px(x), px(100.)),
        };
        let popup = Size::new(px(200.), px(30.));

        let window_only = resolve(corner(250.), popup, viewport(), Edges::all(MARGIN));
        assert_eq!(window_only.bounds.left(), px(50.));

        let bounded = resolve(corner(250.), popup, viewport(), margin);
        assert_eq!(bounded.bounds.left(), px(100.));

        let side = resolve(
            Strategy::Side {
                trigger_bounds: trigger(360., 200., 30., 20.),
                placement: Some(Placement::Right),
                align: Align::Center,
                offset: px(0.),
            },
            Size::new(px(80.), px(30.)),
            viewport(),
            margin,
        );
        assert_eq!(side.placement, Some(Placement::Left));
        assert!(side.bounds.right() <= px(400.));
    }

    #[test]
    fn a_boundary_past_the_window_edge_keeps_the_window_margin() {
        let boundary = trigger(-50., -50., 600., 500.);
        assert_eq!(
            boundary_margin(Edges::all(MARGIN), boundary, viewport()),
            Edges::all(MARGIN)
        );
    }

    #[test]
    fn corner_position_can_be_updated_without_rebuilding_the_positioner() {
        let positioner = Positioner::corner(Anchor::TopLeft, point(px(10.), px(20.)))
            .position(point(px(30.), px(40.)));

        assert!(matches!(
            positioner.strategy,
            Strategy::Corner {
                position,
                ..
            } if position == point(px(30.), px(40.))
        ));
    }

    /// A tiled edge draws no shadow, so a popup may run right up to the
    /// margin there; an untiled edge keeps the whole client inset as well.
    #[test]
    fn frame_insets_apply_the_client_inset_only_on_untiled_edges() {
        let inset = px(20.);

        assert_eq!(
            frame_insets(Decorations::Server, inset),
            Edges::default(),
            "a server-decorated window has no frame to keep clear of"
        );
        assert_eq!(
            frame_insets(
                Decorations::Client {
                    tiling: Tiling::tiled()
                },
                inset
            ),
            Edges::default(),
            "a window tiled on every side draws no shadow padding"
        );
        assert_eq!(
            frame_insets(
                Decorations::Client {
                    tiling: Tiling {
                        top: false,
                        left: true,
                        right: false,
                        bottom: true,
                    }
                },
                inset
            ),
            Edges {
                top: inset,
                right: inset,
                bottom: px(0.),
                left: px(0.),
            }
        );
    }

    /// The bug this guards: a menu opened from a trigger near the right edge
    /// of a tiled window was pushed inward by the client inset although no
    /// shadow was drawn there, so it no longer lined up with its trigger.
    #[test]
    fn clamping_keeps_only_the_margin_on_a_tiled_edge() {
        let popup = Size::new(px(120.), px(30.));
        // A menu aligned to a trigger that ends 10px short of the right edge.
        let corner = Strategy::Corner {
            anchor: Anchor::TopRight,
            position: point(viewport().width - px(10.), px(100.)),
        };
        let margin = Edges::all(MARGIN);
        let inset = px(20.);

        let tiled = resolve(corner, popup, viewport(), margin);
        assert_eq!(tiled.bounds.right(), viewport().width - px(10.));

        let untiled = resolve(
            corner,
            popup,
            viewport(),
            margin.map(|margin| *margin + inset),
        );
        assert_eq!(untiled.bounds.right(), viewport().width - MARGIN - inset);
    }

    // Migrated from the tooltip module when its private positioning logic was
    // merged into this one. They passed unchanged across that move, which is
    // what proves the merge preserved tooltip placement behavior.
    const WINDOW_MARGIN: Pixels = px(4.);

    fn tooltip_placement(
        trigger_bounds: Bounds<Pixels>,
        popup: Size<Pixels>,
        viewport: Size<Pixels>,
        margin: Pixels,
        placement: Option<Placement>,
    ) -> (Bounds<Pixels>, Placement) {
        let resolved = resolve(
            Strategy::Side {
                trigger_bounds,
                placement,
                align: Align::Center,
                offset: px(0.),
            },
            popup,
            viewport,
            Edges::all(margin),
        );
        (
            resolved.bounds,
            resolved.placement.expect("side placement reports a side"),
        )
    }

    fn bounds(x: f32, y: f32, width: f32, height: f32) -> Bounds<Pixels> {
        Bounds::new(point(px(x), px(y)), Size::new(px(width), px(height)))
    }

    fn size_px(width: f32, height: f32) -> Size<Pixels> {
        Size::new(px(width), px(height))
    }

    #[test]
    fn prefers_above_when_space_allows() {
        let trigger = bounds(100., 80., 80., 24.);
        let position = tooltip_placement(
            trigger,
            size_px(120., 30.),
            size_px(300., 200.),
            WINDOW_MARGIN,
            None,
        );
        assert_eq!(position.1, Placement::Top);
        assert_eq!(position.0.origin, point(px(80.), px(50.)));
    }
    #[test]
    fn flips_and_clamps_on_each_axis() {
        let top = tooltip_placement(
            bounds(24., 4., 120., 32.),
            size_px(240., 32.),
            size_px(520., 260.),
            WINDOW_MARGIN,
            None,
        );
        assert_eq!(top.1, Placement::Bottom);

        let right = tooltip_placement(
            bounds(260., 60., 32., 32.),
            size_px(120., 30.),
            size_px(300., 200.),
            WINDOW_MARGIN,
            Some(Placement::Right),
        );
        assert_eq!(right.1, Placement::Left);

        let left_edge = tooltip_placement(
            bounds(4., 80., 24., 24.),
            size_px(120., 30.),
            size_px(300., 200.),
            WINDOW_MARGIN,
            None,
        );
        assert_eq!(left_edge.0.left(), WINDOW_MARGIN);
    }
    #[test]
    fn places_tooltip_to_the_right() {
        let trigger = bounds(20., 60., 32., 32.);
        let position = tooltip_placement(
            trigger,
            size_px(120., 30.),
            size_px(300., 200.),
            WINDOW_MARGIN,
            Some(Placement::Right),
        );
        assert_eq!(position.1, Placement::Right);
        assert_eq!(position.0.left(), trigger.right());
        assert_eq!(position.0.center().y, trigger.center().y);
    }
    #[test]
    fn right_placement_clamps_vertical_edges() {
        let trigger = bounds(20., 2., 32., 20.);
        let position = tooltip_placement(
            trigger,
            size_px(120., 40.),
            size_px(300., 200.),
            WINDOW_MARGIN,
            Some(Placement::Right),
        );
        assert_eq!(position.1, Placement::Right);
        assert_eq!(position.0.top(), WINDOW_MARGIN);
        assert_eq!(position.0.left(), trigger.right());
    }
    #[test]
    fn uses_larger_side_when_neither_vertical_side_fits() {
        let position = tooltip_placement(
            bounds(120., 20., 40., 20.),
            size_px(160., 120.),
            size_px(300., 100.),
            WINDOW_MARGIN,
            None,
        );
        assert_eq!(position.1, Placement::Bottom);
        assert_eq!(position.0.top(), WINDOW_MARGIN);
        assert_eq!(position.0.left(), px(60.));
    }

    // Parallax rows: the room a popup has (React Aria's `getAvailableSpace`) and the window insets.

    /// One row per side: the room beside a trigger at (200, 200, 40 × 20) in a 500 × 400 window, 4 px margin, 8 px
    /// offset. Along the side: trigger edge to margin, less the offset; across: the span between the margins.
    #[test]
    fn available_size_is_the_room_on_each_side() {
        // (side, expected width, expected height)
        let rows = [
            (Placement::Top, 492., 188.),
            (Placement::Bottom, 492., 168.),
            (Placement::Left, 188., 392.),
            (Placement::Right, 248., 392.),
        ];
        for (placement, width, height) in rows {
            assert_eq!(
                available_size(
                    trigger(200., 200., 40., 20.),
                    placement,
                    px(8.),
                    viewport(),
                    Edges::all(MARGIN)
                ),
                Size::new(px(width), px(height)),
                "{placement:?}"
            );
        }
    }

    /// The cap is the roomier of the preferred side and its opposite, so a long list under a low trigger is capped at
    /// the room above, where the placement rule then flips it.
    #[test]
    fn max_size_is_the_roomier_of_the_side_and_its_opposite() {
        // (name, trigger top, preferred side, expected cap height)
        let rows = [
            (
                "high trigger keeps the room below",
                20.,
                Placement::Bottom,
                348.,
            ),
            (
                "low trigger takes the room above",
                300.,
                Placement::Bottom,
                288.,
            ),
            (
                "preferring the top changes nothing",
                300.,
                Placement::Top,
                288.,
            ),
        ];
        for (name, top, placement, height) in rows {
            let cap = max_size(
                trigger(200., top, 40., 20.),
                placement,
                px(8.),
                viewport(),
                Edges::all(MARGIN),
            );
            assert_eq!(cap.height, px(height), "{name}");
            let placed = resolve(
                Strategy::Side {
                    trigger_bounds: trigger(200., top, 40., 20.),
                    placement: Some(placement),
                    align: Align::Start,
                    offset: px(8.),
                },
                Size::new(px(100.), cap.height),
                viewport(),
                Edges::all(MARGIN),
            );
            assert_eq!(
                placed.available.height, cap.height,
                "{name}: a capped popup lands on the side it was capped to"
            );
        }
    }

    #[test]
    fn a_corner_popup_has_the_span_inside_the_margins() {
        let position = resolve(
            Strategy::Corner {
                anchor: Anchor::TopLeft,
                position: point(px(100.), px(100.)),
            },
            Size::new(px(40.), px(30.)),
            viewport(),
            Edges::all(MARGIN),
        );
        assert_eq!(position.available, Size::new(px(492.), px(392.)));
    }

    /// The window's insets are margins too: a popup flips above the on-screen keyboard and below a notch rather than
    /// opening under them, and is clamped clear of a side cutout.
    #[test]
    fn window_insets_keep_popups_clear_of_the_keyboard_and_the_safe_area() {
        let edges = |top, right, bottom, left| Edges {
            top: px(top),
            right: px(right),
            bottom: px(bottom),
            left: px(left),
        };
        // (name, insets, trigger, preferred side, expected side, expected bounds origin)
        let rows = [
            (
                "keyboard: a dropdown flips above its field",
                edges(0., 0., 150., 0.),
                trigger(200., 200., 40., 20.),
                Placement::Bottom,
                Placement::Top,
                point(px(200.), px(100.)),
            ),
            (
                "notch: a tooltip flips below its trigger",
                edges(20., 0., 0., 0.),
                trigger(200., 40., 40., 20.),
                Placement::Top,
                Placement::Bottom,
                point(px(200.), px(60.)),
            ),
            (
                "side cutout: clamped right of it",
                edges(0., 0., 0., 44.),
                trigger(10., 200., 40., 20.),
                Placement::Bottom,
                Placement::Bottom,
                point(px(48.), px(220.)),
            ),
        ];
        for (name, insets, trigger_bounds, preferred, side, origin) in rows {
            let position = resolve(
                Strategy::Side {
                    trigger_bounds,
                    placement: Some(preferred),
                    align: Align::Start,
                    offset: px(0.),
                },
                Size::new(px(100.), px(100.)),
                viewport(),
                inset_margin(MARGIN, Edges::default(), insets),
            );
            assert_eq!(position.placement, Some(side), "{name}");
            assert_eq!(position.bounds.origin, origin, "{name}");
        }
    }

    #[test]
    fn opposite_sides() {
        for (side, opposite) in [
            (Placement::Top, Placement::Bottom),
            (Placement::Bottom, Placement::Top),
            (Placement::Left, Placement::Right),
            (Placement::Right, Placement::Left),
        ] {
            assert_eq!(side.opposite(), opposite);
        }
    }
}
