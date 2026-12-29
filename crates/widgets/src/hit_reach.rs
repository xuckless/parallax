//! The invisible room round a drawn field that a finger hits too. It lies over the gaps beside the field and adds
//! nothing to them, so a form is spaced by what it shows; where two such rooms meet, each ends half way between the two
//! fields, so a press goes to the nearer one.

use std::cell::Cell;
use std::collections::HashMap;
use std::rc::{Rc, Weak};

use gpui::{
    AnyElement, App, Bounds, ContentMask, DefiniteLength, Display, Element, ElementId,
    FlexDirection, Global, GlobalElementId, InspectorElementId, IntoElement, LayoutId, Length,
    Pixels, Style, StyleRefinement, Styled, Window, WindowId, div, prelude::*, px,
};

use crate::part_draw::inline_reach;

/// How far a hit area `touch` tall reaches past each side of a field: one drawn `height` tall, or what `own` (the style
/// over it) says, and at least as tall as its `line` of text.
pub(crate) fn reach(
    touch: Pixels,
    height: Pixels,
    line: Pixels,
    own: &StyleRefinement,
    window: &Window,
) -> Pixels {
    let absolute = |length: Option<Length>| match length {
        Some(Length::Definite(DefiniteLength::Absolute(length))) => {
            Some(length.to_pixels(window.rem_size()))
        }
        _ => None,
    };
    let least = absolute(own.min_size.height).unwrap_or(height);
    let drawn = match absolute(own.size.height) {
        Some(set) => set.max(least),
        None => least.max(line),
    };
    inline_reach(touch, drawn)
}

/// Where a field is drawn, and how far its hit area reaches above and below it.
#[derive(Clone, Copy, Default)]
struct Place {
    drawn: Bounds<Pixels>,
    above: Pixels,
    below: Pixels,
}

/// Every field on show in each window. A field's place lives in its element state, so one no longer drawn is gone from
/// here too, and one in a cached view stays.
#[derive(Default)]
struct Places(HashMap<WindowId, Vec<Weak<Cell<Place>>>>);

impl Global for Places {}

/// `area`, a hit area `reach` taller at both ends than the field drawn in its middle, taking only the drawn field's
/// room in the layout.
pub(crate) fn hit_reach(
    id: impl Into<ElementId>,
    reach: Pixels,
    area: impl IntoElement,
) -> HitReach {
    HitReach {
        id: id.into(),
        reach,
        area: div()
            .flex()
            .flex_col()
            .my(-reach)
            .child(area)
            .into_any_element(),
    }
}

/// See [`hit_reach`].
pub(crate) struct HitReach {
    id: ElementId,
    reach: Pixels,
    area: AnyElement,
}

/// `reach`, or half the way to the nearest of `others` that stands above (first) or below (second) `drawn`.
fn trimmed(
    drawn: Bounds<Pixels>,
    reach: Pixels,
    others: impl Iterator<Item = Bounds<Pixels>>,
) -> (Pixels, Pixels) {
    others
        .filter(|other| other.left() < drawn.right() && drawn.left() < other.right())
        .fold((reach, reach), |(above, below), other| {
            let (over, under) = (drawn.top() - other.bottom(), other.top() - drawn.bottom());
            (
                if over >= px(0.) {
                    above.min(over / 2.)
                } else {
                    above
                },
                if under >= px(0.) {
                    below.min(under / 2.)
                } else {
                    below
                },
            )
        })
}

impl Element for HitReach {
    type RequestLayoutState = ();
    type PrepaintState = ();

    fn id(&self) -> Option<ElementId> {
        Some(self.id.clone())
    }

    fn source_location(&self) -> Option<&'static std::panic::Location<'static>> {
        None
    }

    fn request_layout(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        window: &mut Window,
        cx: &mut App,
    ) -> (LayoutId, ()) {
        let area = self.area.request_layout(window, cx);
        let style = Style {
            display: Display::Flex,
            flex_direction: FlexDirection::Column,
            ..Style::default()
        };
        (window.request_layout(style, [area], cx), ())
    }

    fn prepaint(
        &mut self,
        id: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        drawn: Bounds<Pixels>,
        _: &mut (),
        window: &mut Window,
        cx: &mut App,
    ) {
        let place = id.map(|id| {
            window.with_element_state(id, |place: Option<Rc<Cell<Place>>>, _| {
                let place = place.unwrap_or_default();
                (place.clone(), place)
            })
        });
        let (mut above, mut below) = (self.reach, self.reach);
        if let Some(place) = place {
            let window_id = window.window_handle().window_id();
            let places = cx
                .default_global::<Places>()
                .0
                .entry(window_id)
                .or_default();
            places.retain(|other| other.strong_count() > 0);
            let mine = Rc::downgrade(&place);
            if !places.iter().any(|other| other.ptr_eq(&mine)) {
                places.push(mine.clone());
            }
            let others = places
                .iter()
                .filter(|other| !other.ptr_eq(&mine))
                .filter_map(|other| other.upgrade().map(|other| other.get().drawn));
            (above, below) = trimmed(drawn, self.reach, others);
            let last = place.replace(Place {
                drawn,
                above,
                below,
            });
            // A neighbour laid out before this one has not seen where it stands now: once more for it.
            let moved = |now: Pixels, then: Pixels| (now - then).abs() > px(0.5);
            if (above < self.reach || below < self.reach)
                && (moved(above, last.above) || moved(below, last.below))
            {
                window.on_next_frame(|window, _| window.refresh());
            }
        }
        // No room of its own: what is inside (a combobox's field) may bring some.
        if self.reach <= px(0.) {
            self.area.prepaint(window, cx);
            return;
        }
        // The mask cuts the hit boxes in it, and only them: the paint below runs without it.
        let mut bounds = window.content_mask().bounds;
        let (top, bottom) = (
            bounds.top().max(drawn.top() - above),
            bounds.bottom().min(drawn.bottom() + below),
        );
        bounds.origin.y = top;
        bounds.size.height = (bottom - top).max(px(0.));
        window.with_content_mask(Some(ContentMask::rect(bounds)), |window| {
            self.area.prepaint(window, cx)
        });
    }

    fn paint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        _: Bounds<Pixels>,
        _: &mut (),
        _: &mut (),
        window: &mut Window,
        cx: &mut App,
    ) {
        self.area.paint(window, cx);
    }
}
