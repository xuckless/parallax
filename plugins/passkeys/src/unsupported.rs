//! Linux (and anything else): no system passkey API is settled there yet (docs/passkeys.md).

use std::future::Ready;

use parallax::gpui::Window;

use crate::{Error, Sheet};

pub(crate) fn sheet_is_supported() -> bool {
    false
}

pub(crate) fn show_sheet(
    sheet: Sheet,
    _options_json: &str,
    _window: &Window,
) -> Result<Ready<Result<String, Error>>, Error> {
    match sheet {
        Sheet::CreatePasskey | Sheet::SignIn => Err(Error::NotSupportedOnThisTarget),
    }
}
