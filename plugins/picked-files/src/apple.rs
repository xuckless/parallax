//! macOS and iOS: a picked location is a URL the OS granted. It is saved as a security scoped bookmark, and read and
//! written through NSFileCoordinator, which iCloud and the other file providers need.
//!
//! An item inside a picked folder is reached through the folder's access and saved as the folder's bookmark with the
//! path inside it.

use std::cell::Cell;
use std::path::{Component, Path, PathBuf};
use std::ptr::{self, NonNull};
use std::sync::Arc;

use block2::StackBlock;
use futures_channel::oneshot;
use objc2::AnyThread as _;
use objc2::rc::Retained;
use objc2_foundation::{
    NSData, NSDataBase64DecodingOptions, NSDataBase64EncodingOptions, NSDataWritingOptions,
    NSError, NSFileCoordinator, NSFileCoordinatorReadingOptions, NSFileCoordinatorWritingOptions,
    NSString, NSURL, NSURLBookmarkCreationOptions, NSURLBookmarkResolutionOptions,
};
use parallax::gpui::{App, Task, Window};

use crate::{Error, PickLocations, PickedDetails, PickedKind, PickedLocation, disk};

#[cfg(target_os = "ios")]
mod ios_picker;

/// The OS's access to one picked URL, given back when the last clone of its locations goes.
struct Access {
    url: Retained<NSURL>,
    root: PathBuf,
    /// Whether there is a `stopAccessing` to match.
    started: bool,
}

impl Access {
    fn start(url: Retained<NSURL>) -> Result<Arc<Self>, Error> {
        let root = url
            .to_file_path()
            .ok_or_else(|| Error::Os("the picked item has no file path".into()))?;
        // SAFETY: a file URL from the OS's picker or a bookmark; `false` (nothing to scope) starts nothing.
        let started = unsafe { url.startAccessingSecurityScopedResource() };
        Ok(Arc::new(Self { url, root, started }))
    }
}

impl Drop for Access {
    fn drop(&mut self) {
        if self.started {
            // SAFETY: matches the one successful start in `Access::start`, on the same URL.
            unsafe { self.url.stopAccessingSecurityScopedResource() };
        }
    }
}

#[derive(Clone)]
pub(crate) struct Handle {
    access: Arc<Access>,
    /// The path inside the picked folder; empty for the picked item itself.
    inside: PathBuf,
}

fn location(access: Arc<Access>, inside: PathBuf, kind: PickedKind) -> PickedLocation {
    let handle = Handle { access, inside };
    PickedLocation {
        name: disk::name_of(&handle.full()),
        kind,
        handle,
    }
}

fn picked(
    urls: impl IntoIterator<Item = Retained<NSURL>>,
    kind: PickedKind,
) -> Result<Vec<PickedLocation>, Error> {
    urls.into_iter()
        .map(|url| Ok(location(Access::start(url)?, PathBuf::new(), kind)))
        .collect()
}

#[cfg(target_os = "macos")]
pub(crate) fn pick(
    folder: bool,
    pick: PickLocations,
    _window: &mut Window,
    cx: &mut App,
) -> Task<Result<Vec<PickedLocation>, Error>> {
    let options = parallax::gpui::PathPromptOptions {
        files: !folder,
        directories: folder,
        multiple: pick.multiple,
        starting_directory: None,
        prompt: None,
    };
    // NSOpenPanel. Its grant goes with the path, so a URL made from the path can be bookmarked.
    let answer = cx.prompt_for_paths_filtered(options, pick.filters);
    cx.spawn(async move |_| {
        let paths = answer
            .await
            .map_err(|_| Error::Os("the dialog closed without an answer".into()))?
            .map_err(|error| Error::Os(error.to_string()))?
            .unwrap_or_default();
        match folder {
            true => picked(
                paths.iter().filter_map(NSURL::from_directory_path),
                PickedKind::Folder,
            ),
            false => picked(
                paths.iter().filter_map(NSURL::from_file_path),
                PickedKind::File,
            ),
        }
    })
}

#[cfg(target_os = "ios")]
pub(crate) fn pick(
    folder: bool,
    pick: PickLocations,
    window: &mut Window,
    cx: &mut App,
) -> Task<Result<Vec<PickedLocation>, Error>> {
    let answer = ios_picker::present(folder, &pick, window);
    let kind = match folder {
        true => PickedKind::Folder,
        false => PickedKind::File,
    };
    cx.spawn(async move |_| {
        let urls = answer?
            .await
            .map_err(|_| Error::Os("the picker closed without an answer".into()))?;
        picked(urls, kind)
    })
}

