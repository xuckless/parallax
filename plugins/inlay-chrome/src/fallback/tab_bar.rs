//! `tab_bar`: Parallax's tab bar, controlled by `selected_item_id`.
//!
//! `minimized` is not drawn: the bar has no collapsed form, and the OS look that shrinks it is Apple's.

use parallax::gpui::{
    AnyElement, App, IntoElement, SharedString, Styled as _, Window, prelude::FluentBuilder as _,
    px,
};
use parallax::widgets as w;
use parallax_inlay::SendEventToApp;

use crate::generated::{TabBar, TabBarEvent};

pub(crate) fn tab_bar(
    props: &TabBar,
    accessibility_label: Option<&SharedString>,
    send_event: SendEventToApp<TabBarEvent>,
    _: &mut Window,
    _: &mut App,
) -> Option<AnyElement> {
    let selected = props
        .items
        .iter()
        .position(|item| item.id == props.selected_item_id);
    let ids: Vec<_> = props.items.iter().map(|item| item.id.clone()).collect();
    let items = props.items.iter().map(|item| {
        let mut tab = w::TabBarItem::new(item.title.clone()).disabled(!item.enabled);
        if let Some(icon) = &item.icon {
            tab = tab.icon(icon.draw_svg_path(px(24.)));
        }
        if let Some(badge) = &item.badge_text {
            tab = tab.badge(badge.clone()).badge_label(badge.clone());
        }
        tab
    });
    let mut bar = w::TabBar::new("tab-bar")
        .items(items)
        .selected(selected)
        .when_some(accessibility_label.cloned(), |c, label| {
            c.accessibility_label(label)
        })
        // The bar sits in an element the app placed; the room under it is the app's `bottom_inset`.
        .safe_area(false)
        .pb(px(props.bottom_inset as f32))
        .on_select(move |index, window, cx| {
            let Some(id) = ids.get(index).cloned() else {
                return;
            };
            // The widget calls this for the selected item too: that is `selected_item_pressed_again`.
            let event = match Some(index) == selected {
                true => TabBarEvent::SelectedItemPressedAgain(id),
                false => TabBarEvent::ItemSelected(id),
            };
            send_event(event, window, cx);
        });
    if let Some(tint) = props.tint_color {
        bar = bar.part(w::TabBarPart::Indicator, |s| s.bg(tint));
    }
    Some(bar.into_any_element())
}
