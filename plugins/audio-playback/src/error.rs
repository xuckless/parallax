/// Why a sound does not play.
#[derive(Clone, Debug, thiserror::Error, PartialEq, Eq)]
#[non_exhaustive]
pub enum Error {
    /// This system cannot play: no GStreamer on Linux, no Media Foundation on Windows.
    #[error("this system cannot play sound")]
    NotAvailable,
    /// There is no sound output, or it could not be opened.
    #[error("no sound output")]
    NoOutput,
    /// The data is not a sound this system reads.
    #[error("unknown sound format")]
    UnknownFormat,
    /// No such file.
    #[error("the sound was not found")]
    NotFound,
    /// The stream could not be read over the network.
    #[error("network: {0}")]
    Network(String),
    /// A browser plays only after a click: call again from one.
    #[error("sound can only start from a click")]
    NeedsPress,
    /// The OS refused, in its words.
    #[error("{0}")]
    Os(String),
}
