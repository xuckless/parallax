use parallax_permissions::PermissionAnswer;

/// Why a call failed.
#[derive(Clone, Debug, thiserror::Error, PartialEq, Eq)]
#[non_exhaustive]
pub enum Error {
    /// The app may not use the microphone; the answer says whether asking can change it.
    #[error("the app may not use the microphone ({0:?})")]
    NotAllowed(PermissionAnswer),
    /// There is none, or it went away.
    #[error("there is no microphone")]
    NoMicrophone,
    /// Something else holds it.
    #[error("the microphone is busy")]
    Busy,
    /// This target or browser cannot.
    #[error("the microphone is not available here")]
    NotAvailable,
    /// A WAV file ends at 4 GB.
    #[error("the recording reached WAV's 4 GB")]
    TooLong,
    /// The OS said no, in its words.
    #[error("{0}")]
    Os(String),
}
