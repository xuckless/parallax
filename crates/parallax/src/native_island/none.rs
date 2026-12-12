//! Targets without a host view: nothing makes an island, so nothing here runs.

use std::rc::Rc;

use gpui::{AnyWindowHandle, App};

use super::{Host, State, Tell};

pub(super) enum Place {}

impl Place {
    pub(super) fn tell(&self, _: Tell) {
        match *self {}
    }
}

pub(super) fn mount(_: &Host, _: &Rc<State>, _: i32) {}

pub(super) fn opened(_: &Rc<State>, _: AnyWindowHandle, _: &mut App) {}

pub(super) fn show(_: &Host, _: &Rc<State>) {}

pub(super) fn unmount(_: &Host, _: &Rc<State>) {}
