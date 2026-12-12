//! The controls drawn by Parallax's own widgets, where the target has no OS view for them (docs/inlay.md). One
//! function per kind, called from the generated `InlayViewKind::parallax_fallback`. The widgets are
//! controlled: each frame they show the props' value, and an event is the person's request, which the app may refuse.
//!
//! Ids: a fallback has no id. It is laid out inside its inlay's element, so every id (and keyed state) below sits in
//! that element's path and two inlays never collide. To add a kind: a file here, its `mod` and `use` lines.

mod button;
mod color_picker_button;
mod date_picker;
mod menu_button;
mod segmented_control;
mod slider;
mod stepper;
mod switch;

use std::cell::RefCell;
use std::rc::Rc;

use parallax::gpui::{
    App, AppContext as _, Context, ElementId, Entity, EventEmitter, Subscription, Window,
};
use parallax_inlay::SendEventToApp;

pub(crate) use button::button;
pub(crate) use color_picker_button::color_picker_button;
pub(crate) use date_picker::date_picker;
pub(crate) use menu_button::menu_button;
pub(crate) use segmented_control::segmented_control;
pub(crate) use slider::slider;
pub(crate) use stepper::stepper;
pub(crate) use switch::switch;

/// A widget's state entity, kept across frames, with the subscription that turns its events into the kind's.
/// `send_event` is replaced every frame: the app's handlers are new closures each time.
struct Bound<S, E> {
    state: Entity<S>,
    send_event: Rc<RefCell<SendEventToApp<E>>>,
    _subscription: Subscription,
}

/// The state `make` builds the first time under `key`, whose events `translate` turns into the kind's events (`None`:
/// not one the kind has). Returns the entity.
pub(crate) fn bound<S, W, E>(
    key: impl Into<ElementId>,
    send_event: &SendEventToApp<E>,
    translate: fn(&W) -> Option<E>,
    make: impl FnOnce(&mut Window, &mut Context<S>) -> S,
    window: &mut Window,
    cx: &mut App,
) -> Entity<S>
where
    S: EventEmitter<W> + 'static,
    W: 'static,
    E: 'static,
{
    let first = send_event.clone();
    let held = window.use_keyed_state(key, cx, |window, cx| {
        let state = cx.new(|cx| make(window, cx));
        let send_event = Rc::new(RefCell::new(first));
        let target = send_event.clone();
        let subscription = window.subscribe(&state, cx, move |_, event: &W, window, cx| {
            if let Some(event) = translate(event) {
                let send_event = target.borrow().clone();
                send_event(event, window, cx);
            }
        });
        Bound {
            state,
            send_event,
            _subscription: subscription,
        }
    });
    let held = held.read(cx);
    held.send_event.replace(send_event.clone());
    held.state.clone()
}
