//! `std::fs` on a picked path, for the backends that have paths (desktop.rs, apple.rs). Blocking: call off the main thread.

use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use crate::{Error, PickedDetails, PickedKind};

pub(crate) fn error(error: io::Error) -> Error {
    match error.kind() {
        io::ErrorKind::NotFound => Error::NotFound,
        io::ErrorKind::AlreadyExists => Error::AlreadyExists,
        io::ErrorKind::NotADirectory => Error::NotAFolder,
        io::ErrorKind::IsADirectory => Error::NotAFile,
        _ => Error::Os(error.to_string()),
    }
}

/// The last component, or the whole path where there is none (a drive's root).
pub(crate) fn name_of(path: &Path) -> String {
    path.file_name()
        .unwrap_or(path.as_os_str())
        .to_string_lossy()
        .into_owned()
}

/// A link counts as what it points to.
pub(crate) fn kind_of(path: &Path) -> PickedKind {
    match path.is_dir() {
        true => PickedKind::Folder,
        false => PickedKind::File,
    }
}

/// Whether it is still there and can be read; [`Error::AccessGone`] if not. For a saved access.
pub(crate) fn reachable(path: &Path) -> Result<PickedKind, Error> {
    let kind = kind_of(path);
    let read = match kind {
        PickedKind::Folder => fs::read_dir(path).map(drop),
        PickedKind::File => fs::File::open(path).map(drop),
    };
    read.map(|()| kind).map_err(|_| Error::AccessGone)
}

pub(crate) fn details(path: &Path) -> Result<PickedDetails, Error> {
    let metadata = fs::metadata(path).map_err(error)?;
    Ok(PickedDetails {
        size: metadata.is_file().then_some(metadata.len()),
        modified: metadata.modified().ok(),
        mime: None,
        // Windows' read-only attribute on a folder does not stop writing into it.
        writable: (cfg!(windows) && metadata.is_dir()) || !metadata.permissions().readonly(),
    })
}

/// The paths in a folder, one level.
pub(crate) fn list(folder: &Path) -> Result<Vec<PathBuf>, Error> {
    fs::read_dir(folder)
        .map_err(error)?
        .map(|entry| entry.map(|entry| entry.path()).map_err(error))
        .collect()
}

/// Makes an empty file or a folder at `path`, never over something there.
pub(crate) fn make(path: &Path, kind: PickedKind) -> Result<(), Error> {
    // Windows reads "C:x" as another drive's path and "a:b" as a hidden stream of "a": neither stays in the folder.
    if cfg!(windows) && name_of(path).contains(':') {
        return Err(Error::BadName(name_of(path)));
    }
    match kind {
        PickedKind::File => fs::File::create_new(path).map(drop),
        PickedKind::Folder => fs::create_dir(path),
    }
    .map_err(error)
}

/// Deletes a file, or a folder with what is in it. A link is removed, never what it points to.
pub(crate) fn delete(path: &Path) -> Result<(), Error> {
    let found = fs::symlink_metadata(path).map_err(error)?;
    match found.is_dir() {
        true => fs::remove_dir_all(path),
        // Windows removes a link to a folder as a folder.
        false => fs::remove_file(path).or_else(|failed| match found.is_symlink() {
            true => fs::remove_dir(path).map_err(|_| failed),
            false => Err(failed),
        }),
    }
    .map_err(error)
}
