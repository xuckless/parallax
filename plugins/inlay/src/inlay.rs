//! [`Inlay`]: an OS view as a GPUI element. The element says what it wants and where; the
//! facade's visibility_lifecycle.rs decides what happens, engine.rs does it.

use std::cell::{Cell, RefCell};
use std::ffi::c_void;
use std::ptr::NonNull;
use std::rc::Rc;

use parallax::gpui::{
    AnyElement, App, AvailableSpace, Bounds, CornerShape, Corners, Element, ElementId,
    GlobalElementId, Hsla, InspectorElementId, IntoElement, LayoutId, NativeViewFocusExit,
    NativeViewPointerInput, NativeViewStacking, NativeViewStyle, ParentElement, Pixels, Refineable,
    SharedString, Size, Style, StyleRefinement, Styled, Window, WindowId, div, px, size,
    transparent_black,
};
use parallax::widgets::{ActiveTheme as _, Root, Theme};

use crate::Error;
use crate::engine::{Engine, Evict, Measured, OsView};
use crate::group::Stand;
use crate::kind::{InlayViewKind, InlayViewSpec, OffScreenPolicy, SendEventToApp};
use crate::life::{Action, Event, Phase, ScreenProximity, step};
use crate::paint;
use crate::value::{WireReader, WireValue};
use crate::wire::{InlayId, event};

type Handler<E> = Rc<dyn Fn(&E, &mut Window, &mut App)>;
type OnNativeViewAttached = Rc<dyn Fn(NonNull<c_void>, &mut Window, &mut App)>;

/// An OS view of kind `K`, laid out, clipped and covered like any element. Where the target has none, the kind's
/// Parallax fallback stands in, with the same events.
pub struct Inlay<K: InlayViewKind> {
    id: ElementId,
    props: K,
    style: StyleRefinement,
    native_view_style: NativeViewStyle,
    background_color: Option<Hsla>,
    accessibility_label: Option<SharedString>,
    placeholder: Option<AnyElement>,
    handlers: Vec<Handler<K::Event>>,
    on_native_view_attached: Option<OnNativeViewAttached>,
    command_sender: Option<InlayCommandSender<K>>,
}

/// Sends commands to the inlay given it ([`Inlay::command_sender`]).
pub struct InlayCommandSender<K>(Rc<Cell<Option<InlayId>>>, std::marker::PhantomData<K>);

impl<K> Default for InlayCommandSender<K> {
    fn default() -> Self {
        Self(Rc::default(), std::marker::PhantomData)
    }
}

impl<K> Clone for InlayCommandSender<K> {
    fn clone(&self) -> Self {
        Self(self.0.clone(), std::marker::PhantomData)
    }
}

impl<K: InlayViewKind> InlayCommandSender<K> {
    /// # Errors
    /// [`Error::NoLiveView`] while the inlay has no view (out of sight, or a fallback).
    pub fn send_command(&self, command: K::Command, cx: &mut App) -> Result<(), Error> {
        let id = self.0.get().ok_or(Error::NoLiveView(K::KIND_SPEC.name))?;
        let mut arguments = Vec::new();
        let index = K::write_command(&command, &mut arguments);
        let engine = Engine::of(cx);
        engine.batch.borrow_mut().command(id, index, &arguments);
        engine.flush_after(cx);
        Ok(())
    }
}

/// A kind's spec with the address the engine keeps.
trait Spec: InlayViewKind {
    const STATIC: &'static InlayViewSpec;
}

impl<K: InlayViewKind> Spec for K {
    const STATIC: &'static InlayViewSpec = &K::VIEW_SPEC;
}

/// An inlay's state between frames: where it is in its life, and its view while it has one. Dropped with the
/// element (a row scrolled out of a virtual list, a page left), which gives the view back.
struct Lease {
    engine: Rc<Engine>,
    spec: &'static InlayViewSpec,
    window: WindowId,
    phase: Cell<Phase>,
    view: RefCell<Option<OsView>>,
    /// The engine's clock when it went out of sight; `None` in sight.
    unseen: Cell<Option<u64>>,
    measured: RefCell<Option<Measured>>,
    /// Where it stood in its scroll group.
    stand: Cell<Option<Stand>>,
    /// The app's command sender's: the view it reaches.
    addressee: RefCell<Option<Rc<Cell<Option<InlayId>>>>>,
}

