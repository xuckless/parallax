//! Windows and Linux (and the BSDs): no question to ask. Windows' privacy setting shows as a refused opening.

use parallax::gpui::{App, Task};
use parallax_permissions::PermissionAnswer;

use crate::Error;

/// Nothing to set up around a recording.
pub(crate) struct Session;

pub(crate) fn session() -> Result<Session, Error> {
    Ok(Session)
}

#[cfg(windows)]
pub(crate) fn permission(_ask: bool, cx: &mut App) -> Task<Result<PermissionAnswer, Error>> {
    use parallax::gpui::AppContext;

    cx.background_spawn(async {
        Ok(match crate::native::probe() {
            Err(Error::NotAllowed(answer)) => answer,
            // No microphone, or a busy one, is not a refusal: starting says so.
            _ => PermissionAnswer::Allowed,
        })
    })
}

#[cfg(not(windows))]
pub(crate) fn permission(_ask: bool, _cx: &mut App) -> Task<Result<PermissionAnswer, Error>> {
    Task::ready(Ok(PermissionAnswer::Allowed))
}
