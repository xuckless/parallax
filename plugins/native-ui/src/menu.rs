//! Menus: a popup menu at a point, an element's context menu, and the app's menu bar.

use std::rc::Rc;

use parallax::gpui::{
    AnyElement, App, Global, HitboxBehavior, IntoElement, LongPressEvent, Menu, MenuItem,
    MouseButton, OwnedMenu, OwnedMenuItem, ParentElement, Pixels, Point, RenderOnce, SharedString,
    Task, TouchPhase, Window, canvas, div, prelude::*,
};

use crate::android;
use crate::fallback;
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
    // Native on Android (PopupMenu on a 1×1 anchor); the lanes that land NSMenu, TrackPopupMenuEx and
    // UIEditMenuInteraction add their target to the native arm.
    let drawn = match require(Item::PopupMenu) {
        Ok(drawn) => drawn,
        Err(error) => return Task::ready(Err(error)),
    };
    pending::present(
        window,
        cx,
        Item::PopupMenu,
        move |token, window, cx| match drawn {
            Drawn::Native => android::popup_menu(window, token, position, &items),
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
                // The OS menu at the pointer through `popup_menu`: a right click, or GPUI's long press on touch
                // (Android's PopupMenu after the long press, as react-native-menu opens on one). iOS's
                // UIContextMenuInteraction lane adds its own trigger.
                let (items, on_select) = (self.items, self.on_select);
                let open = Rc::new(
                    move |at: Point<Pixels>, window: &mut Window, cx: &mut App| {
                        let rows = items(window, cx);
                        let chosen = popup_menu(window, cx, at, rows);
                        let on_select = on_select.clone();
                        let handle = window.window_handle();
                        cx.spawn(async move |cx| {
                            if let Ok(Some(id)) = chosen.await {
                                let _ =
                                    handle.update(cx, |_, window, cx| on_select(&id, window, cx));
                            }
                        })
                        .detach();
                    },
                );
                let long_press = open.clone();
                div()
                    .id(self.id)
                    // First child, so its long-press listener goes in before the children's (GPUI bubbles last
                    // registered first): a context menu inside claims the press first, as widgets' ContextMenu does.
                    .child(
                        canvas(
                            |bounds, window, _| {
                                window.insert_hitbox(bounds, HitboxBehavior::Normal)
                            },
                            move |_, hitbox, window, _| {
                                let open = long_press.clone();
                                window.on_mouse_event(
                                    move |event: &LongPressEvent, phase, window, cx| {
                                        if phase.bubble()
                                            && event.phase == TouchPhase::Started
                                            && hitbox.is_hovered(window)
                                            && !window.default_prevented()
                                        {
                                            window.prevent_default();
                                            open(event.position, window, cx);
                                        }
                                    },
                                );
                            },
                        )
                        .absolute()
                        .size_full()
                        .top_0()
                        .left_0(),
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

/// The app's menus as last set, for the in-window menu bar.
pub(crate) struct AppMenus(pub(crate) Vec<OwnedMenu>);

impl Global for AppMenus {}

/// Sets the app's menu bar: the OS's on macOS (upstream GPUI), and [`AppMenuBar`]'s rows where the route is
/// `Fallback`. Call it again to change the menus.
pub fn set_app_menus(cx: &mut App, menus: Vec<Menu>) {
    let owned: Vec<OwnedMenu> = menus.into_iter().map(Menu::owned).collect();
    cx.set_menus(owned.iter().map(to_menu));
    cx.set_global(AppMenus(owned));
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
/// of menu buttons from [`set_app_menus`] (Radix's Menubar). Elsewhere it draws nothing, so an app can place it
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
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        match require(Item::AppMenus) {
            Ok(Drawn::Fallback) => match cx.try_global::<AppMenus>() {
                Some(AppMenus(menus)) => fallback::menu_bar(menus),
                None => div().into_any_element(),
            },
            Ok(Drawn::Native) | Err(_) => div().into_any_element(),
        }
    }
}
