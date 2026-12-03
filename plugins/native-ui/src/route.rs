//! Item × target × probe → who draws it: the OS (`Native`), a parallax-widgets stand-in (`Fallback`), or nobody
//! yet (`Unsupported`). One table, `ROUTES`; docs/native-ui-routes.md shows it per target.

use parallax::gpui::Window;
use parallax::platform::{CURRENT_TARGET, Target};

use crate::Error;

/// A piece of native UI this crate presents.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum Item {
    /// The app's menu bar ([`set_app_menus`](crate::set_app_menus), [`AppMenuBar`](crate::AppMenuBar)).
    AppMenus,
    /// A menu at a point ([`popup_menu`](crate::popup_menu)).
    PopupMenu,
    /// An element's context menu ([`native_context_menu`](crate::NativeContextMenuExt::native_context_menu)).
    ContextMenu,
    /// An alert ([`alert`](crate::alert)); also what GPUI's `window.prompt` shows.
    Alert,
    /// An action sheet ([`action_sheet`](crate::action_sheet)).
    ActionSheet,
    /// A date, time or date-and-time picker ([`pick_date`](crate::pick_date)).
    PickDate,
    /// The share sheet ([`share`](crate::share)).
    Share,
    /// Opening files ([`pick_files`](crate::pick_files)).
    PickFiles,
    /// Saving a file ([`save_file`](crate::save_file)).
    SaveFile,
    /// Picking photos and videos ([`pick_images`](crate::pick_images)).
    PickImages,
    /// A colour picker ([`pick_colour`](crate::pick_colour)).
    PickColour,
    /// File-type filters in the file pickers: where `Unsupported`, a picker shows every file.
    FileFilters,
}

impl Item {
    /// The item's stable name, as the example's `native-ui: <item> <result>` lines and the check table write it.
    pub fn name(self) -> &'static str {
        match self {
            Item::AppMenus => "app-menus",
            Item::PopupMenu => "popup-menu",
            Item::ContextMenu => "context-menu",
            Item::Alert => "alert",
            Item::ActionSheet => "action-sheet",
            Item::PickDate => "pick-date",
            Item::Share => "share",
            Item::PickFiles => "pick-files",
            Item::SaveFile => "save-file",
            Item::PickImages => "pick-images",
            Item::PickColour => "pick-colour",
            Item::FileFilters => "file-filters",
        }
    }
}

/// Who draws an item on this target.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum Route {
    /// The OS's own UI.
    Native,
    /// A parallax-widgets stand-in, inside the window.
    Fallback,
    /// Nothing yet: the call answers [`Error::Unavailable`].
    Unsupported,
}

/// A run-time condition a row needs besides its target (a browser feature, the window's title bar). Rows that need
/// one sit above the same item and target's `Always` row, which is the answer when the probe fails. To add a probe:
/// a variant and its arm in `holds`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Probe {
    Always,
    /// The browser's inputs have `showPicker()` (date, time and colour pickers opened from code).
    ShowPicker,
    /// The browser has `navigator.share` (Chromium on Windows, macOS, ChromeOS and Android; Safari; not Firefox
    /// on desktops).
    WebShare,
    /// The window draws its own title bar (GPUI's `appears_transparent` on Windows): no room for the OS menu bar.
    /// Holds only for a call that names its window.
    CustomTitleBar,
    /// UIKit shows the main menu as a menu bar: an iPad (an iPhone only lists its shortcuts).
    MenuBar,
}

#[cfg_attr(not(windows), allow(unused_variables))]
fn holds(probe: Probe, window: Option<&Window>) -> bool {
    match probe {
        Probe::Always => true,
        #[cfg(windows)]
        Probe::CustomTitleBar => window.is_some_and(crate::win32::custom_title_bar),
        // Only Windows' rows name this probe.
        #[cfg(not(windows))]
        Probe::CustomTitleBar => false,
        #[cfg(target_os = "ios")]
        Probe::MenuBar => crate::ios::has_menu_bar(),
        // Only iOS's rows name this probe.
        #[cfg(not(target_os = "ios"))]
        Probe::MenuBar => false,
        #[cfg(target_family = "wasm")]
        Probe::ShowPicker => crate::web::has_show_picker(),
        #[cfg(target_family = "wasm")]
        Probe::WebShare => crate::web::has_share(),
        // Only the web's rows name these probes.
        #[cfg(not(target_family = "wasm"))]
        Probe::ShowPicker | Probe::WebShare => false,
    }
}

use Item::*;
use Probe::{Always, CustomTitleBar, MenuBar, ShowPicker, WebShare};
use Route::{Fallback, Native, Unsupported};
use Target::{Android, Ios, Linux, MacOs, Web, Windows};

