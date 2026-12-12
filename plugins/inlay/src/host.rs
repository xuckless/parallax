//! The OS side, one module per target (`target`). Each has the same items:
//!
//! - `Host::new(events)`: once per app, on the main thread.
//! - `Host::supports(spec)`: whether this binary can make the kind.
//! - `Host::create(spec, id, generation, window, cx)`: makes it; the pointer `NativeView::new` takes, or `None` for an
//!   object (a kind with no view).
//! - `Host::apply(batch)`: one frame's changes, one crossing (wire.rs).
//! - `Host::measure(spec, props, width, height, window)`: the size a view with exactly these props (full mask) wants;
//!   a `None` constraint is unbounded. Synchronous, inside layout, and it may emit nothing.
//! - `Host::raw(id)`: the OS object itself, for `Inlay::on_view`.
//!
//! A new target: a module with the same items and its row here.

use std::any::Any;
use std::collections::HashMap;
use std::ffi::c_void;
use std::ptr::NonNull;
use std::rc::Rc;
use std::sync::Arc;
use std::sync::atomic::{AtomicU32, Ordering};

use parallax::gpui::{
    App, Bounds, FocusHandle, NativeView, Pixels, Point, SharedString, Size, Window,
};

use crate::life::Sight;
use crate::value::{Reader, Value};
use crate::wire::{Id, Sent, event};

#[cfg_attr(any(target_os = "macos", target_os = "ios"), path = "host/apple.rs")]
#[cfg_attr(target_os = "android", path = "host/android.rs")]
#[cfg_attr(
    not(any(target_os = "macos", target_os = "ios", target_os = "android")),
    path = "host/rust.rs"
)]
mod target;

pub(crate) use target::Host;

/// A width or height limit per axis; `None` is unbounded.
pub type Constraint = Size<Option<Pixels>>;

/// Sends a view's events to the engine, from any thread.
#[derive(Clone)]
pub struct Emitter {
    id: Id,
    generation: Arc<AtomicU32>,
    events: async_channel::Sender<Message>,
}

/// What wakes the engine outside a frame.
pub(crate) enum Message {
    Event(Sent),
    /// An inlay or object was dropped: the batch has its op.
    Flush,
}

impl Emitter {
    // Swift and Kotlin send their own events; only the Rust host makes these.
    #[cfg(not(any(target_os = "macos", target_os = "ios", target_os = "android")))]
    pub(crate) fn new(id: Id, events: async_channel::Sender<Message>) -> Self {
        Self {
            id,
            generation: Arc::default(),
            events,
        }
    }

    /// The view goes from the pool to another inlay.
    #[cfg(not(any(target_os = "macos", target_os = "ios", target_os = "android")))]
    pub(crate) fn renew(&self, generation: u32) {
        self.generation.store(generation, Ordering::Relaxed);
    }

    /// The view has drawn its first frame.
    pub fn drawn(&self) {
        self.emit(event::DRAWN, Vec::new());
    }

    /// What the view is composited with is gone (a lost GPU device): the inlay gets another view.
    pub fn lost(&self) {
        self.emit(event::LOST, Vec::new());
    }

    /// The view cannot go on: its inlay shows its poster again.
    pub fn broke(&self, why: impl Into<SharedString>) {
        let mut bytes = Vec::new();
        why.into().put(&mut bytes);
        self.emit(event::BROKE, bytes);
    }

    /// Event `index`, its values already put in `bytes`: what a kind's generated `…Event::say` calls.
    #[doc(hidden)]
    pub fn emit(&self, index: u16, bytes: Vec<u8>) {
        let sent = Sent {
            id: self.id,
            generation: self.generation.load(Ordering::Relaxed),
            index,
            bytes,
        };
        // Closed: the app is quitting, and nobody is left to hear it.
        self.events.try_send(Message::Event(sent)).ok();
    }
}

/// A kind implemented in Rust, for targets whose native code is Rust (Windows, Linux, the web). Called on the main
/// thread; interior mutability is the implementation's. Its spec's generated `…Props::take`, `…Command::take` and
/// `…Event::say` read and tell.
pub trait RustInlay: Any {
    /// What `NativeView::new` takes on this target. An object has none.
    fn view(&self) -> Option<NonNull<c_void>> {
        None
    }
    /// GPUI took the view: on Wayland, where its buffers go. The handle is the engine's, so keep no clone.
    fn attached(&self, _: &NativeView) {}
    /// A change's props, for `…Props::take`. `None` when they do not decode, which the engine logs.
    fn apply(&self, mask: u64, props: &mut Reader, peers: &Peers) -> Option<()>;
    /// For `…Command::take`; `None` as in [`apply`](Self::apply). A kind without commands is never sent one.
    fn command(&self, _index: u16, _arguments: &mut Reader, _: &Peers) -> Option<()> {
        None
    }
    /// `Visible` comes again when GPUI shows a view it had left out of a frame.
    fn sight(&self, _: Sight) {}
    /// Forget what the last inlay left: scroll, focus, highlights.
    fn renew(&self) {}
    /// Where the view goes in an element of size `room`: a picture that keeps its shape leaves bars, where the app's own
    /// background shows. Called inside layout, before this frame's props: refresh the window when the answer changes.
    fn place(&self, room: Size<Pixels>) -> Bounds<Pixels> {
        Bounds::new(Point::default(), room)
    }
    /// The view is about to leave the window for good: take out of it what must live on (the page of a session). It is
    /// dropped at the end of the frame.
    fn leave(&self) {}
    /// The view was laid out at this size, at the window's scale factor. Called inside layout when either changes, and
    /// before the first props: keep it, emit nothing.
    fn resize(&self, _: Size<Pixels>, _scale: f32) {}
    /// Its top left in the window, for the popups it opens itself. Called as [`resize`](Self::resize) is.
    fn moved(&self, _: Point<Pixels>, _scale: f32) {}
    /// The view has the window's keyboard, or lost it.
    fn focus(&self, _: bool) {}
    /// An `input = "os"` view's element is painted: the cursor over it and the input handler for its keyboard `focus`
    /// go to GPUI here, each frame. Refresh the window when they change.
    fn paint(&self, _focus: &FocusHandle, _: &mut Window, _: &mut App) {}
    /// Mouse (a button pressed on the view keeps it until the release, wherever the pointer goes), scroll, pinch and
    /// key events over or in an `input = "os"` view, positions relative to it. True when the view used it: what is
    /// around the view, key bindings included, then doesn't hear it.
    fn input(&self, _: &parallax::gpui::PlatformInput) -> bool {
        false
    }
}

/// The live views and objects by id: how a video view finds the player its handle prop names.
#[derive(Default)]
pub struct Peers(pub(crate) HashMap<Id, Rc<dyn RustInlay>>);

impl Peers {
    pub fn get<T: RustInlay>(&self, id: Id) -> Option<Rc<T>> {
        let peer: Rc<dyn Any> = self.0.get(&id)?.clone();
        peer.downcast().ok()
    }
}
