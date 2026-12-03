//! File and image pickers: open, save, photos. Filters are GPUI's `PathFilter` (fork patch 0128,
//! docs/os-dialogs.md); where the `FileFilters` route is not `Native`, a picker shows every file.

use std::path::{Path, PathBuf};

use parallax::gpui::{App, AppContext as _, AsyncApp, PathFilter, PathPromptOptions, Task, Window};

use crate::pending::{self, Answer, Outcome, Token};
use crate::route::{Drawn, require};
use crate::{Error, Item};

/// Where a picked file's bytes are.
#[derive(Clone, Debug)]
#[non_exhaustive]
pub enum FileSource {
    /// A file on disk: the picked file on desktops, a copy in the app's cache on Android and iOS.
    Path(PathBuf),
    /// A browser `File`, which has no path.
    #[cfg(target_family = "wasm")]
    Web(web_sys::File),
}

/// A file the person picked.
#[derive(Clone, Debug)]
#[non_exhaustive]
pub struct PickedFile {
    /// Its name, without a directory.
    pub name: String,
    /// Its MIME type where the OS gives one (Android, iOS, the web); `None` on desktops.
    pub mime: Option<String>,
    /// Where its bytes are.
    pub source: FileSource,
}

impl PickedFile {
    fn at(path: PathBuf) -> Self {
        Self {
            name: path
                .file_name()
                .map(|name| name.to_string_lossy().into_owned())
                .unwrap_or_default(),
            mime: None,
            source: FileSource::Path(path),
        }
    }

    /// Reads the whole file, off the main thread.
    pub fn read(&self, cx: &App) -> Task<Result<Vec<u8>, Error>> {
        match &self.source {
            FileSource::Path(path) => {
                let path = path.clone();
                cx.background_spawn(async move {
                    std::fs::read(&path).map_err(|error| Error::Os(error.to_string()))
                })
            }
            #[cfg(target_family = "wasm")]
            FileSource::Web(file) => {
                let promise = file.array_buffer();
                cx.spawn(async move |_: &mut AsyncApp| {
                    let buffer = wasm_bindgen_futures::JsFuture::from(promise)
                        .await
                        .map_err(|error| Error::Os(format!("{error:?}")))?;
                    Ok(js_sys::Uint8Array::new(&buffer).to_vec())
                })
            }
        }
    }
}

/// Files to open ([`pick_files`]).
#[derive(Clone, Debug, Default, PartialEq)]
#[non_exhaustive]
pub struct FilePick {
    /// Whether the person may pick more than one.
    pub multiple: bool,
    /// The file types offered; none offers every file.
    pub filters: Vec<PathFilter>,
}

impl FilePick {
    /// One file of any type.
    pub fn new() -> Self {
        Self::default()
    }

    /// Lets the person pick more than one.
    pub fn multiple(mut self, multiple: bool) -> Self {
        self.multiple = multiple;
        self
    }

    /// Offers a file type.
    pub fn filter(mut self, filter: PathFilter) -> Self {
        self.filters.push(filter);
        self
    }
}

/// A file to save ([`save_file`]): the app's bytes, written where the person says.
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub struct SaveFile {
    /// The name the dialog suggests.
    pub suggested_name: String,
    /// The file types offered to save as; the first is preselected.
    pub filters: Vec<PathFilter>,
    /// What to write.
    pub contents: Vec<u8>,
}

impl SaveFile {
    /// Saves `contents`, suggesting `suggested_name`.
    pub fn new(suggested_name: impl Into<String>, contents: Vec<u8>) -> Self {
        Self {
            suggested_name: suggested_name.into(),
            filters: Vec::new(),
            contents,
        }
    }

    /// Offers a file type to save as.
    pub fn filter(mut self, filter: PathFilter) -> Self {
        self.filters.push(filter);
        self
    }
}

/// A saved file.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct SavedFile {
    /// Its name, without a directory.
    pub name: String,
    /// Where it was written; `None` where the OS keeps that from the app (a browser download).
    pub path: Option<PathBuf>,
}

/// Which media [`pick_images`] offers.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum ImageKinds {
    /// Photos and pictures.
    Images,
    /// Videos.
    Videos,
    /// Both.
    Both,
}