fn os(error: Retained<NSError>) -> Error {
    Error::Os(error.localizedDescription().to_string())
}

/// Resolves a saved bookmark and the path inside it. A stale bookmark (the item moved) still resolves; saving the
/// access again makes a fresh one.
fn resolve(saved: &str) -> Result<PickedLocation, Error> {
    let (bookmark, inside) = saved.split_once(':').ok_or(Error::AccessGone)?;
    let inside = PathBuf::from(inside);
    // The saved text is the app's storage: it must not lead out of the folder.
    if !inside
        .components()
        .all(|part| matches!(part, Component::Normal(_)))
    {
        return Err(Error::AccessGone);
    }
    let data = NSData::initWithBase64EncodedString_options(
        NSData::alloc(),
        &NSString::from_str(bookmark),
        NSDataBase64DecodingOptions::empty(),
    )
    .ok_or(Error::AccessGone)?;
    let options = match cfg!(target_os = "macos") {
        true => NSURLBookmarkResolutionOptions::WithSecurityScope,
        false => NSURLBookmarkResolutionOptions::empty(),
    };
    // SAFETY: a null `is_stale` is allowed.
    let url = unsafe {
        NSURL::URLByResolvingBookmarkData_options_relativeToURL_bookmarkDataIsStale_error(
            &data,
            options,
            None,
            ptr::null_mut(),
        )
    }
    .map_err(|_| Error::AccessGone)?;
    let access = Access::start(url)?;
    let kind = disk::reachable(&access.root.join(&inside))?;
    Ok(location(access, inside, kind))
}

pub(crate) fn open_saved(
    saved: &str,
    _window: &mut Window,
    cx: &mut App,
) -> Task<Result<PickedLocation, Error>> {
    let saved = saved.to_string();
    on_a_thread(cx, move || resolve(&saved))
}

/// Runs `work` on a thread of its own: a file provider may take minutes to bring a file, and GPUI's background pool has
/// few threads.
fn on_a_thread<T: Send + 'static>(
    cx: &mut App,
    work: impl FnOnce() -> Result<T, Error> + Send + 'static,
) -> Task<Result<T, Error>> {
    let (send, answer) = oneshot::channel();
    let spawned = std::thread::Builder::new()
        .name("parallax-picked-files".into())
        .spawn(move || {
            // Fails only when the app dropped the task.
            send.send(work()).ok();
        });
    cx.spawn(async move |_| {
        spawned.map_err(|error| Error::Os(error.to_string()))?;
        answer
            .await
            .unwrap_or_else(|_| Err(Error::Os("the file's thread ended".into())))
    })
}

/// A bookmark is only data: the OS keeps no record to give up.
pub(crate) fn forget(_saved: &str, _cx: &mut App) -> Task<Result<(), Error>> {
    Task::ready(Ok(()))
}

#[derive(Clone, Copy)]
enum Coordinate {
    Read(NSFileCoordinatorReadingOptions),
    Write(NSFileCoordinatorWritingOptions),
}

/// Runs `work` while NSFileCoordinator holds `handle`'s item, on the URL and path it hands over. Blocks, for as long as a file
/// provider takes to bring the item: never on the main thread.
fn coordinated<T>(
    handle: &Handle,
    how: Coordinate,
    work: impl FnOnce(&NSURL, &Path) -> Result<T, Error>,
) -> Result<T, Error> {
    let url = handle.url()?;
    let work = Cell::new(Some(work));
    let done = Cell::new(None);
    let accessor = StackBlock::new(|url: NonNull<NSURL>| {
        // SAFETY: the coordinator passes a valid URL for the length of the block.
        let url = unsafe { url.as_ref() };
        if let Some(work) = work.take() {
            done.set(Some(
                url.to_file_path()
                    .ok_or(Error::NotFound)
                    .and_then(|path| work(url, &path)),
            ));
        }
    });
    let coordinator = NSFileCoordinator::new();
    let mut failed = None;
    match how {
        Coordinate::Read(options) => coordinator
            .coordinateReadingItemAtURL_options_error_byAccessor(
                &url,
                options,
                Some(&mut failed),
                &accessor,
            ),
        Coordinate::Write(options) => coordinator
            .coordinateWritingItemAtURL_options_error_byAccessor(
                &url,
                options,
                Some(&mut failed),
                &accessor,
            ),
    }
    // The accessor runs before the call returns, or not at all, with the reason in `failed`.
    done.take()
        .unwrap_or_else(|| Err(failed.map_or(Error::AccessGone, os)))
}