/// (item, target, probe, route): the first row whose item, target and probe match wins; every item has an `Always`
/// row per target. A target that gains an OS's native UI for an item flips its row to `Native` (and native.rs points
/// at the module that shows it); docs/native-ui-routes.md shows the table per target.
const ROUTES: &[(Item, Target, Probe, Route)] = &[
    // macOS: menu bar, NSAlert and the panels are upstream GPUI's; menus, date, share and colour are macos.rs.
    (AppMenus, MacOs, Always, Native),
    (PopupMenu, MacOs, Always, Native),
    (ContextMenu, MacOs, Always, Native),
    (Alert, MacOs, Always, Native),
    (ActionSheet, MacOs, Always, Native),
    (PickDate, MacOs, Always, Native),
    (Share, MacOs, Always, Native),
    (PickFiles, MacOs, Always, Native),
    (SaveFile, MacOs, Always, Native),
    (PickImages, MacOs, Always, Native),
    (PickColour, MacOs, Always, Native),
    (FileFilters, MacOs, Always, Native),
    // Windows: TaskDialog and the file dialogs are upstream GPUI's; menus, the menu bar, the colour dialog and the
    // share window are win32.rs's. A window with its own title bar has no room for the menu bar.
    (AppMenus, Windows, CustomTitleBar, Fallback),
    (AppMenus, Windows, Always, Native),
    (PopupMenu, Windows, Always, Native),
    (ContextMenu, Windows, Always, Native),
    (Alert, Windows, Always, Native),
    (ActionSheet, Windows, Always, Native),
    (PickDate, Windows, Always, Fallback),
    (Share, Windows, Always, Native),
    (PickFiles, Windows, Always, Native),
    (SaveFile, Windows, Always, Native),
    (PickImages, Windows, Always, Native),
    (PickColour, Windows, Always, Native),
    (FileFilters, Windows, Always, Native),
    // Linux: the portal's file chooser is the only OS UI (GTK is not linked); everything else is a widget.
    (AppMenus, Linux, Always, Fallback),
    (PopupMenu, Linux, Always, Fallback),
    (ContextMenu, Linux, Always, Fallback),
    (Alert, Linux, Always, Fallback),
    (ActionSheet, Linux, Always, Fallback),
    (PickDate, Linux, Always, Fallback),
    (Share, Linux, Always, Fallback),
    (PickFiles, Linux, Always, Native),
    (SaveFile, Linux, Always, Native),
    (PickImages, Linux, Always, Native),
    (PickColour, Linux, Always, Fallback),
    (FileFilters, Linux, Always, Native),
    // The web (web.rs): a file input, `showSaveFilePicker` or `<a download>`; `showPicker()` and `navigator.share`
    // where the browser has them, else the widgets.
    (AppMenus, Web, Always, Fallback),
    (PopupMenu, Web, Always, Fallback),
    (ContextMenu, Web, Always, Fallback),
    (Alert, Web, Always, Fallback),
    (ActionSheet, Web, Always, Fallback),
    (PickDate, Web, ShowPicker, Native),
    (PickDate, Web, Always, Fallback),
    (Share, Web, WebShare, Native),
    (Share, Web, Always, Fallback),
    (PickFiles, Web, Always, Native),
    (SaveFile, Web, Always, Native),
    (PickImages, Web, Always, Native),
    (PickColour, Web, ShowPicker, Native),
    (PickColour, Web, Always, Fallback),
    (FileFilters, Web, Always, Native),
    // iOS: the alert, file pickers and iPad menu bar are the fork's (patches 0129-0131); menus, action sheets,
    // date, share, photos and colour are this crate's Swift and Objective-C (ios.rs). An iPhone has no menu bar.
    (AppMenus, Ios, MenuBar, Native),
    (AppMenus, Ios, Always, Unsupported),
    (PopupMenu, Ios, Always, Native),
    (ContextMenu, Ios, Always, Native),
    (Alert, Ios, Always, Native),
    (ActionSheet, Ios, Always, Native),
    (PickDate, Ios, Always, Native),
    (Share, Ios, Always, Native),
    (PickFiles, Ios, Always, Native),
    (SaveFile, Ios, Always, Native),
    (PickImages, Ios, Always, Native),
    (PickColour, Ios, Always, Native),
    (FileFilters, Ios, Always, Native),
    // Android: no app menu bar on phones; parallax-android fills GPUI's prompt and file prompts (AlertDialog, the
    // storage access framework); the rest is this crate's Java (android.rs).
    (AppMenus, Android, Always, Unsupported),
    (PopupMenu, Android, Always, Native),
    (ContextMenu, Android, Always, Native),
    (Alert, Android, Always, Native),
    (ActionSheet, Android, Always, Native),
    (PickDate, Android, Always, Native),
    (Share, Android, Always, Native),
    (PickFiles, Android, Always, Native),
    (SaveFile, Android, Always, Native),
    (PickImages, Android, Always, Native),
    (PickColour, Android, Always, Fallback),
    (FileFilters, Android, Always, Native),
];

