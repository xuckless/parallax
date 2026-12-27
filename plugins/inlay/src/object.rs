//! Objects: OS state that outlives a view (a video player, a web session). A view shows one through a handle prop, so
//! recycling or sleeping the view never stops it.

use std::cell::RefCell;
use std::rc::{Rc, Weak};

use parallax::gpui::{App, Window};

use crate::Error;
use crate::engine::Engine;
use crate::kind::{InlayKind, InlayObjectKind};
use crate::value::{WireReader, WireValue};
use crate::wire::InlayId;

/// A shared OS object without a view. Clones are one object, destroyed with the last of them, the ones inside props
/// included.
pub struct NativeObject<K: InlayObjectKind>(Rc<Inner<K>>);

struct Inner<K: InlayObjectKind> {
    id: InlayId,
    engine: Rc<Engine>,
    /// What the OS object has: what was last sent, then what its events say it changed to.
    props: RefCell<K>,
    listeners: RefCell<Vec<Listener<K>>>,
}

type Listener<K> = Rc<dyn Fn(&NativeObject<K>, &<K as InlayKind>::Event, &mut App)>;

impl<K: InlayObjectKind> NativeObject<K> {
    /// # Errors
    /// [`Error::NotSupportedOnThisTarget`] where the target has no implementation of the kind; the OS's own refusal
    /// otherwise.
    pub fn new(props: K, window: &mut Window, cx: &mut App) -> Result<Self, Error> {
        let engine = Engine::of(cx);
        if !engine.host.supports(&K::KIND_SPEC) {
            return Err(Error::NotSupportedOnThisTarget(K::KIND_SPEC.name));
        }
        let id = engine.next_id();
        engine.host.create(&K::KIND_SPEC, id, 0, window, cx)?;
        engine
            .batch
            .borrow_mut()
            .props(id, u64::MAX, |mask, out| props.write_props(mask, out));
        engine.flush_after(cx);
        let object = Self(Rc::new(Inner {
            id,
            engine,
            props: RefCell::new(props),
            listeners: RefCell::default(),
        }));
        // Weak: the engine keeps the route until the object goes.
        let this = object.downgrade();
        object.0.engine.route(
            id,
            Rc::new(move |index, bytes, cx| {
                let Some(event) = K::read_event(index, &mut WireReader::new(bytes)) else {
                    return log::error!(
                        "inlay: {}: event {index} does not decode",
                        K::KIND_SPEC.name
                    );
                };
                let Some(object) = this.upgrade() else {
                    return;
                };
                // So the next `set_props` compares with what the OS made of it: a player it paused is told to play
                // again.
                object.0.props.borrow_mut().apply_event(&event);
                // Cloned out: a listener may add one.
                let listeners = object.0.listeners.borrow().clone();
                for listener in listeners {
                    listener(&object, &event, cx);
                }
            }),
        );
        Ok(object)
    }

    /// Sends the props that differ from what the OS object has.
    pub fn set_props(&self, props: K, cx: &mut App) {
        let mask = props.changed_props_mask(&self.0.props.borrow());
        if mask != 0 {
            let engine = &self.0.engine;
            engine
                .batch
                .borrow_mut()
                .props(self.0.id, mask, |mask, out| props.write_props(mask, out));
            engine.flush_after(cx);
        }
        // After the batch has the new handles: dropping an old one may queue its destroy.
        let old = self.0.props.replace(props);
        drop(old);
    }

    /// Changes some props and leaves the rest as the OS object has them: a player the OS paused stays paused.
    pub fn update_props(&self, cx: &mut App, change: impl FnOnce(&mut K)) {
        let mut props = self.props();
        change(&mut props);
        self.set_props(props, cx);
    }

    /// What the OS object has: what was last sent, then what its events say it changed to.
    pub fn props(&self) -> K {
        self.0.props.borrow().clone()
    }

    pub fn send_command(&self, command: K::Command, cx: &mut App) {
        let mut arguments = Vec::new();
        let index = K::write_command(&command, &mut arguments);
        let engine = &self.0.engine;
        engine
            .batch
            .borrow_mut()
            .command(self.0.id, index, &arguments);
        engine.flush_after(cx);
    }

    /// Hears every event from now on, for the object's life. `listener` is handed the object: use that one, and capture
    /// none, since a captured clone would keep the object, and its OS object, for good.
    pub fn on_event(&self, listener: impl Fn(&Self, &K::Event, &mut App) + 'static) {
        self.0.listeners.borrow_mut().push(Rc::new(listener));
    }

    /// The same object, without keeping it.
    pub fn downgrade(&self) -> WeakNativeObject<K> {
        WeakNativeObject(Rc::downgrade(&self.0))
    }
}

/// A [`NativeObject`] that does not keep it: gone once the last `NativeObject` clone is.
pub struct WeakNativeObject<K: InlayObjectKind>(Weak<Inner<K>>);

impl<K: InlayObjectKind> WeakNativeObject<K> {
    /// The object, while a `NativeObject` clone still keeps it.
    pub fn upgrade(&self) -> Option<NativeObject<K>> {
        self.0.upgrade().map(NativeObject)
    }
}

impl<K: InlayObjectKind> Clone for WeakNativeObject<K> {
    fn clone(&self) -> Self {
        Self(self.0.clone())
    }
}

impl<K: InlayObjectKind> Clone for NativeObject<K> {
    fn clone(&self) -> Self {
        Self(self.0.clone())
    }
}

/// The same object, whatever its props.
impl<K: InlayObjectKind> PartialEq for NativeObject<K> {
    fn eq(&self, other: &Self) -> bool {
        self.0.id == other.0.id
    }
}

/// Crosses as its id. It never comes back: events name no objects.
impl<K: InlayObjectKind> WireValue for NativeObject<K> {
    fn write_to(&self, out: &mut Vec<u8>) {
        self.0.id.write_to(out);
    }
    fn read_from(_: &mut WireReader) -> Option<Self> {
        None
    }
}

/// Frees the OS object.
impl<K: InlayObjectKind> Drop for Inner<K> {
    fn drop(&mut self) {
        self.engine.destroy_object(self.id);
    }
}
