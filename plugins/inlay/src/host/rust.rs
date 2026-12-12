//! Windows, Linux and the web: the kinds are Rust ([`InlayImplementedInRust`]), so the batch is decoded here.

use std::cell::RefCell;
use std::collections::HashMap;
use std::ffi::c_void;
use std::ptr::NonNull;
use std::rc::Rc;

use parallax::gpui::{App, Pixels, Size, Window};

use crate::Error;
use crate::host::{InlayEventSender, InlayImplementedInRust, LiveInlays, Message, SizeLimits};
use crate::kind::InlayKindSpec;
use crate::life::ScreenProximity;
use crate::value::{WireReader, WireValue};
use crate::wire::InlayId;

pub(crate) struct Host {
    events: async_channel::Sender<Message>,
    live_inlays: RefCell<LiveInlays>,
    event_senders: RefCell<HashMap<InlayId, InlayEventSender>>,
}

impl Host {
    pub fn new(events: async_channel::Sender<Message>) -> Self {
        Self {
            events,
            live_inlays: RefCell::default(),
            event_senders: RefCell::default(),
        }
    }

    pub fn supports(&self, spec: &InlayKindSpec) -> bool {
        spec.rust_constructor.is_some()
    }

    pub fn create(
        &self,
        spec: &InlayKindSpec,
        id: InlayId,
        generation: u32,
        window: &mut Window,
        cx: &mut App,
    ) -> Result<Option<NonNull<c_void>>, Error> {
        let make = spec
            .rust_constructor
            .ok_or(Error::NotSupportedOnThisTarget(spec.name))?;
        let event_sender = InlayEventSender::new(id, self.events.clone());
        event_sender.set_generation(generation);
        let made = make(event_sender.clone(), window, cx)?;
        let view = made.native_view_pointer();
        self.event_senders.borrow_mut().insert(id, event_sender);
        self.live_inlays.borrow_mut().0.insert(id, made);
        Ok(view)
    }

    pub fn apply(&self, batch: &[u8]) {
        let mut from = WireReader::new(batch);
        while !from.is_empty() {
            if self.op(&mut from).is_none() {
                // A kind that reads other bytes than it was sent: nothing after it can be trusted.
                log::error!("inlay: a batch that does not decode; its remaining changes are lost");
                return;
            }
        }
    }

    fn op(&self, from: &mut WireReader) -> Option<()> {
        let (code, id) = (u8::read_from(from)?, InlayId::read_from(from)?);
        if code == 5 {
            self.event_senders.borrow_mut().remove(&id);
            // Dropped after the borrow ends: its own drop may look at its live_inlays.
            let gone = self.live_inlays.borrow_mut().0.remove(&id);
            drop(gone);
            return Some(());
        }
        let live_inlays = self.live_inlays.borrow();
        let inlay = live_inlays.0.get(&id)?;
        match code {
            1 => inlay.apply_props(u64::read_from(from)?, from, &live_inlays)?,
            2 => inlay.screen_proximity_changed(match u8::read_from(from)? {
                0 => ScreenProximity::Far,
                1 => ScreenProximity::Near,
                _ => ScreenProximity::Visible,
            }),
            3 => inlay.run_command(u16::read_from(from)?, from, &live_inlays)?,
            4 => {
                let generation = u32::read_from(from)?;
                if let Some(event_sender) = self.event_senders.borrow().get(&id) {
                    event_sender.set_generation(generation);
                }
                inlay.reset_for_next_inlay();
            }
            // The Rust kinds (pages, videos, maps) fill their place: the window's colour is enough for them.
            6 => drop(u32::read_from(from)?),
            // Nor do they draw anything of the OS's look.
            7 => drop(u8::read_from(from)?),
            _ => return None,
        }
        Some(())
    }

    /// No Rust kind has an intrinsic size: its element's style sizes it.
    pub fn measure(
        &self,
        _: &InlayKindSpec,
        _: &[u8],
        _: SizeLimits,
        _: &mut Window,
    ) -> Option<Size<Pixels>> {
        None
    }

    pub fn raw(&self, id: InlayId) -> Option<NonNull<c_void>> {
        self.inlay(id)?.native_view_pointer()
    }

    pub fn inlay(&self, id: InlayId) -> Option<Rc<dyn InlayImplementedInRust>> {
        self.live_inlays.borrow().0.get(&id).cloned()
    }
}
