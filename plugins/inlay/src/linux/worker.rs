//! A kind's own thread.

use std::cell::RefCell;
use std::rc::Rc;
use std::sync::Arc;
use std::sync::mpsc::{self, Receiver, Sender};
use std::thread::JoinHandle;

use parallax::gpui::{App, Subscription};

/// What may block (opening a file, decoding, a pipeline's state) done off the main thread, one order at a time.
/// Dropped, its inbox closes and the thread ends by itself; at quit the app waits for it.
pub struct Worker<T> {
    running: Rc<RefCell<Option<Running<T>>>>,
    _quit: Subscription,
}

struct Running<T> {
    /// The only strong one, so that dropping it closes the inbox.
    inbox: Arc<Sender<T>>,
    thread: JoinHandle<()>,
}

impl<T: Send + 'static> Worker<T> {
    pub fn new(
        name: &str,
        cx: &App,
        run: impl FnOnce(Receiver<T>) + Send + 'static,
    ) -> Result<Self, String> {
        let (inbox, orders) = mpsc::channel();
        let thread = std::thread::Builder::new()
            .name(name.into())
            .spawn(move || run(orders))
            .map_err(|error| format!("its thread: {error}"))?;
        let running = Rc::new(RefCell::new(Some(Running {
            inbox: Arc::new(inbox),
            thread,
        })));
        let closing = running.clone();
        let quit = cx.on_app_quit(move |_| {
            let ended = closing.borrow_mut().take();
            if let Some(Running { inbox, thread }) = ended {
                drop(inbox);
                if thread.join().is_err() {
                    log::error!("inlay: a thread panicked");
                }
            }
            async {}
        });
        Ok(Self {
            running,
            _quit: quit,
        })
    }

    pub fn send(&self, order: T) {
        if let Some(running) = &*self.running.borrow() {
            // Closed: the thread ended by itself and has said why.
            running.inbox.send(order).ok();
        }
    }

    /// Orders from other threads, which must not keep the inbox open: upgrade it for each.
    pub fn inbox(&self) -> std::sync::Weak<Sender<T>> {
        let running = self.running.borrow();
        running
            .as_ref()
            .map(|running| Arc::downgrade(&running.inbox))
            .unwrap_or_default()
    }
}
