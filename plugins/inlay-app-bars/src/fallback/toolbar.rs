//! `toolbar`: one Parallax floating toolbar per group, side by side. An accent-filled group's buttons are the primary
//! ones (and take `tint_color`); an item with no icon shows its title.

use parallax::gpui::{
    AnyElement, App, IntoElement, ParentElement as _, SharedString, Styled as _, Window, div,
    prelude::FluentBuilder as _, px,
};
use parallax::widgets as w;
use parallax_inlay::SendEventToApp;

use crate::generated::{Toolbar, ToolbarEvent};

pub(crate) fn toolbar(
    props: &Toolbar,
    accessibility_label: Option<&SharedString>,
    send_event: SendEventToApp<ToolbarEvent>,
    _: &mut Window,
    _: &mut App,
) -> Option<AnyElement> {
    let capsules = div()
        .flex()
        .gap(px(8.))
        .children(
            props
                .item_groups
                .iter()
                .enumerate()
                .map(|(group, capsule)| {
                    let buttons = capsule.items.iter().map(|item| {
                        let send_event = send_event.clone();
                        let id = item.id.clone();
                        let mut button = w::Button::new(item.id.clone())
                            .variant(match capsule.accent_filled {
                                true => w::ButtonVariant::Primary,
                                false => w::ButtonVariant::Ghost,
                            })
                            .accessibility_label(item.title.clone())
                            .disabled(!item.enabled)
                            .on_click(move |_, window, cx| {
                                send_event(ToolbarEvent::ItemPressed(id.clone()), window, cx);
                            });
                        button = match &item.icon {
                            Some(icon) => button.icon(icon.draw_svg_path(px(20.))),
                            None => button.label(item.title.clone()),
                        };
                        if let Some(tint) = props.tint_color.filter(|_| capsule.accent_filled) {
                            button = button.part(w::ButtonPart::Surface, |s| s.bg(tint));
                        }
                        button
                    });
                    w::FloatingToolbar::new(SharedString::from(format!("toolbar-{group}")))
                        .buttons(buttons)
                        .when_some(accessibility_label.cloned(), |c, label| {
                            c.accessibility_label(label)
                        })
                }),
        );
    Some(capsules.into_any_element())
}
