//! The app's one engine: the pools, the frame's batch, the size cache, and the routes events take back. Apps never
//! see it; `Inlay` and `Object` use it.

use std::any::Any;
use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::rc::{Rc, Weak};
use std::time::Duration;

use parallax::gpui::{
    App, Global, Hsla, NativeView, Pixels, SharedString, Size, Window, WindowId, transparent_black,
};
use parallax::widgets::Appearance;

use crate::Error;
use crate::group::Group;
use crate::host::{Constraint, Host, Message, RustInlay};
use crate::kind::{Keep, Kind, KindSpec};
use crate::life::Sight;
use crate::wire::{Batch, Id, Sent, event};

/// Between two views made ahead, so warming a pool never holds two frames in a row.
const WARM_EVERY: Duration = Duration::from_millis(32);
/// Measured sizes kept before the cache starts over: far past any screen's distinct controls.
const SIZES: usize = 4096;

/// The engine as a GPUI global. Forced by the OS: a Swift or Java callback carries only an id, and one batch serves
/// every window, so no element or entity can own it. Set by the first inlay or object an app makes.
struct Inlays(Rc<Engine>);

impl Global for Inlays {}

pub(crate) struct Engine {
    pub host: Host,
    pub batch: RefCell<Batch>,
    flush: Cell<Flush>,
    /// Batches sent so far: orders what inlays saw, across them.
    clock: Cell<u64>,
    next: Cell<Id>,
    events: async_channel::Sender<Message>,
    /// A handler may hold the last handle of an object, whose drop comes back here: handlers are only ever dropped
    /// once they are out and the table is free.
    routes: RefCell<HashMap<Id, Route>>,
    pools: RefCell<HashMap<(WindowId, &'static str), Vec<OsView>>>,
    /// Kept-alive views on loan, for the cap.
    kept: RefCell<Vec<Kept>>,
    sizes: RefCell<HashMap<Measured, Size<Pixels>>>,
    /// The groups around the element being prepainted, innermost last; empty between frames.
    pub groups: RefCell<Vec<Rc<Group>>>,
}

/// Whether this frame's batch already has a flush coming.
#[derive(Clone, Copy, PartialEq)]
enum Flush {
    Idle,
    Scheduled,
}

/// Where a live view's events go.
struct Route {
    generation: u32,
    hear: Hear,
}

/// Event index and bytes to whoever holds the view.
pub(crate) type Hear = Rc<dyn Fn(u16, &[u8], &mut App)>;

struct Kept {
    kind: &'static str,
    window: WindowId,
    lease: Weak<dyn Evict>,
}

/// An inlay whose sleeping view the cap may take.
pub(crate) trait Evict {
    fn has_view(&self) -> bool;
    /// The engine's clock when it went out of sight; `None` while it is in sight.
    fn unseen_since(&self) -> Option<u64>;
    fn evict(&self);
}

/// A measured size's key: the same props under the same constraint measure once.
#[derive(Clone, PartialEq, Eq, Hash)]
pub struct Measured {
    kind: &'static str,
    props: Vec<u8>,
    width: Option<u32>,
    height: Option<u32>,
    /// The OS sizes a control's text by this, so the same props measure anew when the reader changes it.
    text_scale: u32,
}

/// One OS view, in an inlay or in the pool.
pub(crate) struct OsView {
    pub id: Id,
    pub view: NativeView,
    /// The props it shows, a `K`: the next inlay to hold it sends only what differs.
    pub shows: Option<Box<dyn Any>>,
    pub sight: Sight,
    pub label: Option<SharedString>,
    /// What it paints behind itself; transparent in a new view.
    pub background: Hsla,
    /// The app theme's light or dark, last told; `None` follows the OS.
    pub appearance: Option<Appearance>,
}

impl Engine {
    pub fn of(cx: &mut App) -> Rc<Self> {
        if let Some(Inlays(engine)) = cx.try_global() {
            return engine.clone();
        }
        let (events, heard) = async_channel::unbounded();
        let engine = Rc::new(Self {
            host: Host::new(events.clone()),
            batch: RefCell::default(),
            flush: Cell::new(Flush::Idle),
            clock: Cell::new(0),
            next: Cell::new(1),
            events,
            routes: RefCell::default(),
            pools: RefCell::default(),
            kept: RefCell::default(),
            sizes: RefCell::default(),
            groups: RefCell::default(),
        });
        cx.set_global(Inlays(engine.clone()));
        // Sizes depend on it (`Measured::text_scale`), and nothing else may ask for a frame.
        cx.on_text_scale_factor_change(|cx| cx.refresh_windows())
            .detach();
        let this = engine.clone();
        cx.spawn(async move |cx| {
            while let Ok(message) = heard.recv().await {
                cx.update(|cx| this.hear(message, cx));
            }
        })
        .detach();
        let this = engine.clone();
        cx.on_window_closed(move |cx, closed| {
            let this = this.clone();
            // The window's elements are dropped after this observer, and their inlays give their views back then.
            cx.defer(move |_| {
                let gone: Vec<OsView> = this
                    .pools
                    .borrow_mut()
                    .extract_if(|(window, _), _| *window == closed)
                    .flat_map(|(_, views)| views)
                    .collect();
                for view in gone {
                    this.destroy(view);
                }
            });
        })
        .detach();
        engine
    }

