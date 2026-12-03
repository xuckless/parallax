//! Menus: a popup menu at a point, an element's context menu, and the app's menu bar.

use std::rc::Rc;

use parallax::gpui::{
    AnyElement, App, Global, HitboxBehavior, IntoElement, LongPressEvent, Menu, MenuItem,
    MouseButton, OwnedMenu, OwnedMenuItem, ParentElement, Pixels, Point, RenderOnce, SharedString,
    Task, TouchPhase, Window, canvas, div, prelude::*,
};

use crate::fallback;
#[cfg(windows)]
use crate::pending::Outcome;
use crate::pending::{self, Answer};
use crate::route::{Drawn, require};
use crate::{Error, Item, Route, route};

/// Names a menu row: what [`popup_menu`] answers and a context menu's `on_select` gets.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct MenuItemId(SharedString);

impl MenuItemId {
    /// The id as text.
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl<T: Into<SharedString>> From<T> for MenuItemId {
    fn from(id: T) -> Self {
        Self(id.into())
    }
}

/// What a row is.
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum RowKind {
    Choice {
        id: MenuItemId,
        enabled: bool,
        checked: Option<bool>,
        destructive: bool,
    },
    Separator,
    Submenu(Vec<NativeMenuItem>),
}

/// One row of a popup or context menu.
#[derive(Clone, Debug, PartialEq)]
pub struct NativeMenuItem {
    pub(crate) label: SharedString,
    pub(crate) kind: RowKind,
}

impl NativeMenuItem {
    /// A row the person can choose; choosing it answers `id`.
    pub fn new(id: impl Into<MenuItemId>, label: impl Into<SharedString>) -> Self {
        Self {
            label: label.into(),
            kind: RowKind::Choice {
                id: id.into(),
                enabled: true,
                checked: None,
                destructive: false,
            },
        }
    }

    /// A line between groups of rows.
    pub fn separator() -> Self {
        Self {
            label: SharedString::default(),
            kind: RowKind::Separator,
        }
    }

    /// A row opening a submenu of `items`.
    pub fn submenu(label: impl Into<SharedString>, items: Vec<NativeMenuItem>) -> Self {
        Self {
            label: label.into(),
            kind: RowKind::Submenu(items),
        }
    }

    /// Greys the row out; it cannot be chosen.
    pub fn disabled(mut self, disabled: bool) -> Self {
        if let RowKind::Choice { enabled, .. } = &mut self.kind {
            *enabled = !disabled;
        }
        self
    }

    /// Shows a check mark (`true`) or room for one (`false`).
    pub fn checked(mut self, value: bool) -> Self {
        if let RowKind::Choice { checked, .. } = &mut self.kind {
            *checked = Some(value);
        }
        self
    }

