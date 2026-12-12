//! `menu_button`: a button that opens Parallax's menu; a row's `id` is what `chosen` carries.

use parallax::gpui::{
    AnyElement, App, IntoElement, SharedString, Window, prelude::FluentBuilder as _, px,
};
use parallax::widgets as w;
use parallax::widgets::MenuBuilder as _;
use parallax_inlay::{Emit, path_icon};

use crate::generated::{MenuButton, MenuButtonEvent};

pub(crate) fn menu_button(
    props: &MenuButton,
    label: Option<&SharedString>,
    emit: Emit<MenuButtonEvent>,
    _: &mut Window,
    _: &mut App,
) -> Option<AnyElement> {
    let mut trigger = w::Button::new("menu-trigger")
        .label(props.title.clone())
        .when_some(label.cloned(), |c, label| c.accessibility_label(label))
        .disabled(!props.enabled);
    if let Some(icon) = &props.icon {
        trigger = trigger.icon(path_icon(&icon.path, px(18.)));
    }
    let rows = props.items.iter().map(|row| {
        let (id, emit) = (row.id.clone(), emit.clone());
        // A check mark only where the row is checked.
        let item = if row.checked {
            w::MenuItem::checkbox(row.title.clone(), true)
        } else {
            w::MenuItem::new(row.title.clone())
        };
        let mut item = item
            .disabled(!row.enabled)
            .on_select(move |window, cx| emit(MenuButtonEvent::Chosen(id.clone()), window, cx));
        if row.destructive {
            item = item.danger();
        }
        if let Some(icon) = row.icon.clone() {
            item = item.leading(move |_, _| path_icon(&icon.path, px(16.)));
        }
        item
    });
    let menu = w::DropdownMenu::new("menu").trigger(trigger).items(rows);
    Some(menu.into_any_element())
}
