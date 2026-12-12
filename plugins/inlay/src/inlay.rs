//! [`Inlay`]: an OS view as a GPUI element. The element says what it wants and where; life.rs decides what happens,
//! engine.rs does it.

use std::cell::{Cell, RefCell};
use std::ffi::c_void;
use std::ptr::NonNull;
use std::rc::Rc;

use parallax::gpui::{
    AnyElement, App, AvailableSpace, Bounds, CornerShape, Corners, Element, ElementId,
    GlobalElementId, Hsla, InspectorElementId, IntoElement, LayoutId, ParentElement, Pixels,
    Refineable, SharedString, Size, Style, StyleRefinement, Styled, Window, WindowId, div, px,
    size, transparent_black,
};
use parallax::widgets::{ActiveTheme as _, Root, Theme};

use crate::Error;
use crate::engine::{Engine, Evict, Measured, OsView};
use crate::group::Stand;
use crate::kind::{Emit, Keep, Layer, ViewKind, ViewSpec};
use crate::life::{Action, Event, Phase, Sight, step};
use crate::paint;
use crate::value::{Reader, Value};
use crate::wire::{Id, event};

type Handler<E> = Rc<dyn Fn(&E, &mut Window, &mut App)>;
type OnView = Rc<dyn Fn(NonNull<c_void>, &mut Window, &mut App)>;

/// An OS view of kind `K`, laid out, clipped and covered like any element. Where the target has none, the kind's
/// Parallax fallback stands in, with the same events.
pub struct Inlay<K: ViewKind> {
    id: ElementId,
    props: K,
    style: StyleRefinement,
    corners: Corners<Pixels>,
    corner_shape: CornerShape,
    layer: Layer,
    background: Option<Hsla>,
    label: Option<SharedString>,
    poster: Option<AnyElement>,
    handlers: Vec<Handler<K::Event>>,
    on_view: Option<OnView>,
    track: Option<InlayRef<K>>,
}

/// Commands to a live inlay: [`Inlay::track`] it, then [`send`](Self::send).
pub struct InlayRef<K>(Rc<Cell<Option<Id>>>, std::marker::PhantomData<K>);

impl<K> Default for InlayRef<K> {
    fn default() -> Self {
        Self(Rc::default(), std::marker::PhantomData)
    }
}

impl<K> Clone for InlayRef<K> {
    fn clone(&self) -> Self {
        Self(self.0.clone(), std::marker::PhantomData)
    }
}

impl<K: ViewKind> InlayRef<K> {
    /// # Errors
    /// [`Error::NotLive`] while the inlay has no view (out of sight, or a fallback).
    pub fn send(&self, command: K::Command, cx: &mut App) -> Result<(), Error> {
        let id = self.0.get().ok_or(Error::NotLive(K::SPEC.name))?;
        let mut arguments = Vec::new();
        let index = K::command(&command, &mut arguments);
        let engine = Engine::of(cx);
        engine.batch.borrow_mut().command(id, index, &arguments);
        engine.flush_after(cx);
        Ok(())
    }
}

/// A kind's spec with the address the engine keeps.
trait Spec: ViewKind {
    const STATIC: &'static ViewSpec;
}

impl<K: ViewKind> Spec for K {
    const STATIC: &'static ViewSpec = &K::VIEW;
}

/// An inlay's state between frames: where it is in its life, and its view while it has one. Dropped with the
/// element (a row scrolled out of a virtual list, a page left), which gives the view back.
struct Lease {
    engine: Rc<Engine>,
    spec: &'static ViewSpec,
    window: WindowId,
    phase: Cell<Phase>,
    view: RefCell<Option<OsView>>,
    /// The engine's clock when it went out of sight; `None` in sight.
    unseen: Cell<Option<u64>>,
    measured: RefCell<Option<Measured>>,
    /// Where it stood in its scroll group.
    stand: Cell<Option<Stand>>,
    track: RefCell<Option<Rc<Cell<Option<Id>>>>>,
}