    fn hear(&self, message: Message, cx: &mut App) {
        match message {
            Message::Flush => self.send(),
            Message::Event(Sent {
                id,
                generation,
                index,
                bytes,
            }) => {
                if index == event::LOST {
                    self.forget_pooled(id);
                }
                // Cloned out, so a handler may mount, drop or re-render inlays.
                let hear = self
                    .routes
                    .borrow()
                    .get(&id)
                    .filter(|route| route.generation == generation)
                    .map(|route| route.hear.clone());
                if let Some(hear) = hear {
                    hear(index, &bytes, cx);
                }
            }
        }
    }

    /// The batch crosses when this frame's update ends, still in the frame's turn of the OS's run loop.
    pub fn flush_after(self: &Rc<Self>, cx: &mut App) {
        if self.flush.replace(Flush::Scheduled) == Flush::Scheduled {
            return;
        }
        let this = self.clone();
        cx.defer(move |_| this.send());
    }

    /// For a drop, which has no `App` to defer on.
    pub fn flush_soon(&self) {
        self.events.try_send(Message::Flush).ok();
    }

    fn send(&self) {
        self.flush.set(Flush::Idle);
        self.clock.set(self.clock.get() + 1);
        let batch = self.batch.borrow_mut().take();
        if let Some(batch) = batch {
            self.host.apply(&batch);
        }
    }

    pub fn clock(&self) -> u64 {
        self.clock.get()
    }

    pub fn next_id(&self) -> Id {
        self.next.replace(self.next.get() + 1)
    }

    /// A view for `spec` and the generation it now has: the pool's, or a new one.
    pub fn lend(
        self: &Rc<Self>,
        spec: &'static KindSpec,
        window: &mut Window,
        cx: &mut App,
    ) -> Result<OsView, Error> {
        let key = (window.window_handle().window_id(), spec.name);
        let pooled = self.pools.borrow_mut().get_mut(&key).and_then(Vec::pop);
        match pooled {
            Some(view) => Ok(view),
            None => self.make(spec, window, cx),
        }
    }

