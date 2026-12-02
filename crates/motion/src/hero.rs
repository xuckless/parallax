// Ported from flutter/flutter packages/flutter/lib/src/widgets/heroes.dart @ 3.50.1
// (ae9b586f34a8443573f82ef57c3bf914a908cbf7): `Hero`, `_HeroState`, `HeroFlightDirection` and the builder typedefs.
// Copyright 2014 The Flutter Authors. BSD-3-Clause, see third_party/flutter/LICENSE.
//
// Changed for GPUI (no element tree to visit, no `GlobalKey`s): a hero registers itself with its route while the page
// builds (the navigator reads the list on the next frame, as `_allHeroesFor` visits the route's subtree), records its
// bounds in GPUI's bounds history (patch 0096), and hides with opacity 0, keeping its layout (`_HeroState`'s
// placeholder of the same size). Its child is a builder, since a GPUI element is used once: the hero builds it in
// place and the flight builds it again as the shuttle. Dropped: `HeroMode`, nested navigators' heroes,
// `shouldIncludeChildInPlaceholder` (the hidden child stays in the tree either way), the default shuttle's
// `MediaQuery` padding tween (GPUI has no `MediaQuery`), `debugFillProperties`.

//! Shared-element (hero) transitions between a [`Navigator`](crate::navigator::Navigator)'s routes: Flutter's `Hero`
//! and `HeroController`. See docs/motion-hero.md.
//!
//! ```ignore
//! // On the grid page and on the detail page, the same tag:
//! Hero::new(route, ("photo", index), move |_, _| photo(index).size_full().into_any_element()).size(px(80.))
//! ```

mod arc;
mod controller;
mod flight;
mod layer;
#[cfg(test)]
mod tests;

use std::{cell::RefCell, rc::Rc, sync::Arc};

use gpui::{
    AnyElement, App, Bounds, Div, ElementId, EntityId, IntoElement, ParentElement, Pixels,
    RenderOnce, Size, StyleRefinement, Styled, Window, canvas, div, prelude::FluentBuilder,
};

pub use arc::{MaterialPointArcTween, MaterialRectArcTween, MaterialRectCenterArcTween};
pub(crate) use controller::FlightPaint;
pub use controller::HeroController;
pub(crate) use layer::flight_layer;

use crate::{
    Animatable, Curve, Curves,
    navigator::{RouteContext, RouteId},
};

/// Direction of the hero's flight based on the navigation operation (Flutter's `HeroFlightDirection`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HeroFlightDirection {
    /// A flight triggered by a route push. The animation goes from 0 to 1. Without a shuttle builder, the top
    /// route's hero child is shown in flight.
    Push,
    /// A flight triggered by a route pop. The animation goes from 1 to 0. Without a shuttle builder, the bottom
    /// route's hero child is shown in flight.
    Pop,
}

/// Builds a hero's child. Called once for the hero in its page, and again for every frame the child flies as the
/// default shuttle.
pub type HeroChild = Rc<dyn Fn(&mut Window, &mut App) -> AnyElement>;

/// A path for flying heroes between two rects (Flutter's `Tween<Rect?>`).
pub type RectTween = Rc<dyn Animatable<Bounds<Pixels>>>;

/// Makes the path between a flight's begin and end rects (Flutter's `CreateRectTween`), such as
/// [`MaterialRectArcTween::new`]. Without one, heroes fly in a straight line (`RectTween`).
pub type CreateRectTween = Rc<dyn Fn(Bounds<Pixels>, Bounds<Pixels>) -> RectTween>;

/// What a [`HeroFlightShuttleBuilder`] sees (the arguments of Flutter's `HeroFlightShuttleBuilder`).
pub struct FlightShuttle<'a> {
    /// The flight's animation: the route transition's value through the hero's curve, 0 to 1 on a push, 1 to 0 on a
    /// pop.
    pub animation: f32,
    /// Push or pop.
    pub direction: HeroFlightDirection,
    /// The child of the hero the flight leaves.
    pub from_hero: &'a HeroChild,
    /// The child of the hero the flight lands on.
    pub to_hero: &'a HeroChild,
}

/// Builds the element shown in flight in place of the destination hero's child (Flutter's
/// `HeroFlightShuttleBuilder`). It is laid out at the flight's rect each frame.
pub type HeroFlightShuttleBuilder = Rc<dyn Fn(&FlightShuttle, &mut Window, &mut App) -> AnyElement>;

