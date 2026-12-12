//! Objects: OS state that outlives a view (a video player, a web session). A view shows one through a handle prop, so
//! recycling or sleeping the view never stops it.

use std::cell::RefCell;
use std::rc::Rc;

use parallax::gpui::{App, Window};

use crate::Error;
use crate::engine::Engine;
use crate::kind::{Kind, ObjectKind};
use crate::value::{Reader, Value};
use crate::wire::Id;

/// A shared OS object. Clones are one object, destroyed with the last of them, the ones inside props included.
pub struct Object<K: ObjectKind>(Rc<Inner<K>>);

struct Inner<K: ObjectKind> {
    id: Id,
    engine: Rc<Engine>,
    /// What the OS object has: what was last sent, then what its events say it changed to.
    props: Rc<RefCell<K>>,
    heard: Listeners<K>,
}

type Listeners<K> = Rc<RefCell<Vec<Rc<dyn Fn(&<K as Kind>::Event, &mut App)>>>>;

impl<K: ObjectKind> Object<K> {
    /// # Errors
    /// [`Error::Unsupported`] where the target has no implementation of the kind; the OS's own refusal otherwise.
    pub fn new(props: K, window: &mut Window, cx: &mut App) -> Result<Self, Error> {
        let engine = Engine::of(cx);
        if !engine.host.supports(&K::SPEC) {
            return Err(Error::Unsupported(K::SPEC.name));
        }
        let id = engine.next_id();
        engine.host.create(&K::SPEC, id, 0, window, cx)?;
        let heard: Listeners<K> = Rc::default();
        let listeners = heard.clone();
        engine
            .batch
            .borrow_mut()
            .props(id, u64::MAX, |mask, out| props.put(mask, out));
        let props = Rc::new(RefCell::new(props));
        // Weak: props may hold handles of other objects, which must go with this one and not with its route.
        let has = Rc::downgrade(&props);
        engine.route(
            id,
            Rc::new(move |index, bytes, cx| {
                let Some(event) = K::event(index, &mut Reader::new(bytes)) else {
                    return log::error!("inlay: {}: event {index} does not decode", K::SPEC.name);
                };
                // So the next `set` compares with what the OS made of it: a player it paused is told to play again.
                if let Some(has) = has.upgrade() {
                    has.borrow_mut().absorb(&event);
                }
                // Cloned out: a listener may add one, or drop the object.
                let listeners = listeners.borrow().clone();
                for listener in listeners {
                    listener(&event, cx);
                }
            }),
        );
        engine.flush_after(cx);
        Ok(Self(Rc::new(Inner {
            id,
            engine,
            props,
            heard,
        })))
    }

    /// Sends the props that differ from what the OS object has.
    pub fn set(&self, props: K, cx: &mut App) {
        let mask = props.changed(&self.0.props.borrow());
        if mask != 0 {
            let engine = &self.0.engine;
            engine
                .batch
                .borrow_mut()
                .props(self.0.id, mask, |mask, out| props.put(mask, out));
            engine.flush_after(cx);
        }
        // After the batch has the new handles: dropping an old one may queue its destroy.
        let old = self.0.props.replace(props);
        drop(old);
    }

    /// Changes some props and leaves the rest as the OS object has them: a player the OS paused stays paused.
    pub fn update(&self, cx: &mut App, change: impl FnOnce(&mut K)) {
        let mut props = self.props();
        change(&mut props);
        self.set(props, cx);
    }

    /// What the OS object has: what was last sent, then what its events say it changed to.
    pub fn props(&self) -> K {
        self.0.props.borrow().clone()
    }

    pub fn send(&self, command: K::Command, cx: &mut App) {
        let mut arguments = Vec::new();
        let index = K::command(&command, &mut arguments);
        let engine = &self.0.engine;
        engine
            .batch
            .borrow_mut()
            .command(self.0.id, index, &arguments);
        engine.flush_after(cx);
    }

    /// Hears every event from now on, for the object's life.
    pub fn on_event(&self, listener: impl Fn(&K::Event, &mut App) + 'static) {
        self.0.heard.borrow_mut().push(Rc::new(listener));
    }
}

impl<K: ObjectKind> Clone for Object<K> {
    fn clone(&self) -> Self {
        Self(self.0.clone())
    }
}

/// The same object, whatever its props.
impl<K: ObjectKind> PartialEq for Object<K> {
    fn eq(&self, other: &Self) -> bool {
        self.0.id == other.0.id
    }
}

/// Crosses as its id. It never comes back: events name no objects.
impl<K: ObjectKind> Value for Object<K> {
    fn put(&self, out: &mut Vec<u8>) {
        self.0.id.put(out);
    }
    fn take(_: &mut Reader) -> Option<Self> {
        None
    }
}

/// Frees the OS object.
impl<K: ObjectKind> Drop for Inner<K> {
    fn drop(&mut self) {
        self.engine.destroy_object(self.id);
    }
}
