//! Linux and Windows: a picked location is its path, the dialogs are GPUI's own (docs/os-dialogs.md).

use std::fs;
use std::io::{ErrorKind, Write as _};
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use parallax::gpui::{App, AppContext as _, PathPromptOptions, Task, Window};

use crate::{Error, PickLocations, PickedDetails, PickedKind, PickedLocation, disk};

#[derive(Clone)]
pub(crate) struct Handle {
    path: PathBuf,
}

fn location(path: PathBuf, kind: PickedKind) -> PickedLocation {
    PickedLocation {
        name: disk::name_of(&path),
        kind,
        handle: Handle { path },
    }
}

pub(crate) fn pick(
    folder: bool,
    pick: PickLocations,
    _window: &mut Window,
    cx: &mut App,
) -> Task<Result<Vec<PickedLocation>, Error>> {
    let options = PathPromptOptions {
        files: !folder,
        directories: folder,
        multiple: pick.multiple,
        starting_directory: None,
        prompt: None,
    };
    let kind = match folder {
        true => PickedKind::Folder,
        false => PickedKind::File,
    };
    let picked = cx.prompt_for_paths_filtered(options, pick.filters);
    cx.background_spawn(async move {
        match picked.await {
            Ok(Ok(paths)) => Ok(paths
                .unwrap_or_default()
                .into_iter()
                .map(|path| location(path, kind))
                .collect()),
            // On Linux the dialog fails only when no FileChooser portal answers.
            Ok(Err(_)) if cfg!(target_os = "linux") => Err(Error::NotAvailable),
            Ok(Err(error)) => Err(Error::Os(error.to_string())),
            Err(_) => Err(Error::Os("the dialog closed without an answer".into())),
        }
    })
}

pub(crate) fn open_saved(
    saved: &str,
    _window: &mut Window,
    cx: &mut App,
) -> Task<Result<PickedLocation, Error>> {
    let path = PathBuf::from(saved);
    cx.background_spawn(async move {
        if !path.is_absolute() {
            return Err(Error::AccessGone);
        }
        let kind = disk::reachable(&path)?;
        Ok(location(path, kind))
    })
}

/// The OS keeps no record of a saved path.
pub(crate) fn forget(_saved: &str, _cx: &mut App) -> Task<Result<(), Error>> {
    Task::ready(Ok(()))
}

impl Handle {
    pub(crate) fn path(&self) -> Option<PathBuf> {
        Some(self.path.clone())
    }

    pub(crate) fn save(&self, _cx: &mut App) -> Task<Result<String, Error>> {
        Task::ready(
            self.path
                .to_str()
                .map(str::to_string)
                .ok_or_else(|| Error::Os("the path is not UTF-8, so it cannot be saved".into())),
        )
    }

    /// Runs `work` on the path, off the main thread.
    fn run<T: Send + 'static>(
        &self,
        cx: &mut App,
        work: impl FnOnce(PathBuf) -> Result<T, Error> + Send + 'static,
    ) -> Task<Result<T, Error>> {
        let path = self.path.clone();
        cx.background_spawn(async move { work(path) })
    }

    pub(crate) fn details(&self, cx: &mut App) -> Task<Result<PickedDetails, Error>> {
        self.run(cx, |path| disk::details(&path))
    }

    pub(crate) fn read(&self, cx: &mut App) -> Task<Result<Vec<u8>, Error>> {
        self.run(cx, |path| fs::read(path).map_err(disk::error))
    }

    pub(crate) fn write(&self, contents: Vec<u8>, cx: &mut App) -> Task<Result<(), Error>> {
        self.run(cx, move |path| replace(&path, &contents))
    }

    pub(crate) fn list(&self, cx: &mut App) -> Task<Result<Vec<PickedLocation>, Error>> {
        self.run(cx, |folder| {
            Ok(disk::list(&folder)?
                .into_iter()
                .map(|path| {
                    let kind = disk::kind_of(&path);
                    location(path, kind)
                })
                .collect())
        })
    }

    pub(crate) fn make_file(
        &self,
        name: &str,
        cx: &mut App,
    ) -> Task<Result<PickedLocation, Error>> {
        self.make(name, PickedKind::File, cx)
    }

    pub(crate) fn make_folder(
        &self,
        name: &str,
        cx: &mut App,
    ) -> Task<Result<PickedLocation, Error>> {
        self.make(name, PickedKind::Folder, cx)
    }

    fn make(
        &self,
        name: &str,
        kind: PickedKind,
        cx: &mut App,
    ) -> Task<Result<PickedLocation, Error>> {
        let name = name.to_string();
        self.run(cx, move |folder| {
            let path = folder.join(name);
            disk::make(&path, kind)?;
            Ok(location(path, kind))
        })
    }

    pub(crate) fn delete(&self, cx: &mut App) -> Task<Result<(), Error>> {
        self.run(cx, |path| disk::delete(&path))
    }
}

/// Writes a temporary file beside the target and renames it over it, so a failure leaves the old one. A link stays a
/// link: what it points to is replaced. The permissions are kept. Where the folder takes no new file (a portal's
/// document, a folder that is not the person's), the target itself is written.
fn replace(path: &Path, contents: &[u8]) -> Result<(), Error> {
    let target = fs::canonicalize(path).map_err(disk::error)?;
    let permissions = fs::metadata(&target).map_err(disk::error)?.permissions();
    // A rename would go over a read-only file.
    if permissions.readonly() {
        return Err(Error::Os("the file is read only".into()));
    }
    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_nanos();
    let temporary = target.with_file_name(format!(".parallax-{}-{now}.tmp", std::process::id()));
    let mut options = fs::OpenOptions::new();
    options.write(true).create_new(true);
    // No one else may read it before it has the target's permissions.
    #[cfg(unix)]
    std::os::unix::fs::OpenOptionsExt::mode(&mut options, 0o600);
    let mut file = match options.open(&temporary) {
        Ok(file) => file,
        Err(refused)
            if matches!(
                refused.kind(),
                ErrorKind::PermissionDenied | ErrorKind::ReadOnlyFilesystem
            ) =>
        {
            return fs::write(&target, contents).map_err(disk::error);
        }
        Err(error) => return Err(disk::error(error)),
    };
    let written = file
        .write_all(contents)
        .and_then(|()| file.set_permissions(permissions))
        .and_then(|()| file.sync_all());
    // Closed before the rename, which Windows needs.
    drop(file);
    written
        .and_then(|()| fs::rename(&temporary, &target))
        .map_err(|error| {
            if let Err(left) = fs::remove_file(&temporary) {
                log::warn!("could not remove {}: {left}", temporary.display());
            }
            disk::error(error)
        })
}