impl Handle {
    fn full(&self) -> PathBuf {
        // Joining an empty path would add a slash, which makes a file's path a folder's.
        match self.inside.as_os_str().is_empty() {
            true => self.access.root.clone(),
            false => self.access.root.join(&self.inside),
        }
    }

    /// The URL to coordinate on: the OS's own for the picked item.
    fn url(&self) -> Result<Retained<NSURL>, Error> {
        match self.inside.as_os_str().is_empty() {
            true => Ok(self.access.url.clone()),
            false => NSURL::from_file_path(self.full()).ok_or(Error::NotFound),
        }
    }

    /// Runs `work` off the main thread, with the access held until it ends.
    fn run<T: Send + 'static>(
        &self,
        cx: &mut App,
        work: impl FnOnce(Handle) -> Result<T, Error> + Send + 'static,
    ) -> Task<Result<T, Error>> {
        let handle = self.clone();
        on_a_thread(cx, move || work(handle))
    }

    pub(crate) fn path(&self) -> Option<PathBuf> {
        Some(self.full())
    }

    pub(crate) fn save(&self, cx: &mut App) -> Task<Result<String, Error>> {
        self.run(cx, |handle| {
            let options = match cfg!(target_os = "macos") {
                true => NSURLBookmarkCreationOptions::WithSecurityScope,
                false => NSURLBookmarkCreationOptions::empty(),
            };
            let data = handle
                .access
                .url
                .bookmarkDataWithOptions_includingResourceValuesForKeys_relativeToURL_error(
                    options, None, None,
                )
                .map_err(os)?;
            let bookmark =
                data.base64EncodedStringWithOptions(NSDataBase64EncodingOptions::empty());
            let inside = handle
                .inside
                .to_str()
                .ok_or_else(|| Error::Os("the path is not UTF-8, so it cannot be saved".into()))?;
            Ok(format!("{bookmark}:{inside}"))
        })
    }

    pub(crate) fn details(&self, cx: &mut App) -> Task<Result<PickedDetails, Error>> {
        self.run(cx, |handle| {
            // Asking about a file must not download it.
            let how =
                Coordinate::Read(NSFileCoordinatorReadingOptions::ImmediatelyAvailableMetadataOnly);
            coordinated(&handle, how, |_, path| disk::details(path))
        })
    }

    pub(crate) fn read(&self, cx: &mut App) -> Task<Result<Vec<u8>, Error>> {
        self.run(cx, |handle| {
            let how = Coordinate::Read(NSFileCoordinatorReadingOptions::empty());
            coordinated(&handle, how, |_, path| {
                std::fs::read(path).map_err(disk::error)
            })
        })
    }

    pub(crate) fn write(&self, contents: Vec<u8>, cx: &mut App) -> Task<Result<(), Error>> {
        self.run(cx, move |handle| {
            let how = Coordinate::Write(NSFileCoordinatorWritingOptions::ForReplacing);
            coordinated(&handle, how, |url, path| {
                // Gone is not made again, and an atomic write would go over a read-only file.
                if !disk::details(path)?.writable {
                    return Err(Error::Os("the file is read only".into()));
                }
                // Foundation's atomic write: the app may hold the file and not its folder, so it cannot put a temporary
                // file beside it itself.
                NSData::with_bytes(&contents)
                    .writeToURL_options_error(url, NSDataWritingOptions::Atomic)
                    .map_err(os)
            })
        })
    }

    pub(crate) fn list(&self, cx: &mut App) -> Task<Result<Vec<PickedLocation>, Error>> {
        self.run(cx, |handle| {
            let how = Coordinate::Read(NSFileCoordinatorReadingOptions::empty());
            let entries = coordinated(&handle, how, |_, folder| {
                Ok(disk::list(folder)?
                    .into_iter()
                    .filter_map(|path| Some((path.file_name()?.to_owned(), disk::kind_of(&path))))
                    .collect::<Vec<_>>())
            })?;
            Ok(entries
                .into_iter()
                .map(|(name, kind)| location(handle.access.clone(), handle.inside.join(name), kind))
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
        self.run(cx, move |handle| {
            let child = Handle {
                inside: handle.inside.join(name),
                access: handle.access,
            };
            let how = Coordinate::Write(NSFileCoordinatorWritingOptions::empty());
            coordinated(&child, how, |_, path| disk::make(path, kind))?;
            Ok(location(child.access, child.inside, kind))
        })
    }

    pub(crate) fn delete(&self, cx: &mut App) -> Task<Result<(), Error>> {
        self.run(cx, |handle| {
            let how = Coordinate::Write(NSFileCoordinatorWritingOptions::ForDeleting);
            coordinated(&handle, how, |_, path| disk::delete(path))
        })
    }
}
