//! The kinds on the web. Stubs until their lane lands.

use std::rc::Rc;

use parallax::gpui::{App, Window};
use parallax_inlay::{Emitter, Error, RustInlay};

pub fn player(_: Emitter, _: &mut Window, _: &mut App) -> Result<Rc<dyn RustInlay>, Error> {
    Err(Error::Unsupported("player"))
}

pub fn video(_: Emitter, _: &mut Window, _: &mut App) -> Result<Rc<dyn RustInlay>, Error> {
    Err(Error::Unsupported("video"))
}

pub fn video_controls(_: Emitter, _: &mut Window, _: &mut App) -> Result<Rc<dyn RustInlay>, Error> {
    Err(Error::Unsupported("video_controls"))
}
