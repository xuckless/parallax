//! Menus: a popup menu at a point, an element's context menu, and the app's menu bar.

use std::rc::Rc;

use parallax::gpui::{
    AnyElement, App, Global, IntoElement, Menu, MenuItem, MouseButton, OwnedMenu, OwnedMenuItem,
    ParentElement, Pixels, Point, RenderOnce, SharedString, Task, Window, div, prelude::*,
};

use crate::fallback;
use crate::pending::{self, Answer, Outcome};
use crate::route::{Drawn, require};
use crate::win32;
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
    // Native on Windows (TrackPopupMenuEx); the lanes that land NSMenu, PopupMenu and UIEditMenuInteraction add
    // their target to the native arm.
    let drawn = match require(Item::PopupMenu, window) {
        Ok(drawn) => drawn,
        Err(error) => return Task::ready(Err(error)),
    };
    pending::present(
        window,
        cx,
        Item::PopupMenu,
        move |token, window, cx| match drawn {
            Drawn::Native => win32::popup_menu(token, window, cx, position, items, |chosen| {
                chosen.map_or(Outcome::Cancelled, |id| Outcome::Done(Answer::MenuItem(id)))
            }),
            Drawn::Fallback => fallback::open_menu(window, cx, token, position, items),
        },
        |answer| match answer {
            Answer::MenuItem(id) => Some(Some(id)),
            _ => None,
        },
        None,
    )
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
                // The OS menu at the pointer through `popup_menu`; touch targets' lanes add their own trigger
                // (Android's long press, iOS's UIContextMenuInteraction).
                let (items, on_select) = (self.items, self.on_select);
                div()
                    .id(self.id)
                    .child(self.child)
                    .on_mouse_down(MouseButton::Right, move |event, window, cx| {
                        let rows = items(window, cx);
                        let chosen = popup_menu(window, cx, event.position, rows);
                        let on_select = on_select.clone();
                        let handle = window.window_handle();
                        cx.spawn(async move |cx| {
                            if let Ok(Some(id)) = chosen.await {
                                let _ =
                                    handle.update(cx, |_, window, cx| on_select(&id, window, cx));
                            }
                        })
                        .detach();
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
            (Ok(Drawn::Native), Some(_)) if cfg!(windows) => {
                if let Err(error) = win32::menu_bar(window, cx) {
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