/// Builds what a hero shows in its place while it flies, from its size and its child (Flutter's
/// `HeroPlaceholderBuilder`). Without one, the child stays in place, invisible.
pub type HeroPlaceholderBuilder =
    Rc<dyn Fn(Size<Pixels>, AnyElement, &mut Window, &mut App) -> AnyElement>;

/// A hero's settings, as the controller reads them from the frame the hero was built in (the `Hero` widget).
#[derive(Clone)]
pub(crate) struct HeroConfig {
    pub(crate) child: HeroChild,
    pub(crate) create_rect_tween: Option<CreateRectTween>,
    pub(crate) flight_shuttle_builder: Option<HeroFlightShuttleBuilder>,
    pub(crate) placeholder_builder: Option<HeroPlaceholderBuilder>,
    pub(crate) transition_on_user_gestures: bool,
    pub(crate) curve: Rc<dyn Curve>,
    pub(crate) reverse_curve: Option<Rc<dyn Curve>>,
}

/// One hero built in a frame.
#[derive(Clone)]
pub(crate) struct Registered {
    pub(crate) route: RouteId,
    pub(crate) tag: ElementId,
    pub(crate) config: HeroConfig,
}

/// The heroes a navigator's pages built in one frame, and the routes it built. Shared because a hero is made inside
/// a page builder (`Fn(&RouteContext, ..) -> AnyElement`), which has no way to hand it back to the navigator; the
/// navigator takes the list at its next render (Flutter visits the route's element subtree instead).
#[derive(Clone, Default)]
pub(crate) struct Registry(Rc<RefCell<Built>>);

#[derive(Default)]
pub(crate) struct Built {
    pub(crate) routes: Vec<RouteId>,
    pub(crate) heroes: Vec<Registered>,
}

impl Registry {
    /// Empties the registry for a new frame and returns what the last one built.
    pub(crate) fn take(&self) -> Built {
        std::mem::take(&mut *self.0.borrow_mut())
    }

    pub(crate) fn add_route(&self, route: RouteId) {
        self.0.borrow_mut().routes.push(route);
    }

    fn add_hero(&self, hero: Registered) {
        self.0.borrow_mut().heroes.push(hero);
    }

    /// Whether `route` built a hero in the frame being collected.
    pub(crate) fn has_heroes(&self, route: RouteId) -> bool {
        self.0
            .borrow()
            .heroes
            .iter()
            .any(|hero| hero.route == route)
    }
}

/// What a route's heroes need from the navigator: where to register and which of them are hidden by a flight.
#[derive(Clone)]
pub(crate) struct HeroScope {
    pub(crate) navigator: EntityId,
    pub(crate) route: RouteId,
    pub(crate) registry: Registry,
    /// Heroes of this route a flight hides, with the size they had when it took off (`_placeholderSize`).
    pub(crate) hidden: Rc<Vec<(ElementId, Size<Pixels>)>>,
}

#[cfg(test)]
impl HeroScope {
    /// A scope outside any navigator, for tests that build a [`RouteContext`] by hand.
    pub(crate) fn detached(route: RouteId) -> Self {
        Self {
            navigator: EntityId::from(1u64),
            route,
            registry: Registry::default(),
            hidden: Rc::default(),
        }
    }
}

/// The bounds-history id a hero records its layout bounds under: its tag, scoped to its navigator and route, so
/// both heroes of a flight are found and two navigators never mix their tags.
pub(crate) fn hero_bounds_id(navigator: EntityId, route: RouteId, tag: &ElementId) -> ElementId {
    ElementId::NamedChild(
        Arc::new(tag.clone()),
        format!("hero {navigator} {route:?}").into(),
    )
}

/// The bounds-history id a route's page records its bounds under: hero locations are relative to it, so a page
/// transition that moves the page does not move the flight's end points (`_boundingBoxFor` the route's subtree).
pub(crate) fn page_bounds_id(navigator: EntityId, route: RouteId) -> ElementId {
    ElementId::Name(format!("hero page {navigator} {route:?}").into())
}

/// The bounds-history id a flight records its window-space rect under each frame it paints.
pub(crate) fn flight_bounds_id(navigator: EntityId, tag: &ElementId) -> ElementId {
    ElementId::NamedChild(
        Arc::new(tag.clone()),
        format!("hero flight {navigator}").into(),
    )
}

/// An element that records its parent's bounds under `id` (absolute, filling its parent).
pub(crate) fn bounds_recorder(id: ElementId) -> impl IntoElement {
    canvas(
        move |bounds, window, _| {
            window.record_bounds(id, bounds);
        },
        |_, _, _, _| {},
    )
    .absolute()
    .inset_0()
}