impl Lease {
    fn new(engine: Rc<Engine>, spec: &'static ViewSpec, window: WindowId) -> Self {
        Self {
            engine,
            spec,
            window,
            phase: Cell::new(Phase::Asleep),
            view: RefCell::default(),
            unseen: Cell::new(None),
            measured: RefCell::default(),
            stand: Cell::new(None),
            track: RefCell::default(),
        }
    }

    /// Takes the step, and gives the view back when it says so; mounting and unveiling are the element's.
    fn on(&self, event: Event) -> Action {
        let (next, action) = step(self.phase.get(), event);
        self.phase.set(next);
        match action {
            Action::Release => self.release(),
            Action::Discard => {
                if let Some(view) = self.take() {
                    self.engine.destroy(view);
                }
            }
            Action::None | Action::Mount | Action::Unveil => {}
        }
        action
    }

    fn release(&self) {
        if let Some(view) = self.take() {
            self.engine.take_back(self.spec, self.window, view);
        }
    }

    /// Out of the cell before anything happens to it: giving it back may destroy it.
    fn take(&self) -> Option<OsView> {
        let view = self.view.borrow_mut().take()?;
        self.follow(view.id, None);
        Some(view)
    }

    /// From now on `track` alone names the view. The one before is cleared unless another inlay has it by now.
    fn follow(&self, id: Id, track: Option<Rc<Cell<Option<Id>>>>) {
        let past = self.track.replace(track.clone());
        if let Some(past) = past.filter(|past| past.get() == Some(id)) {
            past.set(None);
        }
        if let Some(track) = track {
            track.set(Some(id));
        }
    }
}

/// Gives the view back to the engine, which owns it.
impl Drop for Lease {
    fn drop(&mut self) {
        self.release();
    }
}

impl Evict for Lease {
    fn has_view(&self) -> bool {
        self.view.borrow().is_some()
    }
    fn unseen_since(&self) -> Option<u64> {
        self.unseen.get()
    }
    fn evict(&self) {
        self.on(Event::Evict);
    }
}

impl<K: ViewKind> Inlay<K> {
    pub fn new(id: impl Into<ElementId>, props: K) -> Self {
        Self {
            id: id.into(),
            props,
            style: StyleRefinement::default(),
            corners: Corners::default(),
            corner_shape: CornerShape::default(),
            layer: K::VIEW.layer,
            background: None,
            label: None,
            poster: None,
            handlers: Vec::new(),
            on_view: None,
            track: None,
        }
    }

    /// The hole's corners: the view shows, and takes touches, only inside them.
    pub fn corners(mut self, radii: impl Into<Corners<Pixels>>) -> Self {
        self.corners = radii.into();
        self
    }

    pub fn corner_shape(mut self, shape: CornerShape) -> Self {
        self.corner_shape = shape;
        self
    }

    /// Over the kind's own layer. An `Over` inlay is drawn `Under` by itself while a dialog, sheet, drawer, popover or
    /// menu shows, which GPUI could not draw over it otherwise; say `Under` for anything of the app's own that covers
    /// it (a page sliding over a tab bar).
    pub fn layer(mut self, layer: Layer) -> Self {
        self.layer = layer;
        self
    }

    /// The colour of what the inlay sits on. The app's own pixels are cut away under a view, so this fills whatever the
    /// view leaves see-through (round a switch, along a slider's track), and the gap while it catches up with its
    /// place (`NativeView::set_background`).
    pub fn background(mut self, color: impl Into<Hsla>) -> Self {
        self.background = Some(color.into());
        self
    }

    /// What assistive technology calls the view.
    pub fn label(mut self, label: impl Into<SharedString>) -> Self {
        self.label = Some(label.into());
        self
    }

    /// Shown while the inlay has no view, or one that has not drawn yet, and for good where the target has neither the
    /// OS view nor a widget for the kind (a map on X11).
    pub fn poster(mut self, poster: impl IntoElement) -> Self {
        self.poster = Some(poster.into_any_element());
        self
    }