    /// Marks the row as deleting or discarding (red where the OS has a destructive style).
    pub fn destructive(mut self) -> Self {
        if let RowKind::Choice { destructive, .. } = &mut self.kind {
            *destructive = true;
        }
        self
    }
}

/// Shows a menu of `items` at `position` (window coordinates). Answers the chosen row's id, or `None` when the
/// person dismissed it.
pub fn popup_menu(
    window: &mut Window,
    cx: &mut App,
    position: Point<Pixels>,
    items: Vec<NativeMenuItem>,
) -> Task<Result<Option<MenuItemId>, Error>> {
    // Native on iOS (UIEditMenuInteraction), macOS (NSMenu), Windows (TrackPopupMenuEx) and Android (PopupMenu on
    // a 1×1 anchor).
    let drawn = match require(Item::PopupMenu, window) {
        Ok(drawn) => drawn,
        Err(error) => return Task::ready(Err(error)),
    };
    pending::present(
        window,
        cx,
        Item::PopupMenu,
        move |token, window, cx| match drawn {
            #[cfg(target_os = "ios")]
            Drawn::Native => crate::ios::popup_menu(token, window, position, &items),
            #[cfg(target_os = "macos")]
            Drawn::Native => crate::macos::popup_menu(token, window, cx, position, items),
            #[cfg(windows)]
            Drawn::Native => {
                crate::win32::popup_menu(token, window, cx, position, items, |chosen| {
                    chosen.map_or(Outcome::Cancelled, |id| Outcome::Done(Answer::MenuItem(id)))
                })
            }
            #[cfg(not(any(target_os = "ios", target_os = "macos", windows)))]
            Drawn::Native => crate::android::popup_menu(window, token, position, &items),
            Drawn::Fallback => fallback::open_menu(window, cx, token, position, items),
        },
        |answer| match answer {
            Answer::MenuItem(id) => Some(Some(id)),
            _ => None,
        },
        None,
    )
}

/// Rows as react-native-menu's action dictionaries (its JavaScript `MenuAction`: `id`, `title`, `attributes`,
/// `state`, `subactions`, `displayInline`), which its iOS `RCTMenuAction` turns into UIKit menu elements. A level
/// with separators becomes inline groups (react-native-menu's `displayInline`), as UIKit draws a line between them.
#[cfg_attr(not(any(target_os = "ios", test)), allow(dead_code))]
pub(crate) fn rn_menu_actions(items: &[NativeMenuItem]) -> serde_json::Value {
    use serde_json::json;
    let action = |item: &NativeMenuItem| match &item.kind {
        RowKind::Choice {
            id,
            enabled,
            checked,
            destructive,
        } => {
            let mut action = json!({
                "id": id.as_str(),
                "title": item.label.as_ref(),
                "attributes": { "disabled": !enabled, "destructive": destructive },
            });
            if let Some(on) = checked {
                action["state"] = json!(if *on { "on" } else { "off" });
            }
            action
        }
        RowKind::Submenu(children) => {
            json!({ "title": item.label.as_ref(), "subactions": rn_menu_actions(children) })
        }
        RowKind::Separator => json!(null),
    };
    let separated = items.iter().any(|item| item.kind == RowKind::Separator);
    let groups = items
        .split(|item| item.kind == RowKind::Separator)
        .filter(|group| !group.is_empty());
    match separated {
        false => items.iter().map(action).collect(),
        true => groups
            .map(|group| {
                json!({
                    "title": "",
                    "displayInline": true,
                    "subactions": group.iter().map(action).collect::<Vec<_>>(),
                })
            })
            .collect(),
    }
}

pub(crate) type Rows = Rc<dyn Fn(&mut Window, &mut App) -> Vec<NativeMenuItem>>;
pub(crate) type OnSelect = Rc<dyn Fn(&MenuItemId, &mut Window, &mut App)>;

/// Gives any element a context menu.
pub trait NativeContextMenuExt: IntoElement + Sized {
    /// Opens a menu of `items` (built when it opens) on the platform's context-menu gesture over this element:
    /// a right click, a long press, Shift+F10 or the Menu key in the fallback. `on_select` gets the chosen row's id.
    fn native_context_menu(
        self,
        id: impl Into<SharedString>,
        items: impl Fn(&mut Window, &mut App) -> Vec<NativeMenuItem> + 'static,
        on_select: impl Fn(&MenuItemId, &mut Window, &mut App) + 'static,
    ) -> NativeContextMenu {
        NativeContextMenu {
            id: id.into(),
            child: self.into_any_element(),
            items: Rc::new(items),
            on_select: Rc::new(on_select),
        }
    }
}

impl<E: IntoElement> NativeContextMenuExt for E {}

/// An element with a context menu ([`NativeContextMenuExt::native_context_menu`]).
#[derive(IntoElement)]
pub struct NativeContextMenu {
    id: SharedString,
    child: AnyElement,
    items: Rows,
    on_select: OnSelect,
}

impl RenderOnce for NativeContextMenu {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        match route(Item::ContextMenu) {
            Route::Native => {
                // The OS menu through `popup_menu` at the press: a right click, or GPUI's long press claimed as
                // parallax-widgets' ContextMenu claims it (its hitbox's listener goes in before the children's,
                // so an inner context menu or text field claims first). iOS shows UIEditMenuInteraction there, Android its
                // PopupMenu (react-native-menu opens on a long press).
                let open = {
                    let (items, on_select) = (self.items, self.on_select);
                    Rc::new(
                        move |at: Point<Pixels>, window: &mut Window, cx: &mut App| {
                            let rows = items(window, cx);
                            let chosen = popup_menu(window, cx, at, rows);
                            let on_select = on_select.clone();
                            let handle = window.window_handle();
                            cx.spawn(async move |cx| {
                                if let Ok(Some(id)) = chosen.await {
                                    let _ = handle
                                        .update(cx, |_, window, cx| on_select(&id, window, cx));
                                }
                            })
                            .detach();
                        },
                    )
                };
                let touch = open.clone();
                div()
                    .id(self.id)
                    .relative()
                    .child(
                        canvas(
                            |bounds, window, _| {
                                window.insert_hitbox(bounds, HitboxBehavior::Normal)
                            },
                            move |_, hitbox, window, _| {
                                window.on_mouse_event(
                                    move |event: &LongPressEvent, phase, window, cx| {
                                        // Hovered, not just inside: a dialog covering the element has the press.
                                        if phase.bubble()
                                            && event.phase == TouchPhase::Started
                                            && hitbox.is_hovered(window)
                                            && !window.default_prevented()
                                        {
                                            window.prevent_default();
                                            touch(event.position, window, cx);
                                        }
                                    },
                                );
                            },
                        )
                        .absolute()
                        .top_0()
                        .left_0()
                        .size_full(),
                    )
                    .child(self.child)
                    .on_mouse_down(MouseButton::Right, move |event, window, cx| {
                        open(event.position, window, cx)
                    })
                    .into_any_element()
            }
            Route::Fallback => {
                fallback::context_menu(self.id, self.child, self.items, self.on_select, window, cx)
            }
            Route::Unsupported => self.child,
        }
    }
}

/// The app's menus as last set, for the menu bar; `generation` counts the sets, so a window's OS menu bar is
/// rebuilt only when they change.
pub(crate) struct AppMenus {
    pub(crate) menus: Vec<OwnedMenu>,
    pub(crate) generation: u64,
}

impl Global for AppMenus {}

