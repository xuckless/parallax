/// Why a call failed.
#[derive(Clone, Debug, thiserror::Error, PartialEq, Eq)]
#[non_exhaustive]
pub enum Error {
    /// Moved, deleted, or the person took the access back: ask them to pick again.
    #[error("the access is gone, pick it again")]
    AccessGone,
    /// The browser asks again only from a click: call [`open_saved_access`](crate::open_saved_access) from one.
    #[error("the browser asks again only from a click")]
    NeedsPress,
    /// This target or browser cannot.
    #[error("not available here")]
    NotAvailable,
    /// The call needs a folder.
    #[error("not a folder")]
    NotAFolder,
    /// The call needs a file.
    #[error("not a file")]
    NotAFile,
    /// Nothing is there.
    #[error("not found")]
    NotFound,
    /// Something of that name is already there.
    #[error("already exists")]
    AlreadyExists,
    /// Not a name a file or folder can have: empty, `.`, `..`, or with a separator.
    #[error("not a file name: {0:?}")]
    BadName(String),
    /// The OS said no, in its words.
    #[error("{0}")]
    Os(String),
}
