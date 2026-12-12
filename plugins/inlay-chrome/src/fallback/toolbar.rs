//! `toolbar`: one Parallax floating toolbar per group, side by side. A prominent group's buttons are the primary
//! ones (and take `tint`); an item with no icon shows its title.

use parallax::gpui::{
    AnyElement, App, IntoElement, ParentElement as _, SharedString, Styled as _, Window, div,
    prelude::FluentBuilder as _, px,
};
use parallax::widgets as w;
use parallax_inlay::{Emit, path_icon};

use crate::generated::{Toolbar, ToolbarEvent};

pub(crate) fn toolbar(
    props: &Toolbar,
    label: Option<&SharedString>,
    emit: Emit<ToolbarEvent>,
    _: &mut Window,
    _: &mut App,
) -> Option<AnyElement> {
    let capsules = div()
        .flex()
        .gap(px(8.))
        .children(props.groups.iter().enumerate().map(|(group, capsule)| {
            let buttons = capsule.items.iter().map(|item| {
                let emit = emit.clone();
                let id = item.id.clone();
                let mut button = w::Button::new(item.id.clone())
                    .variant(match capsule.prominent {
                        true => w::ButtonVariant::Primary,
                        false => w::ButtonVariant::Ghost,
                    })
                    .accessibility_label(item.title.clone())
                    .disabled(!item.enabled)
                    .on_click(move |_, window, cx| {
                        emit(ToolbarEvent::Pressed(id.clone()), window, cx);
                    });
                button = match &item.icon {
                    Some(icon) => button.icon(path_icon(&icon.path, px(20.))),
                    None => button.label(item.title.clone()),
                };
                if let Some(tint) = props.tint.filter(|_| capsule.prominent) {
                    button = button.part(w::ButtonPart::Surface, |s| s.bg(tint));
                }
                button
            });
            w::FloatingToolbar::new(SharedString::from(format!("toolbar-{group}")))
                .buttons(buttons)
                .when_some(label.cloned(), |c, label| c.accessibility_label(label))
        }));
    Some(capsules.into_any_element())
}
