//! Passkeys with the OS's own sheet. In and out is WebAuthn's standard JSON, what every server library speaks: the
//! server makes the options and checks the answer, this crate only shows the sheet. What the app's domain must serve,
//! the entitlement and each target's limits: docs/passkeys.md.

use std::pin::pin;

use futures_channel::oneshot;
use futures_util::future::{Either, select};
use parallax::gpui::{App, Task, Window};

mod error;
// One file per target, with the same two functions: `sheet_is_supported` and `show_sheet`, whose future is the open
// sheet. The answer arrives through it once, and dropping it closes the sheet.
#[cfg_attr(target_vendor = "apple", path = "apple.rs")]
#[cfg_attr(target_os = "android", path = "android.rs")]
#[cfg_attr(target_family = "wasm", path = "web.rs")]
#[cfg_attr(windows, path = "windows.rs")]
#[cfg_attr(
    not(any(
        target_vendor = "apple",
        target_os = "android",
        target_family = "wasm",
        windows
    )),
    path = "unsupported.rs"
)]
mod sheet;
#[cfg(any(target_vendor = "apple", windows, target_family = "wasm", test))]
#[cfg_attr(
    not(any(target_vendor = "apple", windows, target_family = "wasm")),
    allow(dead_code, reason = "only its tests are built for this target")
)]
mod webauthn_json;

pub use error::Error;

/// Which of the OS's two sheets.
#[derive(Clone, Copy)]
enum Sheet {
    CreatePasskey,
    SignIn,
}

/// Asks the person to create a passkey for the options' site and account. `options_json` is the server's
/// `PublicKeyCredentialCreationOptionsJSON`; the answer is the `RegistrationResponseJSON` to send back to it.
///
/// Call it from a click, tap or key handler: browsers refuse it elsewhere. Dropping the task closes the sheet, and so
/// does closing `window` ([`Error::CancelledByPerson`]).
pub fn create_passkey(
    options_json: &str,
    window: &mut Window,
    cx: &mut App,
) -> Task<Result<String, Error>> {
    request(Sheet::CreatePasskey, options_json, window, cx)
}

/// Asks the person to sign in with a passkey they have. `options_json` is the server's
/// `PublicKeyCredentialRequestOptionsJSON`; the answer is the `AuthenticationResponseJSON` to send back to it, which
/// proves nothing until the server has checked it. Called and cancelled like [`create_passkey`].
pub fn sign_in_with_passkey(
    options_json: &str,
    window: &mut Window,
    cx: &mut App,
) -> Task<Result<String, Error>> {
    request(Sheet::SignIn, options_json, window, cx)
}

/// Whether this target has passkeys at all: `false` on Linux and in browsers without WebAuthn. `true` does not say
/// that the person has one, or that the device is set up to keep one.
pub fn passkeys_are_supported(_cx: &App) -> bool {
    sheet::sheet_is_supported()
}

/// A request is the sheet's future racing the window's end; whichever comes first is its one answer, and the other is
/// dropped with it.
fn request(
    which: Sheet,
    options_json: &str,
    window: &mut Window,
    cx: &mut App,
) -> Task<Result<String, Error>> {
    let answer = match sheet::show_sheet(which, options_json, window) {
        Ok(answer) => answer,
        Err(error) => return Task::ready(Err(error)),
    };
    let shown_over = window.window_handle().window_id();
    let (close, closed) = oneshot::channel::<()>();
    let mut close = Some(close);
    let subscription = cx.on_window_closed(move |_, window| {
        if window == shown_over {
            // Dropping the sender completes `closed`.
            close.take();
        }
    });
    cx.spawn(async move |_| {
        let _subscription = subscription;
        match select(pin!(answer), closed).await {
            Either::Left((answer, _)) => answer,
            Either::Right(_) => Err(Error::CancelledByPerson),
        }
    })
}
