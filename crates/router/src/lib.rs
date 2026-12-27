//! The typed router: see the crate README and `docs/router.md`.
//!
//! [`PageTable`] maps addresses to an app's page enum and back, [`Router`] keeps the pages on parallax-motion's
//! `Navigator` in step with it, and [`PageState`] is what a page gets back when the OS ended the app.

#![warn(missing_docs)]

mod router;
mod saved;
mod table;

pub use router::{OpeningPage, REDIRECT_LIMIT, Restore, Router, RouterConfig};
pub use saved::{MAX_SAVED_BYTES, PageState};
pub use table::{PageRow, PageTable, PageValues};

/// Errors of parallax-router.
#[derive(Debug, thiserror::Error)]
#[non_exhaustive]
pub enum Error {
    /// A row's pattern does not parse, or matches the same addresses as another's.
    #[error("the pattern {pattern} is refused: {reason}")]
    Pattern {
        /// The row's pattern.
        pattern: &'static str,
        /// What is wrong with it.
        reason: String,
    },
    /// go_router's "redirect loop detected": the redirects lead back to a page they came from.
    #[error("redirect loop detected: {}", .0.join(" => "))]
    RedirectLoop(Vec<String>),
    /// go_router's "too many redirects": more than [`REDIRECT_LIMIT`] in a row.
    #[error("too many redirects: {}", .0.join(" => "))]
    TooManyRedirects(Vec<String>),
    /// The saved pages, or one page's state, are over [`MAX_SAVED_BYTES`].
    #[error("{bytes} bytes of saved state, and the limit is {limit}")]
    SavedStateTooLarge {
        /// How large it is.
        bytes: usize,
        /// The most that is saved.
        limit: usize,
    },
    /// Saved pages, or a page's state, that are not what this app writes.
    #[error("the saved state does not parse: {0}")]
    SavedState(#[from] serde_json::Error),
    /// Saved pages of another version of the app (or of the format).
    #[error("the saved state is of version {0}")]
    SavedByOtherVersion(String),
}
