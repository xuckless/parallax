//! How `cargo parallax inspect` sees and drives a running app (docs/cli-inspect.md).
//!
//! - [`protocol`]: the messages, one reply to each request.
//! - `listener` and `client`: both ends of the loopback connection, and `session`, the file an app leaves its port and
//!   token in. Not on the web, where a page can't listen: it connects out to the dev server (`app/page.rs`).
//! - `app` (feature `app`): what the app answers and how it acts, on GPUI.

#![warn(missing_docs)]

#[cfg(all(feature = "app", not(debug_assertions)))]
compile_error!(
    "the `inspect` feature of `parallax` lets a program on this machine see and drive the app, so it is for debug \
     builds only: build without --release, or without the feature (docs/cli-inspect.md)"
);

#[cfg(not(target_family = "wasm"))]
pub mod client;
#[cfg(not(target_family = "wasm"))]
pub mod listener;
pub mod protocol;
#[cfg(not(target_family = "wasm"))]
pub mod session;

#[cfg(all(feature = "app", debug_assertions))]
mod app;
#[cfg(all(feature = "app", debug_assertions))]
pub use app::{keep_logs, start};

/// A request with its one answer: `reply` is called once, or dropped, which the client sees as
/// [`Failure::Gone`](protocol::Failure::Gone).
pub struct Job {
    /// The window asked for.
    pub window: Option<u64>,
    /// What is asked.
    pub request: protocol::Request,
    /// Takes the answer, on any thread.
    pub reply: Box<dyn FnOnce(protocol::Outcome) + Send>,
}

/// Why the two ends could not talk.
#[derive(Debug, thiserror::Error)]
#[non_exhaustive]
pub enum Error {
    /// The socket or the session file.
    #[error(transparent)]
    Io(#[from] std::io::Error),
    /// A message that is not one of [`protocol`]'s.
    #[error("not a message of this protocol: {0}")]
    Message(#[from] serde_json::Error),
    /// A message over [`protocol::MAX_FRAME`], or an attach over [`protocol::MAX_ATTACH_FRAME`].
    #[error("a message of {0} bytes, over the limit")]
    TooLong(usize),
    /// The system gave no random bytes for a token.
    #[error("no random token: {0}")]
    Random(String),
    /// The other end hung up; to an attach that is what a wrong token gets.
    #[error("the app closed the connection (it ended, or the token is an older run's)")]
    Closed,
    /// The app took the token and says no.
    #[error("{0}")]
    Refused(String),
    /// Nowhere private to keep the session file.
    #[error("no private folder for the session file")]
    NoFolder,
}
