//! `menu_button`: a button that opens Parallax's menu; a row's `id` is what `item_chosen` carries.

use parallax::gpui::{
    AnyElement, App, IntoElement, SharedString, Window, prelude::FluentBuilder as _, px,
};
use parallax::widgets as w;
use parallax::widgets::MenuBuilder as _;
use parallax_inlay::SendEventToApp;

use crate::generated::{MenuButton, MenuButtonEvent};

pub(crate) fn menu_button(
    props: &MenuButton,
    accessibility_label: Option<&SharedString>,
    send_event: SendEventToApp<MenuButtonEvent>,
    _: &mut Window,
    _: &mut App,
) -> Option<AnyElement> {
    let mut trigger = w::Button::new("menu-trigger")
        .label(props.title.clone())
        .when_some(accessibility_label.cloned(), |c, label| {
            c.accessibility_label(label)
        })
        .disabled(!props.enabled);
    if let Some(icon) = &props.icon {
        trigger = trigger.icon(icon.draw_svg_path(px(18.)));
    }
    let rows = props.items.iter().map(|row| {
        let (id, send_event) = (row.id.clone(), send_event.clone());
        // A check mark only where the row is checked.
        let item = if row.checked {
            w::MenuItem::checkbox(row.title.clone(), true)
        } else {
            w::MenuItem::new(row.title.clone())
        };
        let mut item = item.disabled(!row.enabled).on_select(move |window, cx| {
            send_event(MenuButtonEvent::ItemChosen(id.clone()), window, cx)
        });
        if row.destructive {
            item = item.danger();
        }
        if let Some(icon) = row.icon.clone() {
            item = item.leading(move |_, _| icon.draw_svg_path(px(16.)));
        }
        item
    });
    let menu = w::DropdownMenu::new("menu").trigger(trigger).items(rows);
    Some(menu.into_any_element())
}
