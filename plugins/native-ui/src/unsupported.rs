//! The native arm of an item a target has no OS UI for ([`native`](crate::native) lists which): ROUTES never sends
//! an item here (its row is `Fallback` or `Unsupported`), so each answers `Unavailable` should a row and this list
//! ever disagree.

// Each target uses the stubs for the items it has no OS UI for (macOS and iOS none).
#![allow(dead_code)]
#![cfg_attr(any(target_os = "macos", target_os = "ios"), allow(unused_imports))]

use parallax::gpui::{AnyElement, App, Pixels, Point, Window};

use crate::pending::Token;
use crate::{ActionSheet, ColourPick, DatePick, Error, NativeContextMenu, NativeMenuItem, Share};

fn unavailable(item: &str) -> Result<(), Error> {
    Err(Error::Unavailable {
        reason: format!("no native {item} on this target"),
    })
}

pub(crate) fn action_sheet(
    _: Token,
    _: &mut Window,
    _: &mut App,
    _: ActionSheet,
) -> Result<(), Error> {
    unavailable("action sheet")
}

pub(crate) fn popup_menu(
    _: Token,
    _: &mut Window,
    _: &mut App,
    _: (Point<Pixels>, Vec<NativeMenuItem>),
) -> Result<(), Error> {
    unavailable("popup menu")
}

pub(crate) fn pick_date(_: Token, _: &mut Window, _: &mut App, _: DatePick) -> Result<(), Error> {
    unavailable("date picker")
}

pub(crate) fn share(_: Token, _: &mut Window, _: &mut App, _: Share) -> Result<(), Error> {
    unavailable("share sheet")
}

pub(crate) fn pick_colour(
    _: Token,
    _: &mut Window,
    _: &mut App,
    _: ColourPick,
) -> Result<(), Error> {
    unavailable("colour picker")
}

/// No context menu: the element as it is.
pub(crate) fn context_menu(menu: NativeContextMenu) -> AnyElement {
    menu.child
}
