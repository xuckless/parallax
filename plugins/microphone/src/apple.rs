//! iPhone and Mac: the Swift file in `apple/`, C functions linked by cargo-parallax.

use std::ffi::{CStr, c_char, c_void};

use futures_channel::oneshot;
use parallax::gpui::{App, Task};
use parallax_permissions::PermissionAnswer;

use crate::Error;

type Done = unsafe extern "C" fn(*mut c_void, *const c_char);

unsafe extern "C" {
    /// Reads, or with `ask` requests, the permission; `done` is called once, on any thread, with a permission word.
    fn parallax_microphone_permission(ask: bool, context: *mut c_void, done: Done);
    /// Takes the audio session for recording: 0, or the OS's error code.
    #[cfg(target_os = "ios")]
    fn parallax_microphone_session_begin() -> isize;
    /// Gives it back.
    #[cfg(target_os = "ios")]
    fn parallax_microphone_session_end();
}

/// The audio session while the microphone runs (a Mac has none).
pub(crate) struct Session;

pub(crate) fn session() -> Result<Session, Error> {
    #[cfg(target_os = "ios")]
    {
        // SAFETY: no arguments; AVAudioSession may be called from any thread.
        let code = unsafe { parallax_microphone_session_begin() };
        if code != 0 {
            return Err(Error::Os(format!("AVAudioSession error {code}")));
        }
    }
    Ok(Session)
}

#[cfg(target_os = "ios")]
impl Drop for Session {
    fn drop(&mut self) {
        // SAFETY: as above; this value exists only after a successful begin.
        unsafe { parallax_microphone_session_end() };
    }
}

/// Called by Swift once per `permission`.
unsafe extern "C" fn done(context: *mut c_void, word: *const c_char) {
    // SAFETY: `context` is the box leaked in `permission`, and Swift calls this once per call.
    let send = unsafe { Box::from_raw(context.cast::<oneshot::Sender<String>>()) };
    // SAFETY: Swift passes a NUL-terminated string that lives through the call.
    let word = unsafe { CStr::from_ptr(word) }
        .to_string_lossy()
        .into_owned();
    // The task may be gone already.
    let _ = send.send(word);
}

pub(crate) fn permission(ask: bool, cx: &mut App) -> Task<Result<PermissionAnswer, Error>> {
    let (send, answer) = oneshot::channel::<String>();
    let context = Box::into_raw(Box::new(send)).cast::<c_void>();
    // SAFETY: `context` is reclaimed by `done` exactly once.
    unsafe { parallax_microphone_permission(ask, context, done) };
    cx.spawn(async move |_| {
        let word = answer
            .await
            .map_err(|_| Error::Os("the call never answered".into()))?;
        PermissionAnswer::from_word(&word)
            .ok_or_else(|| Error::Os(format!("the OS answered {word:?}")))
    })
}
