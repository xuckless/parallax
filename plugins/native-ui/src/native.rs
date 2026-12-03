//! Who shows each item natively on this target: one list per target, the same names and signatures everywhere,
//! `(token, &mut Window, &mut App, the item's options) -> Result<(), Error>`; `context_menu` is the element that
//! opens an element's context menu, `(NativeContextMenu) -> AnyElement`. An item's call is then
//! `Drawn::Native => native::item(…)` on every target. An item a target has no native UI for comes from
//! `unsupported` (the route table never sends it there: ROUTES is the only "who draws it" table). To add a target's
//! native UI for an item: point its row here at the module that shows it and flip its ROUTES row.

// macOS: menus, the date popover, share and the colour panel are macos.rs; the file panels are GPUI's.
#[cfg(target_os = "macos")]
pub(crate) use crate::{
    files::os::{pick_files, pick_images, save_file},
    macos::{action_sheet, pick_colour, pick_date, popup_menu, share},
    menu::at_press as context_menu,
};

// Windows: menus, the colour dialog and the share window are win32.rs; no OS date picker (the widgets' stands in).
#[cfg(windows)]
pub(crate) use crate::{
    files::os::{pick_files, pick_images, save_file},
    menu::at_press as context_menu,
    unsupported::pick_date,
    win32::{action_sheet, pick_colour, popup_menu, share},
};

// Linux: the portal's file chooser through GPUI is the only OS UI (GTK is not linked).
#[cfg(target_os = "linux")]
pub(crate) use crate::{
    files::os::{pick_files, pick_images, save_file},
    unsupported::{action_sheet, context_menu, pick_colour, pick_date, popup_menu, share},
};

// The web: the browser's inputs, `navigator.share` and downloads (web.rs).
#[cfg(target_family = "wasm")]
pub(crate) use crate::{
    unsupported::{action_sheet, context_menu, popup_menu},
    web::{pick_colour, pick_date, pick_files, pick_images, save_file, share},
};

// iOS: this crate's Swift and Objective-C (ios.rs); the document pickers are GPUI's (fork patch 0130).
#[cfg(target_os = "ios")]
pub(crate) use crate::{
    files::os::{pick_files, save_file},
    ios::{action_sheet, context_menu, pick_colour, pick_date, pick_images, popup_menu, share},
};

// Android: this crate's Java (android.rs); the storage access framework is parallax-android's GPUI file prompts.
#[cfg(target_os = "android")]
pub(crate) use crate::{
    android::{action_sheet, pick_date, pick_images, popup_menu, share},
    files::os::{pick_files, save_file},
    menu::at_press as context_menu,
    unsupported::pick_colour,
};
