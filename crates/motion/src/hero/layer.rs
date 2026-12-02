//! The layer hero flights paint in: Flutter's `Overlay` entry with `Positioned.fromRect`, `IgnorePointer` and
//! `FadeTransition` (`_HeroFlight._buildOverlay`), built from upstream GPUI's `deferred` and patches 0096 and 0097.
//! A deferred draw prepaints after the whole tree and paints above it; the shuttle is laid out as a root at the
//! flight's rect each frame (not scaled), see docs/motion-layout-hooks.md.

use std::{cell::Cell, rc::Rc};

use gpui::{
    AnyElement, App, Bounds, Element, ElementId, EntityId, GlobalElementId, InspectorElementId,
    InteractiveElement as _, IntoElement as _, LayoutId, ParentElement, Pixels, Position, Style,
    Styled, Window, deferred, div,
};

use super::{FlightPaint, FlightShuttle, flight_bounds_id};

/// The deferred-draw priority of hero flights: above the pages, below popovers drawn at higher priorities.
const HERO_FLIGHT_PRIORITY: usize = 1;

/// One deferred element per flight, built now (the shuttle builders run during the navigator's render).
pub(crate) fn flight_layer(
    flights: Vec<FlightPaint>,
    navigator: EntityId,
    navigator_bounds: Rc<Cell<Bounds<Pixels>>>,
    window: &mut Window,
    cx: &mut App,
) -> Vec<AnyElement> {
    flights
        .into_iter()
        .map(|flight| {
            let shuttle = &flight.shuttle;
            let child = match &shuttle.builder {
                Some(builder) => builder(
                    &FlightShuttle {
                        animation: flight.animation,
                        direction: shuttle.direction,
                        from_hero: &shuttle.from,
                        to_hero: &shuttle.to,
                    },
                    window,
                    cx,
                ),
                None => (shuttle.to)(window, cx),
            };
            deferred(FlightElement {
                id: flight_bounds_id(navigator, &flight.tag),
                rect: flight.rect,
                opacity: flight.opacity,
                navigator_bounds: navigator_bounds.clone(),
                // Flutter's `IgnorePointer` around the shuttle: the navigator's occluding layer for moving routes
                // covers it, so the shuttle can't be tapped (input under it is blocked too, not passed through;
                // docs/motion-hero.md).
                shuttle: Some(
                    div()
                        .relative()
                        .w(flight.rect.size.width)
                        .h(flight.rect.size.height)
                        .child(child)
                        .child(div().absolute().inset_0().occlude())
                        .into_any_element(),
                ),
            })
            .with_priority(HERO_FLIGHT_PRIORITY)
            .into_any_element()
        })
        .collect()
}

/// A shuttle at its rect in the navigator, faded by the flight's opacity. It takes no space in the navigator's
/// layout.
struct FlightElement {
    id: ElementId,
    rect: Bounds<Pixels>,
    opacity: f32,
    /// The navigator's window bounds, set by its own prepaint earlier this frame.
    navigator_bounds: Rc<Cell<Bounds<Pixels>>>,
    shuttle: Option<AnyElement>,
}

impl Element for FlightElement {
    type RequestLayoutState = ();
    type PrepaintState = ();

    fn id(&self) -> Option<ElementId> {
        None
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
        let style = Style {
            position: Position::Absolute,
            ..Style::default()
        };
        (window.request_layout(style, None, cx), ())
    }

    fn prepaint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        _: Bounds<Pixels>,
        _: &mut (),
        window: &mut Window,
        cx: &mut App,
    ) {
        let rect = Bounds::new(
            self.navigator_bounds.get().origin + self.rect.origin,
            self.rect.size,
        );
        window.record_bounds(self.id.clone(), rect);
        if let Some(shuttle) = &mut self.shuttle {
            window.with_element_opacity(Some(self.opacity), |window| {
                shuttle.prepaint_as_root(rect.origin, rect.size.into(), window, cx);
            });
        }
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
        if let Some(shuttle) = &mut self.shuttle {
            window.with_element_opacity(Some(self.opacity), |window| shuttle.paint(window, cx));
        }
    }
}
