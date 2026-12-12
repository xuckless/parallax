//! The kinds on the web. Stubs until their lane lands.

use std::rc::Rc;

use parallax::gpui::{App, Window};
use parallax_inlay::{Emitter, Error, RustInlay};

pub fn camera(_: Emitter, _: &mut Window, _: &mut App) -> Result<Rc<dyn RustInlay>, Error> {
    Err(Error::Unsupported("camera"))
}

pub fn camera_preview(_: Emitter, _: &mut Window, _: &mut App) -> Result<Rc<dyn RustInlay>, Error> {
    Err(Error::Unsupported("camera_preview"))
}