/// Photos or videos to pick ([`pick_images`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct ImagePick {
    /// What to offer.
    pub kinds: ImageKinds,
    /// At most this many; `None` is no limit, `Some(1)` a single pick.
    pub limit: Option<usize>,
}

impl ImagePick {
    /// One item of `kinds`.
    pub fn new(kinds: ImageKinds) -> Self {
        Self {
            kinds,
            limit: Some(1),
        }
    }

    /// At most `limit` items (`None`: no limit).
    pub fn limit(mut self, limit: Option<usize>) -> Self {
        self.limit = limit;
        self
    }
}

/// The desktop filters for each kind (Flutter's image_picker_{macos,windows,linux} hand the file picker the same
/// rule). To widen a kind: add extensions to its row. iOS picks from the photo library instead (ios.rs).
#[cfg_attr(target_os = "ios", allow(dead_code))]
const MEDIA: [(&str, &[&str], &str); 2] = [
    (
        "Images",
        &["png", "jpg", "jpeg", "gif", "webp", "heic", "bmp", "tiff"],
        "image/*",
    ),
    (
        "Videos",
        &["mp4", "mov", "m4v", "webm", "mkv", "avi"],
        "video/*",
    ),
];

#[cfg_attr(target_os = "ios", allow(dead_code))]
fn media_filters(kinds: ImageKinds) -> Vec<PathFilter> {
    let wanted: &[&str] = match kinds {
        ImageKinds::Images => &["Images"],
        ImageKinds::Videos => &["Videos"],
        ImageKinds::Both => &["Images", "Videos"],
    };
    MEDIA
        .iter()
        .filter(|(name, ..)| wanted.contains(name))
        .map(|(name, extensions, mime)| {
            PathFilter::new(*name)
                .extensions(extensions.iter().copied())
                .mime([*mime])
        })
        .collect()
}

fn files(answer: Answer) -> Option<Vec<PickedFile>> {
    match answer {
        Answer::Files(files) => Some(files),
        _ => None,
    }
}

/// A picker's failure as this crate's error: on Linux the picker fails only when no FileChooser portal answers.
fn picker_error(error: impl std::fmt::Display) -> Error {
    let reason = error.to_string();
    match cfg!(target_os = "linux") {
        true => Error::Unavailable { reason },
        false => Error::Os(reason),
    }
}

/// Opens GPUI's file dialog (with the filters, where the fork has them) and answers into `token`; on the web, the
/// browser's file input (web.rs), as gpui_web has no file dialog.
fn open_paths(
    cx: &mut App,
    token: Token,
    multiple: bool,
    filters: Vec<PathFilter>,
) -> Result<(), Error> {
    if cfg!(target_family = "wasm") {
        return crate::web::pick_files(token, multiple, &filters);
    }
    let options = PathPromptOptions {
        files: true,
        directories: false,
        multiple,
        prompt: None,
    };
    let chosen = cx.prompt_for_paths_filtered(options, filters);
    cx.spawn(async move |_: &mut AsyncApp| {
        let outcome = match chosen.await {
            Ok(Ok(Some(paths))) => Outcome::Done(Answer::Files(
                paths.into_iter().map(PickedFile::at).collect(),
            )),
            Ok(Ok(None)) | Err(_) => Outcome::Cancelled,
            Ok(Err(error)) => Outcome::Failed(picker_error(error)),
        };
        pending::finish(token, outcome);
    })
    .detach();
    Ok(())
}

/// Shows the OS's open dialog. Answers the picked files; an empty list when the person dismissed it.
pub fn pick_files(
    window: &mut Window,
    cx: &mut App,
    pick: FilePick,
) -> Task<Result<Vec<PickedFile>, Error>> {
    match require(Item::PickFiles, window) {
        Ok(Drawn::Native) => pending::present(
            window,
            cx,
            Item::PickFiles,
            move |token, _, cx| open_paths(cx, token, pick.multiple, pick.filters),
            files,
            Vec::new(),
        ),
        // No widget file browser (LATER-PLUGIN): a picker is native or unsupported.
        Ok(Drawn::Fallback) => Task::ready(Err(Error::Unavailable {
            reason: "no fallback file browser".into(),
        })),
        Err(error) => Task::ready(Err(error)),
    }
}

