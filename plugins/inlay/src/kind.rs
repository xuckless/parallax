//! What a kind is. Every kind's impl of [`InlayKind`] is generated from its spec (docs/inlay-specs.md); an app only
//! sees the props struct, its event enum and its command enum.

use std::ffi::CStr;
use std::rc::Rc;

use parallax::gpui::{AnyElement, App, SharedString, Window};

use crate::Error;
use crate::host::{InlayEventSender, InlayImplementedInRust};
use crate::value::WireReader;

/// Sends a kind's event to the app's handlers: what a fallback calls.
pub type SendEventToApp<E> = Rc<dyn Fn(E, &mut Window, &mut App)>;

/// Makes a kind implemented in Rust (Windows, Linux, the web).
pub type RustConstructor =
    fn(InlayEventSender, &mut Window, &mut App) -> Result<Rc<dyn InlayImplementedInRust>, Error>;

/// A kind's props, with its wire codec: what a view ([`InlayViewKind`]) and an object ([`InlayObjectKind`]) share.
pub trait InlayKind: Clone + PartialEq + 'static {
    type Event: 'static;
    type Command: 'static;

    const KIND_SPEC: InlayKindSpec;

    /// One bit per prop that differs from `previous`, in the spec's order.
    fn changed_props_mask(&self, previous: &Self) -> u64;
    /// The props whose bits are set, in the spec's order.
    fn write_props(&self, mask: u64, out: &mut Vec<u8>);
    fn read_event(index: u16, from: &mut WireReader) -> Option<Self::Event>;
    /// Takes the value an event says its view already shows (the spec's `updates_prop`), so the next diff compares with
    /// that: an app that refuses a switch's change has the old value sent back. True when a prop changed.
    fn apply_event(&mut self, event: &Self::Event) -> bool;
    /// The command's arguments into `out`; returns its index.
    fn write_command(command: &Self::Command, out: &mut Vec<u8>) -> u16;
}

/// A kind with an OS view, which an [`Inlay`](crate::Inlay) shows.
pub trait InlayViewKind: InlayKind {
    const VIEW_SPEC: InlayViewSpec;

    /// The kind drawn by Parallax, where the target has no OS view for it; `None` leaves the inlay its placeholder.
    /// `accessibility_label` is the inlay's own.
    fn parallax_fallback(
        &self,
        _accessibility_label: Option<&SharedString>,
        _send_event: SendEventToApp<Self::Event>,
        _: &mut Window,
        _: &mut App,
    ) -> Option<AnyElement> {
        None
    }
}

/// A kind of OS state without a view, which a [`NativeObject`](crate::NativeObject) holds.
pub trait InlayObjectKind: InlayKind {}

/// A kind's name and where it is implemented, as its spec states them.
#[derive(Clone, Copy, Debug)]
#[non_exhaustive]
pub struct InlayKindSpec {
    /// Unique among an app's kinds.
    pub name: &'static str,
    /// The generated Objective-C factory class, looked up by name at run time, so a binary built without the
    /// plugin's Swift (a plain `cargo run` on macOS) falls back instead of failing to link.
    pub apple_factory_class: Option<&'static CStr>,
    /// The Kotlin class, dotted.
    pub android_class: Option<&'static str>,
    /// The Rust implementation, on a target that has one.
    pub rust_constructor: Option<RustConstructor>,
}

impl InlayKindSpec {
    pub const fn new(name: &'static str) -> Self {
        Self {
            name,
            apple_factory_class: None,
            android_class: None,
            rust_constructor: None,
        }
    }

    pub const fn apple_factory_class(mut self, class: &'static CStr) -> Self {
        self.apple_factory_class = Some(class);
        self
    }

    pub const fn android_class(mut self, class: &'static str) -> Self {
        self.android_class = Some(class);
        self
    }

    /// `None` on a target the kind has no Rust for.
    pub const fn rust_constructor(mut self, constructor: Option<RustConstructor>) -> Self {
        self.rust_constructor = constructor;
        self
    }
}

/// What a kind's view is like, as its spec states it.
#[derive(Clone, Copy, Debug)]
#[non_exhaustive]
pub struct InlayViewSpec {
    pub kind: InlayKindSpec,
    pub input: Input,
    pub layer: Layer,
    /// Its size comes from the OS view, measured once per props and constraint.
    pub sized_by_native_view: bool,
    pub off_screen_policy: OffScreenPolicy,
    /// The view says when it has drawn; until then the inlay shows its placeholder.
    pub reports_first_frame: bool,
    /// A prop is a native object's handle, so a view given back must not go on holding its props.
    pub has_native_object_props: bool,
}

impl InlayViewSpec {
    pub const fn new(
        kind: InlayKindSpec,
        input: Input,
        off_screen_policy: OffScreenPolicy,
    ) -> Self {
        Self {
            kind,
            input,
            layer: Layer::Under,
            sized_by_native_view: false,
            off_screen_policy,
            reports_first_frame: false,
            has_native_object_props: false,
        }
    }

    pub const fn over(mut self) -> Self {
        self.layer = Layer::Over;
        self
    }

    pub const fn sized_by_native_view(mut self) -> Self {
        self.sized_by_native_view = true;
        self
    }

    pub const fn reports_first_frame(mut self) -> Self {
        self.reports_first_frame = true;
        self
    }

    pub const fn has_native_object_props(mut self) -> Self {
        self.has_native_object_props = true;
        self
    }
}

/// Who gets the touches inside an inlay's shape.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Input {
    /// The OS view, which keeps drags along `claims` from the scroll views around it.
    Os { claims: Axes },
    /// The app: the inlay is a picture (a video under GPUI's own controls).
    App,
}

/// The drag axes a view keeps for itself: none (a button), one (a slider), both (a map).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Axes {
    pub horizontal: bool,
    pub vertical: bool,
}

/// Where an inlay sits against GPUI's content.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Layer {
    /// Below GPUI, seen through a hole: whatever is painted later covers it.
    Under,
    /// Above GPUI, so OS glass samples the app beneath. Only for chrome; drawn as `Under` while a dialog or a menu
    /// shows. On targets whose glass samples nothing (every one but Apple's) it is drawn as `Under`.
    Over,
}

/// What happens to a view whose inlay leaves the screen.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum OffScreenPolicy {
    /// It goes to the kind's pool at once, for the next row. `views_made_ahead` are made on idle frames before any is
    /// needed.
    ReturnToPool { views_made_ahead: usize },
    /// It sleeps with its state (a web page, a map). Past `max_live_views` in a window, the one out of sight longest is
    /// destroyed.
    KeepState { max_live_views: usize },
}