/// Marks its child as a candidate for hero animations (Flutter's `Hero`): when a route is pushed or popped and the
/// route left and the route shown both have a hero with the same tag, the child flies from one hero's place to the
/// other's above every page, while both heroes keep their space, hidden.
///
/// Size the hero like a `div` (it is `Styled`); its child should fill it (`size_full`), since the flight lays the
/// child out at the in-between sizes. Tags must be unique within a route ([`crate::Error::DuplicateHeroTag`]).
#[derive(IntoElement)]
pub struct Hero {
    scope: HeroScope,
    tag: ElementId,
    config: HeroConfig,
    div: Div,
}

impl Hero {
    /// A hero with `tag` on `route`'s page, showing what `child` builds.
    pub fn new(
        route: &RouteContext,
        tag: impl Into<ElementId>,
        child: impl Fn(&mut Window, &mut App) -> AnyElement + 'static,
    ) -> Self {
        Self {
            scope: route.heroes.clone(),
            tag: tag.into(),
            config: HeroConfig {
                child: Rc::new(child),
                create_rect_tween: None,
                flight_shuttle_builder: None,
                placeholder_builder: None,
                transition_on_user_gestures: false,
                curve: Rc::new(Curves::FAST_OUT_SLOW_IN),
                reverse_curve: None,
            },
            div: div(),
        }
    }

    /// `createRectTween`: this hero's flight path when it is the destination, over the controller's.
    pub fn create_rect_tween<A: Animatable<Bounds<Pixels>> + 'static>(
        mut self,
        create: impl Fn(Bounds<Pixels>, Bounds<Pixels>) -> A + 'static,
    ) -> Self {
        self.config.create_rect_tween =
            Some(Rc::new(move |begin, end| Rc::new(create(begin, end))));
        self
    }

    /// `flightShuttleBuilder`: what flies instead of the destination hero's child. The destination's builder wins
    /// over the source's.
    pub fn flight_shuttle_builder(
        mut self,
        builder: impl Fn(&FlightShuttle, &mut Window, &mut App) -> AnyElement + 'static,
    ) -> Self {
        self.config.flight_shuttle_builder = Some(Rc::new(builder));
        self
    }

    /// `placeholderBuilder`: what stays in this hero's place while it flies.
    pub fn placeholder_builder(
        mut self,
        builder: impl Fn(Size<Pixels>, AnyElement, &mut Window, &mut App) -> AnyElement + 'static,
    ) -> Self {
        self.config.placeholder_builder = Some(Rc::new(builder));
        self
    }

    /// `transitionOnUserGestures`: fly on a back swipe too, following the finger. Both heroes need it, and the route
    /// below must keep its state (`Route::maintain_state`, the default).
    pub fn transition_on_user_gestures(mut self, transition: bool) -> Self {
        self.config.transition_on_user_gestures = transition;
        self
    }

    /// `curve`: the flight's curve going forward; default `Curves::FAST_OUT_SLOW_IN`.
    pub fn curve(mut self, curve: impl Curve + 'static) -> Self {
        self.config.curve = Rc::new(curve);
        self
    }

    /// `reverseCurve`: the curve in reverse; default the forward curve flipped.
    pub fn reverse_curve(mut self, curve: impl Curve + 'static) -> Self {
        self.config.reverse_curve = Some(Rc::new(curve));
        self
    }
}

impl Styled for Hero {
    fn style(&mut self) -> &mut StyleRefinement {
        self.div.style()
    }
}

impl RenderOnce for Hero {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let Hero {
            scope,
            tag,
            config,
            div,
        } = self;
        let hidden = scope
            .hidden
            .iter()
            .find(|(hidden, _)| *hidden == tag)
            .map(|(_, size)| *size);
        let child = (config.child)(window, cx);
        let content = match (hidden, &config.placeholder_builder) {
            (Some(size), Some(placeholder)) => placeholder(size, child, window, cx),
            (Some(_), None) | (None, _) => child,
        };
        let id = hero_bounds_id(scope.navigator, scope.route, &tag);
        scope.registry.add_hero(Registered {
            route: scope.route,
            tag,
            config: config.clone(),
        });
        div.relative()
            .when(
                hidden.is_some() && config.placeholder_builder.is_none(),
                |this| this.opacity(0.),
            )
            .child(content)
            .child(bounds_recorder(id))
    }
}