    fn make(
        &self,
        spec: &'static KindSpec,
        window: &mut Window,
        cx: &mut App,
    ) -> Result<OsView, Error> {
        let id = self.next_id();
        let pointer = self
            .host
            .create(spec, id, 0, window, cx)?
            .ok_or(Error::NoView(spec.name))?;
        // SAFETY: the host just made the view, parentless and of the target's kind, and keeps it until this id's
        // destroy op, which is sent after the handle is dropped.
        let attached = unsafe { NativeView::new(pointer, window, cx) };
        let view = attached.map_err(|error| {
            self.batch.borrow_mut().destroy(id);
            self.flush_soon();
            Error::Attach(format!("{error:#}"))
        })?;
        if let Some(rust) = self.inlay(id) {
            rust.attached(&view);
            let rust = Rc::downgrade(&rust);
            view.set_can_scroll_towards(move |towards| {
                rust.upgrade()
                    .is_some_and(|rust| rust.can_scroll_towards(towards))
            });
        }
        Ok(OsView {
            id,
            view,
            shows: None,
            sight: Sight::Far,
            label: None,
            background: transparent_black(),
            appearance: None,
        })
    }

    /// Routes `view`'s events to `hear` from here on; events of its earlier lives are dropped.
    pub fn route(&self, id: Id, hear: Hear) {
        let past = self.routes.borrow_mut().remove(&id);
        let generation = match &past {
            Some(past) => {
                let next = past.generation + 1;
                self.batch.borrow_mut().renew(id, next);
                next
            }
            None => 0,
        };
        self.routes
            .borrow_mut()
            .insert(id, Route { generation, hear });
    }

    /// The same inlay's handlers, as its element was rendered this frame.
    pub fn rehear(&self, id: Id, hear: Hear) {
        let past = self
            .routes
            .borrow_mut()
            .get_mut(&id)
            .map(|route| std::mem::replace(&mut route.hear, hear));
        drop(past);
    }

    /// The Rust implementation behind `id`, where kinds are Rust.
    pub fn inlay(&self, id: Id) -> Option<Rc<dyn RustInlay>> {
        cfg_select! {
            any(target_os = "macos", target_os = "ios", target_os = "android") => {
                let _ = id;
                None
            }
            _ => self.host.inlay(id),
        }
    }

    /// An inlay gives its view back: to the pool, or (kept kinds, whose state is theirs alone) to be destroyed.
    pub fn take_back(&self, spec: &KindSpec, window: WindowId, mut view: OsView) {
        match spec.keep {
            Keep::Pool { .. } => {
                // The route stays for its generation, its holder does not.
                self.rehear(view.id, Rc::new(|_, _, _| {}));
                view.sight = Sight::Far;
                self.batch.borrow_mut().sight(view.id, Sight::Far);
                // They may hold the last handle of an object (a player), which must not live on in a pool.
                drop(view.shows.take());
                self.pools
                    .borrow_mut()
                    .entry((window, spec.name))
                    .or_default()
                    .push(view);
            }
            Keep::Asleep { .. } => self.destroy(view),
        }
        self.flush_soon();
    }

    /// A view waiting in its pool was lost: no inlay may get it.
    fn forget_pooled(&self, id: Id) {
        let lost: Vec<OsView> = self
            .pools
            .borrow_mut()
            .values_mut()
            .flat_map(|pool| pool.extract_if(.., |view| view.id == id))
            .collect();
        for view in lost {
            self.destroy(view);
        }
    }

    pub fn destroy(&self, view: OsView) {
        let id = view.id;
        if let Some(inlay) = self.inlay(id) {
            inlay.leave();
        }
        let route = self.routes.borrow_mut().remove(&id);
        drop((view, route));
        self.batch.borrow_mut().destroy(id);
        self.flush_soon();
    }

    /// An object (no view) goes.
    pub fn destroy_object(&self, id: Id) {
        let route = self.routes.borrow_mut().remove(&id);
        drop(route);
        self.batch.borrow_mut().destroy(id);
        self.flush_soon();
    }

