//! Files and folders the person picks, and keeps: the app reads, writes and lists them now, and opens them again after
//! a restart from a [`SavedAccess`]. Nothing is copied into the app. Per target: README.md.
//!
//! Every function here is called on the main thread. The work runs off it, and a [`PickedLocation`] keeps the OS's
//! access open while any clone of it lives.

mod error;
mod types;

// The `std::fs` side both path backends share.
#[cfg(not(any(target_os = "android", target_family = "wasm")))]
mod disk;

#[cfg_attr(
    not(any(target_vendor = "apple", target_os = "android", target_family = "wasm")),
    path = "desktop.rs"
)]
#[cfg_attr(target_vendor = "apple", path = "apple.rs")]
#[cfg_attr(target_os = "android", path = "android.rs")]
#[cfg_attr(target_family = "wasm", path = "web.rs")]
mod backend;

use std::path::PathBuf;

use parallax::gpui::{App, Task, Window};

pub use error::Error;
pub use types::{PickLocations, PickedDetails, PickedKind, PickedLocation, SavedAccess};

/// Shows the OS's open dialog for files to keep. An empty list: the person cancelled.
pub fn pick_files_to_keep(
    pick: PickLocations,
    window: &mut Window,
    cx: &mut App,
) -> Task<Result<Vec<PickedLocation>, Error>> {
    backend::pick(false, pick, window, cx)
}

/// Shows the OS's dialog for a folder to keep, with everything in it. `None`: the person cancelled.
pub fn pick_folder_to_keep(
    window: &mut Window,
    cx: &mut App,
) -> Task<Result<Option<PickedLocation>, Error>> {
    let picked = backend::pick(true, PickLocations::default(), window, cx);
    cx.spawn(async move |_| picked.await.map(|picked| picked.into_iter().next()))
}

/// Opens what [`PickedLocation::save_access`] saved, after a restart. [`Error::AccessGone`]: ask the person to pick it
/// again. In a browser call it from a click, or it may answer [`Error::NeedsPress`].
///
/// Where the OS renews what it saves (Apple's bookmarks of a moved file), save the access again and keep the new one.
pub fn open_saved_access(
    saved: &SavedAccess,
    window: &mut Window,
    cx: &mut App,
) -> Task<Result<PickedLocation, Error>> {
    backend::open_saved(&saved.0, window, cx)
}

impl PickedLocation {
    /// The file's or folder's name.
    pub fn name(&self) -> &str {
        &self.name
    }

    /// A file or a folder.
    pub fn kind(&self) -> PickedKind {
        self.kind
    }

    /// Where it is on disk; `None` on Android and the web, which give no paths. On Apple the path is only readable while
    /// this location, or a clone, lives.
    pub fn path(&self) -> Option<PathBuf> {
        self.handle.path()
    }

    /// What to keep so that [`open_saved_access`] opens this again after a restart.
    pub fn save_access(&self, cx: &mut App) -> Task<Result<SavedAccess, Error>> {
        let saved = self.handle.save(cx);
        cx.spawn(async move |_| saved.await.map(SavedAccess))
    }

    /// Gives up a saved access, where the OS keeps a record of it. Delete your copy of `saved` too.
    pub fn forget_access(saved: &SavedAccess, cx: &mut App) -> Task<Result<(), Error>> {
        backend::forget(&saved.0, cx)
    }

    /// Its size, when it changed, its type and whether it can be written.
    pub fn details(&self, cx: &mut App) -> Task<Result<PickedDetails, Error>> {
        self.handle.details(cx)
    }

    /// The whole file.
    pub fn read(&self, cx: &mut App) -> Task<Result<Vec<u8>, Error>> {
        match self.kind {
            PickedKind::File => self.handle.read(cx),
            PickedKind::Folder => Task::ready(Err(Error::NotAFile)),
        }
    }

    /// Replaces the whole file. The old one stays if the write fails, where the OS can do that.
    pub fn write(&self, contents: Vec<u8>, cx: &mut App) -> Task<Result<(), Error>> {
        match self.kind {
            PickedKind::File => self.handle.write(contents, cx),
            PickedKind::Folder => Task::ready(Err(Error::NotAFile)),
        }
    }

    /// What is in the folder: one level, in no order.
    pub fn list(&self, cx: &mut App) -> Task<Result<Vec<PickedLocation>, Error>> {
        match self.kind {
            PickedKind::Folder => self.handle.list(cx),
            PickedKind::File => Task::ready(Err(Error::NotAFolder)),
        }
    }

    /// Makes an empty file in the folder. [`Error::AlreadyExists`] if the name is taken.
    pub fn make_file(&self, name: &str, cx: &mut App) -> Task<Result<PickedLocation, Error>> {
        match self.may_make(name) {
            Ok(()) => self.handle.make_file(name, cx),
            Err(error) => Task::ready(Err(error)),
        }
    }

    /// Makes a folder in the folder. [`Error::AlreadyExists`] if the name is taken.
    pub fn make_folder(&self, name: &str, cx: &mut App) -> Task<Result<PickedLocation, Error>> {
        match self.may_make(name) {
            Ok(()) => self.handle.make_folder(name, cx),
            Err(error) => Task::ready(Err(error)),
        }
    }

    /// Deletes it, a folder with what is in it. Not to a trash: it is gone.
    pub fn delete(&self, cx: &mut App) -> Task<Result<(), Error>> {
        self.handle.delete(cx)
    }

    /// Whether something named `name` may be made here: this is a folder and the name stays inside it.
    fn may_make(&self, name: &str) -> Result<(), Error> {
        match self.kind {
            PickedKind::File => Err(Error::NotAFolder),
            PickedKind::Folder if matches!(name, "" | "." | "..") || name.contains(['/', '\\']) => {
                Err(Error::BadName(name.to_string()))
            }
            PickedKind::Folder => Ok(()),
        }
    }
}
