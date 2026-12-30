/// Why there are no media controls.
#[derive(Clone, Debug, thiserror::Error, PartialEq, Eq)]
#[non_exhaustive]
pub enum Error {
    /// This target or browser has none, or this window has no handle to attach them to.
    #[error("media controls are not available on this target")]
    NotAvailable,
    /// Android 12 and newer: the service that keeps the sound alive may not start while the app is in the background.
    /// The controls still show the new state; say it again when the app is in front or after a press.
    #[error("the playback service may not start while the app is in the background")]
    NotAllowedInBackground,
    /// The OS refused, in its words.
    #[error("{0}")]
    Failed(String),
}

impl Error {
    #[allow(dead_code, reason = "a target with no OS call cannot fail")]
    pub(crate) fn failed(error: impl std::fmt::Display) -> Self {
        Error::Failed(error.to_string())
    }
}
