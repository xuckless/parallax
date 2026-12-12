//! The kinds on Windows. Stubs until their lane lands.

use std::rc::Rc;

use parallax::gpui::{App, Window};
use parallax_inlay::{Emitter, Error, RustInlay};

pub fn map_view(_: Emitter, _: &mut Window, _: &mut App) -> Result<Rc<dyn RustInlay>, Error> {
    Err(Error::Unsupported("map_view"))
}