/// Shows the OS's photo picker (the open dialog with image and video filters on desktops). Answers the picked
/// items; an empty list when the person dismissed it. `limit` above 1 allows several where the OS counts them.
pub fn pick_images(
    window: &mut Window,
    cx: &mut App,
    pick: ImagePick,
) -> Task<Result<Vec<PickedFile>, Error>> {
    match require(Item::PickImages, window) {
        Ok(Drawn::Native) => pending::present(
            window,
            cx,
            Item::PickImages,
            move |token, window, cx| {
                // iOS: the photo library's PHPicker; Android: the photo picker (image-picker's launchImageLibrary);
                // elsewhere the file picker with media filters.
                #[cfg(target_os = "ios")]
                let opened = {
                    let _ = cx;
                    crate::ios::pick_images(token, window, pick)
                };
                #[cfg(not(target_os = "ios"))]
                let opened = match cfg!(target_os = "android") {
                    true => crate::android::pick_images(window, token, pick),
                    false => {
                        open_paths(cx, token, pick.limit != Some(1), media_filters(pick.kinds))
                    }
                };
                opened
            },
            files,
            Vec::new(),
        ),
        Ok(Drawn::Fallback) => Task::ready(Err(Error::Unavailable {
            reason: "no fallback photo picker".into(),
        })),
        Err(error) => Task::ready(Err(error)),
    }
}

/// Shows the OS's save dialog and writes `save.contents` where the person chose. Answers the saved file, or `None`
/// when the person dismissed the dialog.
pub fn save_file(
    window: &mut Window,
    cx: &mut App,
    save: SaveFile,
) -> Task<Result<Option<SavedFile>, Error>> {
    match require(Item::SaveFile, window) {
        Ok(Drawn::Native) => pending::present(
            window,
            cx,
            Item::SaveFile,
            move |token, _, cx| {
                if cfg!(target_family = "wasm") {
                    return crate::web::save_file(token, save);
                }
                // The dialog opens in the home folder; the OS remembers the last one where it can.
                let start = std::env::home_dir().unwrap_or_default();
                let chosen = cx.prompt_for_new_path_filtered(
                    &start,
                    Some(&save.suggested_name),
                    save.filters,
                );
                let contents = save.contents;
                let background = cx.background_executor().clone();
                cx.spawn(async move |_: &mut AsyncApp| {
                    let outcome = match chosen.await {
                        Ok(Ok(Some(path))) => {
                            let written = background.spawn(write(path.clone(), contents)).await;
                            match written {
                                Ok(()) => Outcome::Done(Answer::Saved(saved(&path))),
                                Err(error) => Outcome::Failed(error),
                            }
                        }
                        Ok(Ok(None)) | Err(_) => Outcome::Cancelled,
                        Ok(Err(error)) => Outcome::Failed(picker_error(error)),
                    };
                    pending::finish(token, outcome);
                })
                .detach();
                Ok(())
            },
            |answer| match answer {
                Answer::Saved(saved) => Some(Some(saved)),
                _ => None,
            },
            None,
        ),
        Ok(Drawn::Fallback) => Task::ready(Err(Error::Unavailable {
            reason: "no fallback save dialog".into(),
        })),
        Err(error) => Task::ready(Err(error)),
    }
}

async fn write(path: PathBuf, contents: Vec<u8>) -> Result<(), Error> {
    std::fs::write(&path, contents).map_err(|error| Error::Os(error.to_string()))
}

fn saved(path: &Path) -> SavedFile {
    SavedFile {
        name: path
            .file_name()
            .map(|name| name.to_string_lossy().into_owned())
            .unwrap_or_default(),
        path: Some(path.to_path_buf()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn media_filter_rows() {
        // (kinds, the filters' names and MIME types)
        let rows = [
            (ImageKinds::Images, vec![("Images", "image/*")]),
            (ImageKinds::Videos, vec![("Videos", "video/*")]),
            (
                ImageKinds::Both,
                vec![("Images", "image/*"), ("Videos", "video/*")],
            ),
        ];
        for (kinds, want) in rows {
            let got: Vec<(String, String)> = media_filters(kinds)
                .iter()
                .map(|f| (f.name.to_string(), f.mime.join(",")))
                .collect();
            let want: Vec<(String, String)> = want
                .iter()
                .map(|(n, m)| (n.to_string(), m.to_string()))
                .collect();
            assert_eq!(got, want, "{kinds:?}");
        }
    }
}