    /// Makes `spec`'s pool up to its `warm` views, one per [`WARM_EVERY`], starting after this frame.
    pub fn warm(self: &Rc<Self>, spec: &'static KindSpec, window: &mut Window, cx: &mut App) {
        let Keep::Pool { warm } = spec.keep else {
            return;
        };
        let key = (window.window_handle().window_id(), spec.name);
        // Present from the first call on, so each kind warms once per window.
        if warm == 0 || self.pools.borrow().contains_key(&key) || !self.host.supports(spec) {
            return;
        }
        self.pools.borrow_mut().insert(key, Vec::new());
        let this = self.clone();
        window
            .spawn(cx, async move |cx| {
                for _ in 0..warm {
                    cx.background_executor().timer(WARM_EVERY).await;
                    let made = cx.update(|window, cx| this.make(spec, window, cx));
                    // The window closed, or the OS refused (the inlay that needs one says why).
                    let Ok(Ok(view)) = made else {
                        return;
                    };
                    match this.pools.borrow_mut().get_mut(&key) {
                        Some(pool) => pool.push(view),
                        None => return this.destroy(view),
                    }
                }
            })
            .detach();
    }

    /// A kept-alive view was mounted: past the kind's cap, the one out of sight longest goes.
    pub fn keep(&self, spec: &KindSpec, window: WindowId, lease: Weak<dyn Evict>) {
        let Keep::Asleep { live } = spec.keep else {
            return;
        };
        let mut kept = self.kept.borrow_mut();
        // Its own entry from an earlier mount too.
        kept.retain(|kept| kept.lease.strong_count() > 0 && !kept.lease.ptr_eq(&lease));
        kept.push(Kept {
            kind: spec.name,
            window,
            lease,
        });
        drop(kept);
        let views = self.kept_views(spec, window);
        let over = views.len().saturating_sub(live);
        let mut asleep: Vec<(u64, Rc<dyn Evict>)> = views
            .into_iter()
            .filter_map(|lease| Some((lease.unseen_since()?, lease)))
            .collect();
        asleep.sort_by_key(|(since, _)| *since);
        for (_, lease) in asleep.into_iter().take(over) {
            lease.evict();
        }
    }

    /// Whether one more view of `spec` takes none from another inlay.
    pub fn has_room(&self, spec: &KindSpec, window: WindowId) -> bool {
        match spec.keep {
            Keep::Pool { .. } => true,
            Keep::Asleep { live } => self.kept_views(spec, window).len() < live,
        }
    }

    /// The window's inlays of `spec` that hold a view.
    fn kept_views(&self, spec: &KindSpec, window: WindowId) -> Vec<Rc<dyn Evict>> {
        self.kept
            .borrow()
            .iter()
            .filter(|kept| kept.kind == spec.name && kept.window == window)
            .filter_map(|kept| kept.lease.upgrade())
            .filter(|lease| lease.has_view())
            .collect()
    }

    /// The size the OS gives a `K` with these props, measured once per constraint; the key is for [`Self::resized`].
    pub fn measure<K: Kind>(
        &self,
        props: &K,
        constraint: Constraint,
        window: &mut Window,
        cx: &App,
    ) -> Option<(Size<Pixels>, Measured)> {
        let mut bytes = Vec::new();
        props.put(u64::MAX, &mut bytes);
        let bits = |length: Option<Pixels>| length.map(|length| length.as_f32().to_bits());
        let key = Measured {
            kind: K::SPEC.name,
            props: bytes,
            width: bits(constraint.width),
            height: bits(constraint.height),
            text_scale: cx.text_scale_factor().to_bits(),
        };
        if let Some(size) = self.sizes.borrow().get(&key) {
            return Some((*size, key));
        }
        let size = self
            .host
            .measure(&K::SPEC, &key.props, constraint, window)?;
        let mut sizes = self.sizes.borrow_mut();
        if sizes.len() >= SIZES {
            sizes.clear();
        }
        sizes.insert(key.clone(), size);
        Some((size, key))
    }

    /// A live view resized itself: what its props measure from now on. False when that changes nothing.
    pub fn resized(&self, key: Measured, size: Size<Pixels>) -> bool {
        self.sizes.borrow_mut().insert(key, size) != Some(size)
    }
}
