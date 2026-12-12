//! The host's view in the tests: it writes down what it is told. Windows open and close on a later turn, as on iOS
//! (native_island/apple.rs).

use std::{cell::RefCell, rc::Rc};

use gpui::{AnyWindowHandle, App};

use super::{Host, State, Tell, close};

#[derive(Clone, Default)]
pub(super) struct Place(pub Rc<RefCell<Vec<String>>>);

impl Place {
    pub(super) fn tell(&self, tell: Tell) {
        self.0.borrow_mut().push(match tell {
            Tell::Waiting => "waiting".into(),
            Tell::Live => "live".into(),
            Tell::Failed(why) => format!("failed {why}"),
            Tell::Message { name, json } => format!("{name} {json}"),
        });
    }
}

pub(super) fn mount(host: &Host, island: &Rc<State>, mount: i32) {
    let island = island.clone();
    host.later(move |cx| {
        if let Some(host) = island.host.upgrade() {
            host.open(&island, mount, cx);
        }
    });
}

pub(super) fn opened(_: &Rc<State>, _: AnyWindowHandle, _: &mut App) {}

pub(super) fn show(_: &Host, _: &Rc<State>) {}

pub(super) fn unmount(host: &Host, island: &Rc<State>) {
    if let Some(window) = island.window.take() {
        host.later(move |cx| close(window, cx));
    }
}