impl Lease {
    fn new(engine: Rc<Engine>, spec: &'static InlayViewSpec, window: WindowId) -> Self {
        Self {
            engine,
            spec,
            window,
            phase: Cell::new(Phase::Asleep),
            view: RefCell::default(),
            unseen: Cell::new(None),
            measured: RefCell::default(),
            stand: Cell::new(None),
            addressee: RefCell::default(),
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

    /// From now on `addressee` alone names the view. The one before is cleared unless another inlay has it by now.
    fn follow(&self, id: InlayId, addressee: Option<Rc<Cell<Option<InlayId>>>>) {
        let past = self.addressee.replace(addressee.clone());
        if let Some(past) = past.filter(|past| past.get() == Some(id)) {
            past.set(None);
        }
        if let Some(addressee) = addressee {
            addressee.set(Some(id));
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

impl<K: InlayViewKind> Inlay<K> {
    pub fn new(id: impl Into<ElementId>, props: K) -> Self {
        // Elsewhere the view stands on GPUI's content, shadow and all.
        let corner_radius = K::VIEW_SPEC
            .android_corner_radius
            .filter(|_| cfg!(target_os = "android"));
        Self {
            id: id.into(),
            props,
            style: StyleRefinement::default(),
            native_view_style: NativeViewStyle {
                stacking: K::VIEW_SPEC.stacking,
                pointer_input: K::VIEW_SPEC.pointer_input,
                corner_radii: Corners::all(px(corner_radius.unwrap_or_default())),
                ..Default::default()
            },
            background_color: None,
            accessibility_label: None,
            placeholder: None,
            handlers: Vec::new(),
            on_native_view_attached: None,
            command_sender: None,
        }
    }

    /// The view shows, and takes touches, only inside these corners.
    pub fn corner_radii(mut self, radii: impl Into<Corners<Pixels>>) -> Self {
        self.native_view_style.corner_radii = radii.into();
        self
    }

    pub fn corner_shape(mut self, shape: CornerShape) -> Self {
        self.native_view_style.corner_shape = shape;
        self
    }

    /// In place of the kind's own. An inlay `AboveGpuiContent` goes below by itself while a dialog, sheet, drawer,
    /// popover or menu shows, which GPUI could not draw over it otherwise; say `BelowGpuiContent` for anything of the
    /// app's own that covers it (a page sliding over a tab bar).
    pub fn stacking(mut self, stacking: NativeViewStacking) -> Self {
        self.native_view_style.stacking = stacking;
        self
    }

    /// Who gets the pointer input that starts on the view, in place of what the kind's spec says: `PageOnly` for a map
    /// that is only a picture in a feed, `ViewOnly` for a web page that fills the window.
    pub fn pointer_input(mut self, pointer_input: NativeViewPointerInput) -> Self {
        self.native_view_style.pointer_input = pointer_input;
        self
    }

    /// The colour of what the inlay sits on. The app's own pixels are cut away under a view, so this fills whatever the
    /// view leaves see-through (round a switch, along a slider's track), and the gap while it catches up with its
    /// place (`NativeView::set_background`). Without one it is the theme's `background`, where the app set a theme; a
    /// view above GPUI's content (glass, on macOS and iOS) stays see-through. Set it where the inlay sits on another
    /// colour: a card, a video's black bars.
    pub fn background_color(mut self, color: impl Into<Hsla>) -> Self {
        self.background_color = Some(color.into());
        self
    }

    /// What assistive technology calls the view.
    pub fn accessibility_label(mut self, label: impl Into<SharedString>) -> Self {
        self.accessibility_label = Some(label.into());
        self
    }

    /// Shown while the inlay has no view, or one that has not drawn yet, and for good where the target has neither the
    /// OS view nor a widget for the kind (a map on X11).
    pub fn placeholder(mut self, placeholder: impl IntoElement) -> Self {
        self.placeholder = Some(placeholder.into_any_element());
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

    /// Hands over the OS view itself (`UIView *`, `NSView *`, a JNI global reference, a COM pointer) once each time the
    /// inlay gets one: the way to what its spec doesn't cover. What it changes stays on the view, so a pooled kind
    /// should set the same things every time.
    pub fn on_native_view_attached(
        mut self,
        handler: impl Fn(NonNull<c_void>, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_native_view_attached = Some(Rc::new(handler));
        self
    }

    /// `sender`'s commands go to this inlay from here on: `AnimateCameraTo`, `EnterPictureInPicture`.
    pub fn command_sender(mut self, sender: &InlayCommandSender<K>) -> Self {
        self.command_sender = Some(sender.clone());
        self
    }

    fn send_event(&self) -> SendEventToApp<K::Event> {
        let handlers = self.handlers.clone();
        Rc::new(move |event, window, cx| {
            for handler in &handlers {
                handler(&event, window, cx);
            }
        })
    }

    /// What the view's events do from this frame on.
    fn hear(&self, lease: &Rc<Lease>, window: &Window) -> crate::engine::Hear {
        let send_event = self.send_event();
        let lease = Rc::downgrade(lease);
        let handle = window.window_handle();
        Rc::new(move |index, bytes, cx| {
            let Some(lease) = lease.upgrade() else {
                return;
            };
            let mut from = WireReader::new(bytes);
            // The window closed in the meantime: nobody to tell.
            handle
                .update(cx, |_, window, cx| match index {
                    event::FIRST_FRAME_DRAWN => {
                        if lease.on(Event::Drawn) == Action::Unveil {
                            window.refresh();
                        }
                    }
                    event::FAILED => {
                        let why = SharedString::read_from(&mut from).unwrap_or_default();
                        log::error!("inlay: {} broke: {why}", K::KIND_SPEC.name);
                        lease.on(Event::Broke);
                        window.refresh();
                    }
                    event::GRAPHICS_DEVICE_LOST => {
                        lease.on(Event::Lost);
                        window.refresh();
                    }
                    event::WANTS_SIZE => {
                        let wanted = f64::read_from(&mut from).zip(f64::read_from(&mut from));
                        let key = lease.measured.borrow().clone();
                        if let Some(((width, height), key)) = wanted.zip(key)
                            && lease
                                .engine
                                .resized(key, size(px(width as f32), px(height as f32)))
                        {
                            window.refresh();
                        }
                    }
                    event::TAB_WENT_PAST_END => {
                        let end = match bool::read_from(&mut from) {
                            Some(false) => NativeViewFocusExit::BeforeFirstPart,
                            Some(true) | None => NativeViewFocusExit::PastLastPart,
                        };
                        // Cloned out: moving the focus runs the app's handlers.
                        let view = lease.view.borrow().as_ref().map(|view| view.view.clone());
                        if let Some(view) = view {
                            view.leave_focus(end, window, cx);
                        }
                    }
                    _ => match K::read_event(index, &mut from) {
                        Some(event) => {
                            let echoed = lease
                                .view
                                .borrow_mut()
                                .as_mut()
                                .and_then(|view| view.shows.as_mut()?.downcast_mut::<K>())
                                .is_some_and(|shows| shows.apply_event(&event));
                            send_event(event, window, cx);
                            if echoed {
                                // So an app that kept the old value has it sent back.
                                window.refresh();
                            }
                        }
                        None => {
                            log::error!(
                                "inlay: {}: event {index} does not decode",
                                K::KIND_SPEC.name
                            );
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
                if let Some((handler, view)) = self
                    .on_native_view_attached
                    .as_ref()
                    .zip(lease.engine.host.raw(id))
                {
                    handler(view, window, cx);
                }
                if !K::VIEW_SPEC.reports_first_frame {
                    lease.on(Event::Drawn);
                }
            }
            Err(error) => {
                log::error!("inlay: {error}");
                lease.on(Event::Broke);
            }
        }
    }

    /// This frame's props, proximity and route for the view the lease holds.
    fn sync(
        &self,
        lease: &Rc<Lease>,
        proximity: ScreenProximity,
        window: &mut Window,
        cx: &mut App,
    ) {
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
            Some(shows) => self.props.changed_props_mask(shows),
            None => u64::MAX,
        };
        if mask != 0 {
            engine
                .batch
                .borrow_mut()
                .props(view.id, mask, |mask, out| self.props.write_props(mask, out));
            view.shows = Some(Box::new(self.props.clone()));
        }
        // A view the last frame left out (its page was not painted) lost its picture: it hears that it shows again.
        let back = proximity == ScreenProximity::Visible && view.view.bounds(window).is_none();
        if view.proximity != proximity || back {
            view.proximity = proximity;
            engine.batch.borrow_mut().proximity(view.id, proximity);
        }
        engine.rehear(view.id, self.hear(lease, window));
        let theme = Theme::try_global(cx).ok().map(|_| cx.theme());
        let theme = theme.map(|theme| (theme.appearance, theme.colors.background));
        // Nothing is cut away under a view above the content, which shows through it. Only these two have any.
        let is_above = self.native_view_style.stacking == NativeViewStacking::AboveGpuiContent
            && cfg!(any(target_os = "macos", target_os = "ios"));
        let behind = theme.filter(|_| !is_above).map(|(_, color)| color);
        // A view from the pool may have the last inlay's.
        let background = (self.background_color.or(behind)).unwrap_or_else(transparent_black);
        if view.background != background {
            view.background = background;
            engine.batch.borrow_mut().background(view.id, background);
            view.view.set_background(background, cx);
        }
        // The app's theme, not the OS's setting: a dark app on a light phone has dark controls.
        let appearance = theme.map(|(appearance, _)| appearance);
        if let Some(appearance) = appearance.filter(|_| view.appearance != appearance) {
            view.appearance = Some(appearance);
            engine.batch.borrow_mut().appearance(view.id, appearance);
        }
        if view.accessibility_label != self.accessibility_label {
            view.accessibility_label = self.accessibility_label.clone();
            view.view
                .set_accessibility_label(self.accessibility_label.clone().unwrap_or_default());
        }
        lease.follow(
            view.id,
            self.command_sender
                .as_ref()
                .map(|InlayCommandSender(addressee, _)| addressee.clone()),
        );
        engine.flush_after(cx);
    }
}

impl<K: InlayViewKind> Styled for Inlay<K> {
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

impl<K: InlayViewKind> Element for Inlay<K> {
    type RequestLayoutState = Shown;
    /// What is painted in the element's place: the view and its placeholder.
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
        if !engine.host.supports(&K::KIND_SPEC) {
            let mut wrap = div();
            *wrap.style() = self.style.clone();
            let mut fallback = wrap
                .children(
                    self.props
                        .parallax_fallback(
                            self.accessibility_label.as_ref(),
                            self.send_event(),
                            window,
                            cx,
                        )
                        .or_else(|| self.placeholder.take()),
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
        let layout = if K::VIEW_SPEC.sized_by_native_view {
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
        let proximity = ScreenProximity::of(bounds, window.content_mask().bounds);
        lease.unseen.set(match proximity {
            ScreenProximity::Visible => None,
            ScreenProximity::Near | ScreenProximity::Far => {
                lease.unseen.get().or(Some(lease.engine.clock()))
            }
        });
        // proximity × policy → the event its life hears: a kept view out of sight only sleeps (its proximity op says
        // so), and is made ahead only where it wouldn't be the one the cap takes again.
        let event = match (proximity, K::VIEW_SPEC.off_screen_policy) {
            (ScreenProximity::Visible, _)
            | (ScreenProximity::Near, OffScreenPolicy::ReturnToPool { .. }) => Some(Event::Near),
            (ScreenProximity::Near, OffScreenPolicy::KeepState { .. }) => lease
                .engine
                .has_room(K::STATIC, lease.window)
                .then_some(Event::Near),
            (ScreenProximity::Far, OffScreenPolicy::ReturnToPool { .. }) => Some(Event::Far),
            (ScreenProximity::Far, OffScreenPolicy::KeepState { .. }) => {
                (lease.phase.get() == Phase::Failed).then_some(Event::Far)
            }
        };
        if event.map(|event| lease.on(event)) == Some(Action::Mount) {
            self.mount(&lease, window, cx);
        }
        self.sync(&lease, proximity, window, cx);

        // Kept kinds (a page, a map) take focus and text, which a moved container may not give them: they go alone.
        let group = match K::VIEW_SPEC.off_screen_policy {
            OffScreenPolicy::ReturnToPool { .. } => lease.engine.groups.borrow().last().cloned(),
            OffScreenPolicy::KeepState { .. } => None,
        };
        if let Some(group) = group {
            let stand = group.stand(lease.stand.get(), bounds.origin);
            lease.stand.set(Some(stand));
        }
        let held = lease.view.borrow();
        let view = held.as_ref().map(|view| {
            let mut style = self.native_view_style;
            if Root::overlay_shown(window, cx) {
                style.stacking = NativeViewStacking::BelowGpuiContent;
            }
            paint::element(&view.view, style, bounds.size, lease.engine.inlay(view.id))
        });
        let placeholder = match lease.phase.get() {
            Phase::Live => None,
            Phase::Asleep | Phase::Warming | Phase::Failed => self
                .placeholder
                .take()
                .map(|placeholder| div().absolute().inset_0().child(placeholder)),
        };
        drop(held);
        let mut content = div()
            .relative()
            .size_full()
            .children(view)
            .children(placeholder)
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
            (Shown::Os(_), Some(content)) => match K::VIEW_SPEC.off_screen_policy {
                OffScreenPolicy::ReturnToPool { .. } => content.paint(window, cx),
                OffScreenPolicy::KeepState { .. } => {
                    window.with_native_view_scroll_group(None, |window| content.paint(window, cx))
                }
            },
            (Shown::Os(_), None) => {}
        }
    }
}
