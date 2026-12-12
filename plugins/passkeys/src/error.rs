/// Why there is no passkey response.
#[derive(Clone, Debug, thiserror::Error, PartialEq, Eq)]
#[non_exhaustive]
pub enum Error {
    /// The person closed the sheet, let it time out, or closed the window. Browsers and some Android sheets also
    /// answer this when there was no passkey to use: WebAuthn doesn't let a site tell the two apart.
    #[error("the person cancelled")]
    CancelledByPerson,
    /// The person has no passkey for this site here. Apple's sheet offers another device instead of answering this.
    #[error("there is no passkey for this site")]
    NoPasskeyForThisSite,
    /// No passkeys on this target (Linux), or nothing on this device that keeps them (no provider, no account).
    #[error("passkeys are not supported on this target or device")]
    NotSupportedOnThisTarget,
    /// The options JSON is malformed, asks for something this target can't do, or excludes a passkey the person
    /// already has here (`excludeCredentials`).
    #[error("the passkey options were refused: {why}")]
    OptionsRefused {
        /// What is wrong.
        why: String,
    },
    /// The options' domain does not name this app, or the app does not name the domain (docs/passkeys.md); on the web,
    /// the page is not on that domain.
    #[error("the app is not linked to the passkey's domain: {why}")]
    AppNotLinkedToDomain {
        /// The OS's words.
        why: String,
    },
    /// Anything else, in the OS's words.
    #[error("the passkey request failed: {0}")]
    Failed(String),
}

#[cfg(any(target_vendor = "apple", windows, test))]
impl Error {
    pub(crate) fn refused(why: impl std::fmt::Display) -> Self {
        Error::OptionsRefused {
            why: why.to_string(),
        }
    }
}

/// Makes the error from the OS's words.
#[cfg(any(target_os = "android", windows, target_family = "wasm", test))]
type FromWords = fn(String) -> Error;

/// WebAuthn's error name → the error, from the OS's words. Browsers, Windows (`WebAuthNGetErrorName`) and Android
/// (Passkeys.kt, which adds its own last two) all use these names; one not listed is [`Error::Failed`]. To extend: a
/// row.
#[cfg(any(target_os = "android", windows, target_family = "wasm", test))]
const ERRORS: &[(&str, FromWords)] = &[
    ("NotAllowedError", |_| Error::CancelledByPerson),
    ("AbortError", |_| Error::CancelledByPerson),
    ("TimeoutError", |_| Error::CancelledByPerson),
    ("SecurityError", |why| Error::AppNotLinkedToDomain { why }),
    ("InvalidStateError", |why| Error::OptionsRefused { why }),
    ("ConstraintError", |why| Error::OptionsRefused { why }),
    ("NotSupportedError", |why| Error::OptionsRefused { why }),
    ("DataError", |why| Error::OptionsRefused { why }),
    ("EncodingError", |why| Error::OptionsRefused { why }),
    ("SyntaxError", |why| Error::OptionsRefused { why }),
    ("TypeError", |why| Error::OptionsRefused { why }),
    ("NoCredential", |_| Error::NoPasskeyForThisSite),
    ("NoProvider", |_| Error::NotSupportedOnThisTarget),
];

#[cfg(any(target_os = "android", windows, target_family = "wasm", test))]
impl Error {
    /// The error WebAuthn calls `name`, with the OS's `words` for it.
    pub(crate) fn from_webauthn_name(name: &str, words: String) -> Self {
        match ERRORS.iter().find(|(known, _)| *known == name) {
            Some((_, error)) => error(words),
            None => Error::Failed(format!("{name}: {words}")),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_webauthn_error_name_becomes_the_error() {
        let words = || "the OS's words".to_string();
        // One row per kind of error, and per name only one target says.
        #[rustfmt::skip]
        let rows = [
            ("closed or timed out", "NotAllowedError", Error::CancelledByPerson),
            ("a domain that isn't the app's", "SecurityError", Error::AppNotLinkedToDomain { why: words() }),
            ("an excluded passkey", "InvalidStateError", Error::OptionsRefused { why: words() }),
            ("Passkeys.kt: no passkey", "NoCredential", Error::NoPasskeyForThisSite),
            ("Passkeys.kt: no provider", "NoProvider", Error::NotSupportedOnThisTarget),
            ("a name not in the table keeps it", "UnknownError", Error::Failed("UnknownError: the OS's words".into())),
        ];
        for (name, webauthn, error) in rows {
            assert_eq!(
                Error::from_webauthn_name(webauthn, words()),
                error,
                "{name}"
            );
        }
    }
}
