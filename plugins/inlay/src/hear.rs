//! A Rust-hosted view's size, place, focus and input. The window hears the input over such a view (Windows, Wayland:
//! `NativeViewInputSupport::ForwardedByApp`), so the view's element passes it on, as examples/native-view does for
//! WebView2.

use std::cell::{Cell, RefCell};
use std::rc::{Rc, Weak};

use parallax::gpui::{
    App, Bounds, DispatchPhase, Div, Focusable as _, InteractiveElement as _, IntoElement,
    KeyDownEvent, KeyUpEvent, ModifiersChangedEvent, MouseButton, MouseDownEvent, MouseExitEvent,
    MouseMoveEvent, MouseUpEvent, NativeView, ParentElement as _, PinchEvent, Pixels,
    PlatformInput, RenderOnce, ScrollEvent, StatefulInteractiveElement as _, Styled as _, Window,
    canvas,
};

use crate::host::RustInlay;
use crate::kind::Input;

/// `view`'s element, telling `rust` what happens to it.
#[derive(IntoElement)]
pub(crate) struct Heard {
    pub element: Div,
    pub view: NativeView,
    pub rust: Rc<dyn RustInlay>,
    pub input: Input,
}

/// What the view was last told, kept while its element is.
#[derive(Default)]
struct Told {
    /// The view that was told: an inlay that gets another one tells it everything. Held, so that no other view can get
    /// its address.
    view: RefCell<Option<Weak<dyn RustInlay>>>,
    placed: Cell<Option<Placed>>,
    focused: Cell<bool>,
    /// The buttons pressed on the view and still down: until the last is released it hears the pointer everywhere.
    held: RefCell<Vec<MouseButton>>,
}

#[derive(Clone, Copy, PartialEq)]
struct Placed {
    bounds: Bounds<Pixels>,
    scale: f32,
}

/// The view and what it was told.
struct Ear {
    rust: Rc<dyn RustInlay>,
    told: Rc<Told>,
}

impl Ear {
    fn place(&self, bounds: Bounds<Pixels>, scale: f32) {
        let before = self.told.placed.replace(Some(Placed { bounds, scale }));
        let view = Rc::downgrade(&self.rust);
        let told = self.told.view.replace(Some(view.clone()));
        let same = before.filter(|_| told.is_some_and(|told| told.ptr_eq(&view)));
        if same.is_none_or(|before| (before.bounds.size, before.scale) != (bounds.size, scale)) {
            self.rust.resize(bounds.size, scale);
        }
        if same.is_none_or(|before| (before.bounds.origin, before.scale) != (bounds.origin, scale))
        {
            self.rust.moved(bounds.origin, scale);
        }
    }

    /// After this frame: the OS may answer a focus change with messages of its own, which GPUI must be able to take.
    fn focus(&self, focused: bool, cx: &mut App) {
        if self.told.focused.replace(focused) != focused {
            let rust = self.rust.clone();
            cx.defer(move |_| rust.focus(focused));
        }
    }

    /// Passes `event` on, its position made relative to the view. True when the view used it.
    fn pass(&self, mut event: PlatformInput) -> bool {
        let position = match &mut event {
            PlatformInput::MouseDown(event) => Some(&mut event.position),
            PlatformInput::MouseUp(event) => Some(&mut event.position),
            PlatformInput::MouseMove(event) => Some(&mut event.position),
            PlatformInput::MouseExited(event) => Some(&mut event.position),
            PlatformInput::Scroll(event) => Some(&mut event.position),
            PlatformInput::Pinch(event) => Some(&mut event.position),
            // Keys have no position, and nothing below passes on the others.
            _ => None,
        };
        if let Some((position, placed)) = position.zip(self.told.placed.get()) {
            *position -= placed.bounds.origin;
        }
        self.rust.input(&event)
    }

    fn holds(&self) -> bool {
        !self.told.held.borrow().is_empty()
    }