/// Who draws `item` on this target, now (a probe may read the browser). Probes about a window (its title bar) do
/// not hold here: an item shown in a window is decided per window when it is shown.
pub fn route(item: Item) -> Route {
    route_on(item, CURRENT_TARGET, None)
}

/// `item`'s route on `target`, in `window` when one is named; `None` (a target Parallax has no backend for) has
/// none.
pub(crate) fn route_on(item: Item, target: Option<Target>, window: Option<&Window>) -> Route {
    ROUTES
        .iter()
        .find(|(i, t, probe, _)| *i == item && Some(*t) == target && holds(*probe, window))
        .map_or(Unsupported, |(.., route)| *route)
}

/// Who shows an item that can be shown.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Drawn {
    Native,
    Fallback,
}

/// Who shows `item` in `window`, or the error its call answers when nobody can.
pub(crate) fn require(item: Item, window: &Window) -> Result<Drawn, Error> {
    match route_on(item, CURRENT_TARGET, Some(window)) {
        Native => Ok(Drawn::Native),
        Fallback => Ok(Drawn::Fallback),
        Unsupported => Err(Error::Unavailable {
            reason: format!(
                "no native {} and no fallback on {} yet",
                item.name(),
                CURRENT_TARGET.map_or("this target".into(), |target| format!("{target:?}"))
            ),
        }),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const TARGETS: [Target; 6] = [MacOs, Windows, Linux, Web, Ios, Android];
    const ITEMS: [Item; 12] = [
        AppMenus,
        PopupMenu,
        ContextMenu,
        Alert,
        ActionSheet,
        PickDate,
        Share,
        PickFiles,
        SaveFile,
        PickImages,
        PickColour,
        FileFilters,
    ];

    #[test]
    fn every_item_has_one_always_row_per_target() {
        for item in ITEMS {
            for target in TARGETS {
                let rows = ROUTES
                    .iter()
                    .filter(|(i, t, p, _)| *i == item && *t == target && *p == Always)
                    .count();
                assert_eq!(rows, 1, "{item:?} on {target:?}");
            }
        }
    }

    /// The example's check table names each item's route per target (which rows run where): it must be this table.
    #[test]
    fn the_check_table_has_these_routes() {
        let table: serde_json::Value =
            serde_json::from_str(include_str!("../example/checks/expected.json"))
                .expect("the check table is JSON");
        let names = [
            (MacOs, "macos"),
            (Windows, "windows"),
            (Linux, "linux"),
            (Web, "web"),
            (Ios, "ios"),
            (Android, "android"),
        ];
        for item in ITEMS {
            for (target, name) in names {
                let want = match route_on(item, Some(target), None) {
                    Native => "native",
                    Fallback => "fallback",
                    Unsupported => "unsupported",
                };
                assert_eq!(
                    table["routes"][item.name()][name],
                    want,
                    "checks/expected.json routes.{}.{name}",
                    item.name()
                );
            }
        }
    }

    /// The file pickers have no widget stand-in (their calls take no `Fallback` arm): a `Fallback` row for them
    /// would need one first.
    #[test]
    fn no_fallback_file_pickers() {
        for item in [PickFiles, SaveFile, PickImages] {
            let fallback = ROUTES
                .iter()
                .find(|(i, _, _, route)| *i == item && *route == Fallback);
            assert_eq!(fallback, None, "{item:?}");
        }
    }

    #[test]
    fn route_rows() {
        // (item, target, route): one row per kind of answer.
        let cases = [
            (Alert, Some(MacOs), Native),
            (Alert, Some(Linux), Fallback),
            (PickFiles, Some(Linux), Native),
            (PickFiles, Some(Web), Native),
            // A probe that fails (always on the host): the item's `Always` row.
            (Share, Some(Web), Fallback),
            (AppMenus, Some(Android), Unsupported),
            // The iPad probe fails on the host: an iPhone's answer.
            (AppMenus, Some(Ios), Unsupported),
            // A window probe without a window: the `Always` row (Windows' menu bar in a system title bar).
            (AppMenus, Some(Windows), Native),
            (Alert, None, Unsupported),
        ];
        for (item, target, want) in cases {
            assert_eq!(route_on(item, target, None), want, "{item:?} on {target:?}");
        }
    }
}
