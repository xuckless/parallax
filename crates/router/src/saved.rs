//! The pages as text, the same on every target: what the OS, the browser's history or a file keeps between two runs.
//! Reading it back trusts nothing: anyone with the device can have written it.

use std::{cell::RefCell, rc::Rc};

use gpui::App;
use serde::{Deserialize, Serialize, de::DeserializeOwned};
use serde_json::Value;

use crate::Error;

/// The most that is saved, all pages together. Android ends an app whose saved state, with everything else in the
/// same call, passes about a megabyte; browsers cap an entry's state near it.
pub const MAX_SAVED_BYTES: usize = 64 * 1024;

/// The format's version: raise it when [`SavedPages`] changes.
const FORMAT: u32 = 1;

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct SavedPages {
    format: u32,
    /// The app's version: another one's pages and states may mean something else.
    app: String,
    pages: Vec<SavedPage>,
}

/// One page of the stack, bottom first.
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct SavedPage {
    pub(crate) path: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) state: Option<Value>,
}

pub(crate) fn encode(app: &str, pages: Vec<SavedPage>) -> Result<String, Error> {
    let text = serde_json::to_string(&SavedPages {
        format: FORMAT,
        app: app.to_owned(),
        pages,
    })?;
    within_limit(text.len())?;
    Ok(text)
}

/// The pages `app`'s version saved as `text`: at least one.
pub(crate) fn decode(app: &str, text: &str) -> Result<Vec<SavedPage>, Error> {
    within_limit(text.len())?;
    let saved: SavedPages = serde_json::from_str(text)?;
    if saved.format != FORMAT || saved.app != app || saved.pages.is_empty() {
        return Err(Error::SavedByOtherVersion(saved.app));
    }
    Ok(saved.pages)
}

fn within_limit(bytes: usize) -> Result<(), Error> {
    match bytes <= MAX_SAVED_BYTES {
        true => Ok(()),
        false => Err(Error::SavedStateTooLarge {
            bytes,
            limit: MAX_SAVED_BYTES,
        }),
    }
}

/// A page's own small state (a scroll place, a draft), which it gets back with its address when the app is restored or
/// the page is reloaded. Keep the handle in the page's view.
///
/// It is stored as plain text on the device and in the browser's history: never put a password, a token or anything
/// else secret in it.
#[derive(Clone)]
pub struct PageState {
    value: Rc<RefCell<Option<Value>>>,
    /// Tells the router there is something new to save.
    changed: Rc<dyn Fn(&mut App)>,
}

impl PageState {
    pub(crate) fn new(value: Option<Value>, changed: Rc<dyn Fn(&mut App)>) -> Self {
        Self {
            value: Rc::new(RefCell::new(value)),
            changed,
        }
    }

    pub(crate) fn value(&self) -> Option<Value> {
        self.value.borrow().clone()
    }

    /// What the page last saved, if it was restored and that still reads as a `T`. Check it as you would a link's
    /// values: it may be old, or not what the app wrote.
    pub fn load<T: DeserializeOwned>(&self) -> Option<T> {
        let value = self.value()?;
        T::deserialize(value)
            .map_err(|error| log::warn!("a page's saved state is dropped: {error}"))
            .ok()
    }

    /// Saves `state` in place of the last. Cheap enough to call on every change: it reaches the OS a moment later, and
    /// at once when the app leaves the screen. Fails when it is over [`MAX_SAVED_BYTES`] or does not serialize.
    pub fn save<T: Serialize>(&self, state: &T, cx: &mut App) -> Result<(), Error> {
        let value = serde_json::to_value(state)?;
        within_limit(value.to_string().len())?;
        *self.value.borrow_mut() = Some(value);
        (self.changed)(cx);
        Ok(())
    }
}
