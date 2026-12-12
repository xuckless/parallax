//! Windows, Linux and the web: the kinds are Rust ([`RustInlay`]), so the batch is decoded here.

use std::cell::RefCell;
use std::collections::HashMap;
use std::ffi::c_void;
use std::ptr::NonNull;
use std::rc::Rc;

use parallax::gpui::{App, Pixels, Size, Window};

use crate::Error;
use crate::host::{Constraint, Emitter, Message, Peers, RustInlay};
use crate::kind::KindSpec;
use crate::life::Sight;
use crate::value::{Reader, Value};
use crate::wire::Id;

pub(crate) struct Host {
    events: async_channel::Sender<Message>,
    peers: RefCell<Peers>,
    emitters: RefCell<HashMap<Id, Emitter>>,
}

impl Host {
    pub fn new(events: async_channel::Sender<Message>) -> Self {
        Self {
            events,
            peers: RefCell::default(),
            emitters: RefCell::default(),
        }
    }

    pub fn supports(&self, spec: &KindSpec) -> bool {
        spec.rust.is_some()
    }

    pub fn create(
        &self,
        spec: &KindSpec,
        id: Id,
        generation: u32,
        window: &mut Window,
        cx: &mut App,
    ) -> Result<Option<NonNull<c_void>>, Error> {
        let make = spec.rust.ok_or(Error::Unsupported(spec.name))?;
        let emitter = Emitter::new(id, self.events.clone());
        emitter.renew(generation);
        let made = make(emitter.clone(), window, cx)?;
        let view = made.view();
        self.emitters.borrow_mut().insert(id, emitter);
        self.peers.borrow_mut().0.insert(id, made);
        Ok(view)
    }

    pub fn apply(&self, batch: &[u8]) {
        let mut from = Reader::new(batch);
        while !from.is_empty() {
            if self.op(&mut from).is_none() {
                // A kind that reads other bytes than it was sent: nothing after it can be trusted.
                log::error!("inlay: a batch that does not decode; its remaining changes are lost");
                return;
            }
        }
    }

    fn op(&self, from: &mut Reader) -> Option<()> {
        let (code, id) = (u8::take(from)?, Id::take(from)?);
        if code == 5 {
            self.emitters.borrow_mut().remove(&id);
            // Dropped after the borrow ends: its own drop may look at its peers.
            let gone = self.peers.borrow_mut().0.remove(&id);
            drop(gone);
            return Some(());
        }
        let peers = self.peers.borrow();
        let inlay = peers.0.get(&id)?;
        match code {
            1 => inlay.apply(u64::take(from)?, from, &peers)?,
            2 => inlay.sight(match u8::take(from)? {
                0 => Sight::Far,
                1 => Sight::Near,
                _ => Sight::Visible,
            }),
            3 => inlay.command(u16::take(from)?, from, &peers)?,
            4 => {
                let generation = u32::take(from)?;
                if let Some(emitter) = self.emitters.borrow().get(&id) {
                    emitter.renew(generation);
                }
                inlay.renew();
            }
            // The Rust kinds (pages, videos, maps) fill their place: the window's colour is enough for them.
            6 => drop(u32::take(from)?),
            // Nor do they draw anything of the OS's look.
            7 => drop(u8::take(from)?),
            _ => return None,
        }
        Some(())
    }

    /// No Rust kind has an intrinsic size: its element's style sizes it.
    pub fn measure(
        &self,
        _: &KindSpec,
        _: &[u8],
        _: Constraint,
        _: &mut Window,
    ) -> Option<Size<Pixels>> {
        None
    }

    pub fn raw(&self, id: Id) -> Option<NonNull<c_void>> {
        self.inlay(id)?.view()
    }

    pub fn inlay(&self, id: Id) -> Option<Rc<dyn RustInlay>> {
        self.peers.borrow().0.get(&id).cloned()
    }
}