/// Sets the app's menu bar: the OS's on macOS (upstream GPUI) and, through [`AppMenuBar`], on Windows (an `HMENU` on
/// each window that places it), and [`AppMenuBar`]'s rows where the route is `Fallback`. Call it again to change
/// the menus.
pub fn set_app_menus(cx: &mut App, menus: Vec<Menu>) {
    let owned: Vec<OwnedMenu> = menus.into_iter().map(Menu::owned).collect();
    cx.set_menus(owned.iter().map(to_menu));
    let generation = cx
        .try_global::<AppMenus>()
        .map_or(0, |menus| menus.generation + 1);
    cx.set_global(AppMenus {
        menus: owned,
        generation,
    });
    cx.refresh_windows();
}

/// GPUI takes menus by value and keeps owned copies; this rebuilds one from a copy.
fn to_menu(menu: &OwnedMenu) -> Menu {
    Menu::new(menu.name.clone())
        .disabled(menu.disabled)
        .items(menu.items.iter().map(|item| match item {
            OwnedMenuItem::Separator => MenuItem::Separator,
            OwnedMenuItem::Submenu(submenu) => MenuItem::Submenu(to_menu(submenu)),
            OwnedMenuItem::SystemMenu(os) => MenuItem::os_submenu(os.name.clone(), os.menu_type),
            OwnedMenuItem::Action {
                name,
                action,
                os_action,
                checked,
                disabled,
            } => MenuItem::Action {
                name: name.clone().into(),
                action: action.boxed_clone(),
                os_action: *os_action,
                checked: *checked,
                disabled: *disabled,
            },
        }))
}

/// The app's menu bar inside the window, where the OS has none for it (the `AppMenus` route is `Fallback`): a row
/// of menu buttons from [`set_app_menus`] (Radix's Menubar). On Windows it puts the OS menu bar on its window
/// instead (a window with its own title bar gets the row); elsewhere it draws nothing, so an app can place it
/// unconditionally above its content.
#[derive(IntoElement, Default)]
pub struct AppMenuBar;

impl AppMenuBar {
    /// The menu bar.
    pub fn new() -> Self {
        Self
    }
}

impl RenderOnce for AppMenuBar {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        match (require(Item::AppMenus, window), cx.try_global::<AppMenus>()) {
            (Ok(Drawn::Fallback), Some(menus)) => fallback::menu_bar(&menus.menus),
            // macOS's bar is upstream GPUI's; Windows' goes on this window.
            #[cfg(windows)]
            (Ok(Drawn::Native), Some(_)) => {
                if let Err(error) = crate::win32::menu_bar(window, cx) {
                    log::error!("native-ui: the Windows menu bar: {error}");
                }
                div().into_any_element()
            }
            (Ok(Drawn::Native), _) | (Ok(Drawn::Fallback), None) | (Err(_), _) => {
                div().into_any_element()
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    /// Rows as react-native-menu's `MenuAction`s (its src/types.ts), what RCTMenuItem.swift reads.
    #[test]
    fn rn_menu_action_rows() {
        // (name, rows, actions)
        let rows = [
            (
                "a plain row",
                vec![NativeMenuItem::new("copy", "Copy")],
                json!([{"id": "copy", "title": "Copy", "attributes": {"disabled": false, "destructive": false}}]),
            ),
            (
                "checked, disabled and destructive",
                vec![
                    NativeMenuItem::new("wrap", "Wrap").checked(true),
                    NativeMenuItem::new("ruler", "Ruler")
                        .checked(false)
                        .disabled(true),
                    NativeMenuItem::new("delete", "Delete").destructive(),
                ],
                json!([
                    {"id": "wrap", "title": "Wrap", "attributes": {"disabled": false, "destructive": false}, "state": "on"},
                    {"id": "ruler", "title": "Ruler", "attributes": {"disabled": true, "destructive": false}, "state": "off"},
                    {"id": "delete", "title": "Delete", "attributes": {"disabled": false, "destructive": true}},
                ]),
            ),
            (
                "a submenu has subactions",
                vec![NativeMenuItem::submenu(
                    "Share",
                    vec![NativeMenuItem::new("mail", "Mail")],
                )],
                json!([{"title": "Share", "subactions": [
                    {"id": "mail", "title": "Mail", "attributes": {"disabled": false, "destructive": false}}]}]),
            ),
            (
                "separators make inline groups, empty ones dropped",
                vec![
                    NativeMenuItem::separator(),
                    NativeMenuItem::new("a", "A"),
                    NativeMenuItem::separator(),
                    NativeMenuItem::separator(),
                    NativeMenuItem::new("b", "B"),
                ],
                json!([
                    {"title": "", "displayInline": true, "subactions": [
                        {"id": "a", "title": "A", "attributes": {"disabled": false, "destructive": false}}]},
                    {"title": "", "displayInline": true, "subactions": [
                        {"id": "b", "title": "B", "attributes": {"disabled": false, "destructive": false}}]},
                ]),
            ),
        ];
        for (name, items, want) in rows {
            assert_eq!(rn_menu_actions(&items), want, "{name}");
        }
    }
}
