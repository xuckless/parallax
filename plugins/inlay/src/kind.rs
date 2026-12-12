//! What a kind is. Every kind's impl of [`Kind`] is generated from its spec (docs/inlay-specs.md); an app only sees
//! the props struct, its event enum and its command enum.

use std::ffi::CStr;
use std::rc::Rc;

use parallax::gpui::{AnyElement, App, SharedString, Window};

use crate::Error;
use crate::host::{Emitter, RustInlay};
use crate::value::Reader;

/// A kind's event reaching the app's handlers: what a fallback calls.
pub type Emit<E> = Rc<dyn Fn(E, &mut Window, &mut App)>;

/// Makes a kind implemented in Rust (Windows, Linux, the web).
pub type RustFactory = fn(Emitter, &mut Window, &mut App) -> Result<Rc<dyn RustInlay>, Error>;

/// A kind's props, with its wire codec: what a view ([`ViewKind`]) and an object ([`ObjectKind`]) share.
pub trait Kind: Clone + PartialEq + 'static {
    type Event: 'static;
    type Command: 'static;

    const SPEC: KindSpec;

    /// One bit per prop that differs from `previous`, in the spec's order.
    fn changed(&self, previous: &Self) -> u64;
    /// The props whose bits are set, in the spec's order.
    fn put(&self, mask: u64, out: &mut Vec<u8>);
    fn event(index: u16, from: &mut Reader) -> Option<Self::Event>;
    /// Takes the value an event says its view already shows (the spec's `echoes`), so the next diff compares with
    /// that: an app that refuses a switch's change has the old value sent back. True when a prop changed.
    fn absorb(&mut self, event: &Self::Event) -> bool;
    /// The command's arguments into `out`; returns its index.
    fn command(command: &Self::Command, out: &mut Vec<u8>) -> u16;
}

/// A kind with an OS view, which an [`Inlay`](crate::Inlay) shows.
pub trait ViewKind: Kind {
    const VIEW: ViewSpec;

    /// The kind drawn by Parallax, where the target has no OS view for it; `None` leaves the inlay its poster. `label`
    /// is the inlay's own, for assistive technology.
    fn fallback(
        &self,
        _label: Option<&SharedString>,
        _emit: Emit<Self::Event>,
        _: &mut Window,
        _: &mut App,
    ) -> Option<AnyElement> {
        None
    }
}

/// A kind of OS state without a view, which an [`Object`](crate::Object) holds.
pub trait ObjectKind: Kind {}

/// A kind's name and where it is implemented, as its spec states them.
#[derive(Clone, Copy, Debug)]
#[non_exhaustive]
pub struct KindSpec {
    /// Unique among an app's kinds.
    pub name: &'static str,
    /// The generated Objective-C factory class, looked up by name at run time, so a binary built without the
    /// plugin's Swift (a plain `cargo run` on macOS) falls back instead of failing to link.
    pub apple: Option<&'static CStr>,
    /// The Kotlin class, dotted.
    pub android: Option<&'static str>,
    /// The Rust implementation, on a target that has one.
    pub rust: Option<RustFactory>,
}

impl KindSpec {
    pub const fn new(name: &'static str) -> Self {
        Self {
            name,
            apple: None,
            android: None,
            rust: None,
        }
    }

    pub const fn apple(mut self, class: &'static CStr) -> Self {
        self.apple = Some(class);
        self
    }

    pub const fn android(mut self, class: &'static str) -> Self {
        self.android = Some(class);
        self
    }

    /// `None` on a target the kind has no Rust for.
    pub const fn rust(mut self, factory: Option<RustFactory>) -> Self {
        self.rust = factory;
        self
    }
}

/// What a kind's view is like, as its spec states it.
#[derive(Clone, Copy, Debug)]
#[non_exhaustive]
pub struct ViewSpec {
    pub kind: KindSpec,
    pub input: Input,
    pub layer: Layer,
    /// Its size comes from the OS view, measured once per props and constraint.
    pub intrinsic: bool,
    pub keep: Keep,
    /// The view says when it has drawn; until then the inlay shows its poster.
    pub first_frame: bool,
    /// A prop is an object's handle, so a view given back must not go on holding its props.
    pub holds_objects: bool,
}

impl ViewSpec {
    pub const fn new(kind: KindSpec, input: Input, keep: Keep) -> Self {
        Self {
            kind,
            input,
            layer: Layer::Under,
            intrinsic: false,
            keep,
            first_frame: false,
            holds_objects: false,
        }
    }

    pub const fn over(mut self) -> Self {
        self.layer = Layer::Over;
        self
    }

    pub const fn intrinsic(mut self) -> Self {
        self.intrinsic = true;
        self
    }

    pub const fn first_frame(mut self) -> Self {
        self.first_frame = true;
        self
    }

    pub const fn holds_objects(mut self) -> Self {
        self.holds_objects = true;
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
pub enum Keep {
    /// It goes to the kind's pool at once, for the next row: `warm` views are made ahead on idle frames.
    Pool { warm: usize },
    /// It sleeps with its state (a web page, a map); past `live` views the one out of sight longest is destroyed.
    Asleep { live: usize },
}