    /// The generated `on_…` methods are this, one per event.
    pub fn on_event(
        mut self,
        handler: impl Fn(&K::Event, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.handlers.push(Rc::new(handler));
        self
    }

    /// Hears the real OS object (`UIView *`, `NSView *`, a JNI global reference, a COM pointer) once each time the inlay
    /// gets a view: the way to what its spec doesn't cover. What it changes stays on the view, so a pooled kind should
    /// set the same things every time.
    pub fn on_view(
        mut self,
        open: impl Fn(NonNull<c_void>, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_view = Some(Rc::new(open));
        self
    }

    /// `inlay` sends this one commands from here on: `fly_to`, `enter_picture_in_picture`.
    pub fn track(mut self, inlay: &InlayRef<K>) -> Self {
        self.track = Some(inlay.clone());
        self
    }

    fn emit(&self) -> Emit<K::Event> {
        let handlers = self.handlers.clone();
        Rc::new(move |event, window, cx| {
            for handler in &handlers {
                handler(&event, window, cx);
            }
        })
    }

    /// What the view's events do from this frame on.
    fn hear(&self, lease: &Rc<Lease>, window: &Window) -> crate::engine::Hear {
        let emit = self.emit();
        let lease = Rc::downgrade(lease);
        let handle = window.window_handle();
        Rc::new(move |index, bytes, cx| {
            let Some(lease) = lease.upgrade() else {
                return;
            };
            let mut from = Reader::new(bytes);
            // The window closed in the meantime: nobody to tell.
            handle
                .update(cx, |_, window, cx| match index {
                    event::DRAWN => {
                        if lease.on(Event::Drawn) == Action::Unveil {
                            window.refresh();
                        }
                    }
                    event::BROKE => {
                        let why = SharedString::take(&mut from).unwrap_or_default();
                        log::error!("inlay: {} broke: {why}", K::SPEC.name);
                        lease.on(Event::Broke);
                        window.refresh();
                    }
                    event::LOST => {
                        lease.on(Event::Lost);
                        window.refresh();
                    }
                    event::RESIZED => {
                        let wanted = f64::take(&mut from).zip(f64::take(&mut from));
                        let key = lease.measured.borrow().clone();
                        if let Some(((width, height), key)) = wanted.zip(key)
                            && lease
                                .engine
                                .resized(key, size(px(width as f32), px(height as f32)))
                        {
                            window.refresh();
                        }
                    }
                    _ => match K::event(index, &mut from) {
                        Some(event) => {
                            let echoed = lease
                                .view
                                .borrow_mut()
                                .as_mut()
                                .and_then(|view| view.shows.as_mut()?.downcast_mut::<K>())
                                .is_some_and(|shows| shows.absorb(&event));
                            emit(event, window, cx);
                            if echoed {
                                // So an app that kept the old value has it sent back.
                                window.refresh();
                            }
                        }
                        None => {
                            log::error!("inlay: {}: event {index} does not decode", K::SPEC.name);
                        }
                    },
                })
                .ok();
        })
    }

    /// Gives the lease a view, and the app that view.
    fn mount(&self, lease: &Rc<Lease>, window: &mut Window, cx: &mut App) {
        match lease.engine.lend(K::STATIC, window, cx) {
            Ok(view) => {
                let id = view.id;
                lease.view.replace(Some(view));
                lease.engine.route(id, self.hear(lease, window));
                lease
                    .engine
                    .keep(K::STATIC, lease.window, Rc::downgrade(lease) as _);
                if let Some((open, raw)) = self.on_view.as_ref().zip(lease.engine.host.raw(id)) {
                    open(raw, window, cx);
                }
                if !K::VIEW.first_frame {
                    lease.on(Event::Drawn);
                }
            }
            Err(error) => {
                log::error!("inlay: {error}");
                lease.on(Event::Broke);
            }
        }
    }

    /// This frame's props, sight and route for the view the lease holds.
    fn sync(&self, lease: &Rc<Lease>, sight: Sight, window: &mut Window, cx: &mut App) {
        let mut held = lease.view.borrow_mut();
        let Some(view) = held.as_mut() else {
            return;
        };
        let engine = &lease.engine;
        let mask = match view
            .shows
            .as_ref()
            .and_then(|shows| shows.downcast_ref::<K>())
        {
            Some(shows) => self.props.changed(shows),
            None => u64::MAX,
        };
        if mask != 0 {
            engine
                .batch
                .borrow_mut()
                .props(view.id, mask, |mask, out| self.props.put(mask, out));
            view.shows = Some(Box::new(self.props.clone()));
        }
        // A view the last frame left out (its page was not painted) lost its picture: it hears that it shows again.
        let back = sight == Sight::Visible && view.view.bounds(window).is_none();
        if view.sight != sight || back {
            view.sight = sight;
            engine.batch.borrow_mut().sight(view.id, sight);
        }
        engine.rehear(view.id, self.hear(lease, window));
        // A view from the pool may have the last inlay's.
        let background = self.background.unwrap_or_else(transparent_black);
        if view.background != background {
            view.background = background;
            engine.batch.borrow_mut().background(view.id, background);
            view.view.set_background(background, cx);
        }
        // The app's theme, not the OS's setting: a dark app on a light phone has dark controls.
        let appearance = Theme::try_global(cx).ok().map(|_| cx.theme().appearance);
        if let Some(appearance) = appearance.filter(|_| view.appearance != appearance) {
            view.appearance = Some(appearance);
            engine.batch.borrow_mut().appearance(view.id, appearance);
        }
        if view.label != self.label {
            view.label = self.label.clone();
            view.view
                .set_accessibility_label(self.label.clone().unwrap_or_default());
        }
        lease.follow(
            view.id,
            self.track.as_ref().map(|InlayRef(track, _)| track.clone()),
        );
        engine.flush_after(cx);
    }
}

impl<K: ViewKind> Styled for Inlay<K> {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}

/// What this frame shows, chosen at layout.
#[doc(hidden)]
pub enum Shown {
    /// The target has no such view.
    Fallback(AnyElement),
    Os(Rc<RefCell<Option<Measured>>>),
}

impl<K: ViewKind> Element for Inlay<K> {
    type RequestLayoutState = Shown;
    /// What is painted in the element's place: the view and its poster.
    type PrepaintState = Option<AnyElement>;

    fn id(&self) -> Option<ElementId> {
        Some(self.id.clone())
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
    ) -> (LayoutId, Shown) {
        let engine = Engine::of(cx);
        if !engine.host.supports(&K::SPEC) {
            let mut wrap = div();
            *wrap.style() = self.style.clone();
            let mut fallback = wrap
                .children(
                    self.props
                        .fallback(self.label.as_ref(), self.emit(), window, cx)
                        .or_else(|| self.poster.take()),
                )
                .into_any_element();
            return (
                fallback.request_layout(window, cx),
                Shown::Fallback(fallback),
            );
        }
        engine.warm(K::STATIC, window, cx);
        let mut style = Style::default();
        style.refine(&self.style);
        let measured = Rc::new(RefCell::new(None));
        let layout = if K::VIEW.intrinsic {
            let props = self.props.clone();
            let key = measured.clone();
            window.request_measured_layout(style, move |known, available, window, cx| {
                let limit = |known: Option<Pixels>, available| match (known, available) {
                    (Some(known), _) => Some(known),
                    (None, AvailableSpace::Definite(available)) => Some(available),
                    (None, AvailableSpace::MinContent | AvailableSpace::MaxContent) => None,
                };
                let constraint = size(
                    limit(known.width, available.width),
                    limit(known.height, available.height),
                );
                let Some((wanted, measured)) = engine.measure(&props, constraint, window, cx)
                else {
                    return Size::default();
                };
                key.replace(Some(measured));
                size(
                    known.width.unwrap_or(wanted.width),
                    known.height.unwrap_or(wanted.height),
                )
            })
        } else {
            window.request_layout(style, [], cx)
        };
        (layout, Shown::Os(measured))
    }

    fn prepaint(
        &mut self,
        id: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        bounds: Bounds<Pixels>,
        shown: &mut Shown,
        window: &mut Window,
        cx: &mut App,
    ) -> Option<AnyElement> {
        let measured = match shown {
            Shown::Fallback(fallback) => {
                fallback.prepaint(window, cx);
                return None;
            }
            Shown::Os(measured) => measured.take(),
        };
        let engine = Engine::of(cx);
        let window_id = window.window_handle().window_id();
        let lease = window.with_element_state(id?, |lease: Option<Rc<Lease>>, _| {
            let lease = lease.unwrap_or_else(|| Rc::new(Lease::new(engine, K::STATIC, window_id)));
            (lease.clone(), lease)
        });
        lease.measured.replace(measured);
        let sight = Sight::of(bounds, window.content_mask().bounds);
        lease.unseen.set(match sight {
            Sight::Visible => None,
            Sight::Near | Sight::Far => lease.unseen.get().or(Some(lease.engine.clock())),
        });
        // sight × keep → the event its life hears: a kept view out of sight only sleeps (its sight op says so), and is
        // made ahead only where it wouldn't be the one the cap takes again.
        let event = match (sight, K::VIEW.keep) {
            (Sight::Visible, _) | (Sight::Near, Keep::Pool { .. }) => Some(Event::Near),
            (Sight::Near, Keep::Asleep { .. }) => lease
                .engine
                .has_room(K::STATIC, lease.window)
                .then_some(Event::Near),
            (Sight::Far, Keep::Pool { .. }) => Some(Event::Far),
            (Sight::Far, Keep::Asleep { .. }) => {
                (lease.phase.get() == Phase::Failed).then_some(Event::Far)
            }
        };
        if event.map(|event| lease.on(event)) == Some(Action::Mount) {
            self.mount(&lease, window, cx);
        }
        self.sync(&lease, sight, window, cx);

        // Kept kinds (a page, a map) take focus and text, which a moved container may not give them: they go alone.
        let group = match K::VIEW.keep {
            Keep::Pool { .. } => lease.engine.groups.borrow().last().cloned(),
            Keep::Asleep { .. } => None,
        };
        if let Some(group) = group {
            let stand = group.stand(lease.stand.get(), bounds.origin);
            lease.stand.set(Some(stand));
        }
        let held = lease.view.borrow();
        let view = held.as_ref().map(|view| {
            let shape = paint::Shape {
                corners: self.corners,
                corner_shape: self.corner_shape,
                layer: match self.layer {
                    Layer::Over if Root::overlay_shown(window, cx) => Layer::Under,
                    layer => layer,
                },
                input: K::VIEW.input,
            };
            paint::element(&view.view, shape, bounds.size, lease.engine.inlay(view.id))
        });
        let poster = match lease.phase.get() {
            Phase::Live => None,
            Phase::Asleep | Phase::Warming | Phase::Failed => self
                .poster
                .take()
                .map(|poster| div().absolute().inset_0().child(poster)),
        };
        drop(held);
        let mut content = div()
            .relative()
            .size_full()
            .children(view)
            .children(poster)
            .into_any_element();
        content.prepaint_as_root(bounds.origin, bounds.size.into(), window, cx);
        Some(content)
    }

    fn paint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        _: Bounds<Pixels>,
        shown: &mut Shown,
        content: &mut Option<AnyElement>,
        window: &mut Window,
        cx: &mut App,
    ) {
        match (shown, content) {
            (Shown::Fallback(fallback), _) => fallback.paint(window, cx),
            (Shown::Os(_), Some(content)) => match K::VIEW.keep {
                Keep::Pool { .. } => content.paint(window, cx),
                Keep::Asleep { .. } => {
                    window.with_native_view_group(None, |window| content.paint(window, cx))
                }
            },
            (Shown::Os(_), None) => {}
        }
    }
}
