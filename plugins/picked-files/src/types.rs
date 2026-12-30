use std::convert::Infallible;
use std::fmt;
use std::str::FromStr;
use std::time::SystemTime;

use parallax::gpui::PathFilter;

use crate::backend;

/// What a [`PickedLocation`] is.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum PickedKind {
    /// A file.
    File,
    /// A folder.
    Folder,
}

/// A file or folder the person picked, or one found inside a picked folder. Cheap to clone. Keeps the OS's access open
/// while any clone lives.
#[derive(Clone)]
pub struct PickedLocation {
    pub(crate) name: String,
    pub(crate) kind: PickedKind,
    pub(crate) handle: backend::Handle,
}

impl fmt::Debug for PickedLocation {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("PickedLocation")
            .field("name", &self.name)
            .field("kind", &self.kind)
            .finish_non_exhaustive()
    }
}

/// What is known about a [`PickedLocation`].
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct PickedDetails {
    /// A file's length in bytes; `None` for a folder, or where the OS does not say.
    pub size: Option<u64>,
    /// When it last changed, where the OS says.
    pub modified: Option<SystemTime>,
    /// Its MIME type, where the OS gives one (Android, the web); `None` on desktops and Apple.
    pub mime: Option<String>,
    /// Whether the app may write it.
    pub writable: bool,
}

/// What the app keeps to open the location again after a restart. Text, so it fits any storage. Holds no file content.
///
/// Its form is the target's own: keep it as it is, on the device that made it.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct SavedAccess(pub(crate) String);

impl fmt::Display for SavedAccess {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

/// Any text parses; [`open_saved_access`](crate::open_saved_access) says whether it still opens anything.
impl FromStr for SavedAccess {
    type Err = Infallible;

    fn from_str(saved: &str) -> Result<Self, Self::Err> {
        Ok(Self(saved.to_string()))
    }
}

/// Files to pick ([`pick_files_to_keep`](crate::pick_files_to_keep)).
#[derive(Clone, Debug, Default, PartialEq)]
#[non_exhaustive]
pub struct PickLocations {
    /// Whether the person may pick more than one.
    pub multiple: bool,
    /// The file types offered; none offers every file.
    pub filters: Vec<PathFilter>,
}

impl PickLocations {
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