    fn release(&self, event: &MouseUpEvent) {
        let count = {
            let mut held = self.told.held.borrow_mut();
            let count = held.len();
            held.retain(|button| *button != event.button);
            count - held.len()
        };
        if count == 0 {
            return;
        }
        self.pass(PlatformInput::MouseUp(event.clone()));
        let over = self
            .told
            .placed
            .get()
            .is_some_and(|placed| placed.bounds.contains(&event.position));
        if !over && !self.holds() {
            self.pass(PlatformInput::MouseExited(MouseExitEvent {
                position: event.position,
                pressed_button: None,
                modifiers: event.modifiers,
            }));
        }
    }
}

impl RenderOnce for Heard {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let told = window
            .use_keyed_state("heard", cx, |_, _| Rc::new(Told::default()))
            .read(cx)
            .clone();
        let ear = Rc::new(Ear {
            rust: self.rust,
            told,
        });
        let focus = self.view.focus_handle(cx);
        ear.focus(focus.is_focused(window), cx);

        let (placing, holding, painting) = (ear.clone(), ear.clone(), focus.clone());
        let takes_input = matches!(self.input, Input::Os { .. });
        let place = canvas(
            move |bounds, window, _| placing.place(bounds, window.scale_factor()),
            move |_, (), window, cx| {
                if !takes_input {
                    return;
                }
                holding.rust.paint(&painting, window, cx);
                // While a button pressed on the view is held: every move and its release, wherever the pointer is,
                // as the view's own window's mouse capture would give them.
                let moving = holding.clone();
                window.on_mouse_event(move |event: &MouseMoveEvent, phase, _, _| {
                    if phase == DispatchPhase::Capture && moving.holds() {
                        moving.pass(PlatformInput::MouseMove(event.clone()));
                    }
                });
                window.on_mouse_event(move |event: &MouseUpEvent, phase, _, _| {
                    if phase == DispatchPhase::Capture {
                        holding.release(event);
                    }
                });
            },
        )
        .absolute()
        // Its place in the flow would be after what the view holds.
        .top_0()
        .left_0()
        .size_full();
        let element = self.element.id("heard-input").child(place);
        if !takes_input {
            return element;
        }

        // An event the view used goes no further.
        macro_rules! pass {
            ($variant:ident, $event:ty) => {{
                let ear = ear.clone();
                move |event: &$event, _: &mut Window, cx: &mut App| {
                    if ear.pass(PlatformInput::$variant(event.clone())) {
                        cx.stop_propagation();
                    }
                }
            }};
        }
        let (scrolling, view) = (ear.clone(), self.view);
        let (down, moving, leaving) = (ear.clone(), ear.clone(), ear.clone());
        element
            .on_any_mouse_down(move |event: &MouseDownEvent, window, cx| {
                // Here, since a press the view uses stops before GPUI's own focus listener.
                window.focus(&focus, cx);
                down.told.held.borrow_mut().push(event.button);
                if down.pass(PlatformInput::MouseDown(event.clone())) {
                    cx.stop_propagation();
                }
            })
            .on_mouse_move(move |event, _, _| {
                if !moving.holds() {
                    moving.pass(PlatformInput::MouseMove(event.clone()));
                }
            })
            .on_hover(move |hovered, window, _| {
                if !hovered && !leaving.holds() {
                    leaving.pass(PlatformInput::MouseExited(MouseExitEvent {
                        position: window.mouse_position(),
                        pressed_button: None,
                        modifiers: window.modifiers(),
                    }));
                }
            })
            .on_scroll(move |event: &ScrollEvent, window, cx| {
                // GPUI says once per scroll whose it is. With Ctrl held it zooms what is under the pointer.
                let passed = (view.has_scroll(window) || event.modifiers.control)
                    && scrolling.pass(PlatformInput::Scroll(event.clone()));
                if passed {
                    cx.stop_propagation();
                }
            })
            .on_pinch(pass!(Pinch, PinchEvent))
            .on_key_down(pass!(KeyDown, KeyDownEvent))
            .on_key_up(pass!(KeyUp, KeyUpEvent))
            .on_modifiers_changed(pass!(ModifiersChanged, ModifiersChangedEvent))
    }
}
