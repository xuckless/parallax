//! The Lists screen: a grouped settings list (a row holding a switch, a row that is a switch, a plain row) in a scroll view, a card and
//! avatars, then a long virtual inbox with sticky section headers, pull to refresh, swipe actions, reordering and
//! type to find; scroll views and the inbox show scrollbars. What each
//! did shows in the live status `lists-status` (docs/examples-widgets.md).

use std::time::Duration;

use parallax::gpui::{
    AnyElement, AppContext as _, Context, Entity, FocusHandle, IntoElement, ParentElement as _,
    Role, SharedString, Styled as _, Window, accesskit::Live, div, prelude::*, px,
};
use parallax::parallax_widgets::{
    Accessory, ActiveTheme as _, Avatar, AvatarGroup, AvatarSize, AvatarStatus, Card, List,
    ListRow, ListSection, ListStyle, RowIndex, ScrollView, SelectionMode, SwipeAction, Switch,
    VirtualList, VirtualListEvent, VirtualListState,
};

use crate::{Demo, node, screens::column};

/// The inbox's pinned and other mail: (stable id, subject) per section.
type Mail = [Vec<(usize, SharedString)>; 2];

/// The Lists screen's state.
pub struct ListsScreen {
    /// The Bluetooth row's focus: the screen's first control.
    pub bluetooth: FocusHandle,
    airplane: bool,
    bluetooth_on: bool,
    inbox: Entity<VirtualListState>,
    mail: Mail,
    /// The reorderable favourites, in the user's order.
    favourites: Vec<SharedString>,
    refreshed: usize,
    last: SharedString,
}

/// How long the demo's refresh "loads".
const LOADING: Duration = Duration::from_millis(300);

impl ListsScreen {
    pub fn new(cx: &mut Context<Demo>) -> Self {
        let pinned = ["Welcome", "Release notes", "Team lunch"];
        let mail: Mail = [
            pinned
                .iter()
                .enumerate()
                .map(|(id, subject)| (id + 1, SharedString::from(*subject)))
                .collect(),
            (1..=500)
                .map(|n| (100 + n, SharedString::from(format!("Message {n}"))))
                .collect(),
        ];
        let rows = mail.clone().map(|section| section.len());
        let inbox = cx.new(|cx| {
            VirtualListState::new(rows, cx)
                .with_headers(true)
                .selection_mode(SelectionMode::Single)
        });
        cx.subscribe(&inbox, |demo, _, event, cx| {
            let lists = &mut demo.screens.lists;
            if let VirtualListEvent::Activate(ix) = event
                && let Some((_, subject)) = lists.mail[ix.section].get(ix.row)
            {
                lists.last = format!("Opened {subject}").into();
                cx.notify();
            }
        })
        .detach();
        Self {
            bluetooth: cx.focus_handle(),
            airplane: false,
            bluetooth_on: true,
            inbox,
            mail,
            favourites: ["Home", "Work", "Gym"].map(SharedString::from).to_vec(),
            refreshed: 0,
            last: "none".into(),
        }
    }
}

/// Records what the screen last did and redraws.
fn record(demo: &mut Demo, last: impl Into<SharedString>, cx: &mut Context<Demo>) {
    demo.screens.lists.last = last.into();
    cx.notify();
}

pub fn lists(demo: &Demo, _: &mut Window, cx: &mut Context<Demo>) -> AnyElement {
    let s = &demo.screens.lists;
    let gap = cx.theme().size.overlay_padding;
    let airplane = Switch::new("switch-airplane")
        .accessibility_id("switch-airplane")
        .accessibility_label("Airplane mode")
        .checked(s.airplane)
        .on_change({
            let demo = cx.entity().downgrade();
            move |on, _, _, cx| {
                demo.update(cx, |demo, cx| {
                    demo.screens.lists.airplane = on;
                    record(
                        demo,
                        if on {
                            "Airplane mode on"
                        } else {
                            "Airplane mode off"
                        },
                        cx,
                    );
                })
                .ok();
            }
        });
    let settings = List::new("lists-settings")
        .accessibility_id("lists-settings")
        .accessibility_label("Settings list")
        .list_style(ListStyle::InsetGrouped)
        .section(
            ListSection::new("section-connections")
                .header("Connections")
                .row(
                    ListRow::new("row-airplane")
                        .accessibility_id("row-airplane")
                        .title("Airplane mode")
                        .trailing(airplane),
                )
                .row(
                    ListRow::new("row-bluetooth")
                        .accessibility_id("row-bluetooth")
                        .title("Bluetooth")
                        .track_focus(&s.bluetooth)
                        .accessory(Accessory::Switch(s.bluetooth_on))
                        .on_click(cx.listener(|demo, _, _, cx| {
                            let on = !demo.screens.lists.bluetooth_on;
                            demo.screens.lists.bluetooth_on = on;
                            record(demo, if on { "Bluetooth on" } else { "Bluetooth off" }, cx);
                        })),
                ),
        )
        .section(
            ListSection::new("section-about")
                .header("About")
                .footer("Parallax, built on GPUI.")
                .row(
                    ListRow::new("row-model")
                        .accessibility_id("row-model")
                        .title("Model")
                        .subtitle("Parallax One"),
                ),
        );
    // After the inbox, so the rows above keep their Tab order.
    let favourites = List::new("lists-favourites")
        .accessibility_label("Favourites")
        .list_style(ListStyle::InsetGrouped)
        .section(
            ListSection::new("section-favourites")
                .header("Favourites")
                .rows(s.favourites.iter().map(|place| {
                    ListRow::new(SharedString::from(format!("fav-{place}")))
                        .accessibility_id(format!("fav-{}", place.to_lowercase()))
                        .title(place.clone())
                }))
                .on_reorder({
                    let demo = cx.entity().downgrade();
                    move |from, to, _, cx| {
                        demo.update(cx, |demo, cx| {
                            let places = &mut demo.screens.lists.favourites;
                            let place = places.remove(from);
                            places.insert(to, place.clone());
                            record(demo, format!("Moved {place} to {}", to + 1), cx);
                        })
                        .ok();
                    }
                }),
        );
    let card = Card::new("card-trip")
        .accessibility_id("card-trip")
        .accessibility_label("Lisbon trip")
        .header("Lisbon")
        .child("Three days by the sea")
        .on_click(cx.listener(|demo, _, _, cx| record(demo, "Opened Lisbon trip", cx)));
    let team = [
        "Ada Lovelace",
        "Bob Kahn",
        "Cy Twombly",
        "Dee Dee",
        "Eve Online",
    ]
    .map(|name| Avatar::new().name(name));
    let avatars = div()
        .flex()
        .items_center()
        .gap(gap)
        .child(
            AvatarGroup::new("avatars-team")
                .accessibility_id("avatars-team")
                .accessibility_label("Team")
                .size(AvatarSize::Small)
                .children(team),
        )
        .child(
            Avatar::new()
                .accessibility_id("avatar-jason")
                .name("Jason Lee")
                .status(AvatarStatus::Online),
        );

    let mail = s.mail.clone();
    let demo_entity = cx.entity().downgrade();
    let inbox = VirtualList::new("inbox", &s.inbox)
        .accessibility_id("inbox")
        .accessibility_label("Inbox")
        .h(px(170.))
        .text_value({
            let mail = s.mail.clone();
            move |ix, _| {
                mail[ix.section]
                    .get(ix.row)
                    .map_or("".into(), |(_, subject)| subject.clone())
            }
        })
        .on_reorder({
            let demo = demo_entity.clone();
            move |from, to, _, cx| {
                demo.update(cx, |demo, cx| {
                    let section = &mut demo.screens.lists.mail[from.section];
                    let mail = section.remove(from.row);
                    section.insert(to.row, mail);
                    record(demo, format!("Moved to {}", to.row + 1), cx);
                })
                .ok();
            }
        })
        .header(|section, _, cx| {
            div()
                .px(cx.theme().lists.row_padding_x)
                .py(cx.theme().lists.section_padding_y)
                .text_color(cx.theme().colors.muted_foreground)
                .child(["Pinned", "All mail"][section])
                .into_any_element()
        })
        .row({
            let demo = demo_entity.clone();
            move |ix: RowIndex, _, _| {
                let (id, subject) = mail[ix.section]
                    .get(ix.row)
                    .cloned()
                    .unwrap_or((0, "".into()));
                let delete = {
                    let demo = demo.clone();
                    move |_: &mut Window, cx: &mut parallax::gpui::App| {
                        demo.update(cx, |demo, cx| {
                            let lists = &mut demo.screens.lists;
                            lists.mail[ix.section].retain(|(other, _)| *other != id);
                            let rows = lists.mail.clone().map(|section| section.len());
                            lists.inbox.update(cx, |inbox, cx| inbox.set_rows(rows, cx));
                            record(demo, "Deleted", cx);
                        })
                        .ok();
                    }
                };
                let archive = {
                    let demo = demo.clone();
                    move |_: &mut Window, cx: &mut parallax::gpui::App| {
                        demo.update(cx, |demo, cx| record(demo, "Archived", cx))
                            .ok();
                    }
                };
                ListRow::new(("mail", id))
                    .accessibility_id(format!("mail-{id}"))
                    .title(subject)
                    .trailing_actions([
                        SwipeAction::new("Delete", delete).destructive(),
                        SwipeAction::new("Archive", archive),
                    ])
            }
        })
        .on_refresh({
            let demo = demo_entity;
            move |_, cx| {
                let demo = demo.clone();
                cx.spawn(async move |cx| {
                    cx.background_executor().timer(LOADING).await;
                    demo.update(cx, |demo, cx| {
                        demo.screens.lists.refreshed += 1;
                        let n = demo.screens.lists.refreshed;
                        record(demo, format!("Refreshed {n}"), cx);
                    })
                    .ok();
                })
            }
        });
    let last = format!("Last: {}", s.last);
    column("screen-lists", "Lists, Card and Avatar", cx)
        .child(
            ScrollView::new("lists-scroll")
                .accessibility_id("lists-scroll")
                .accessibility_label("Settings")
                .h(px(190.))
                .child(settings),
        )
        .child(
            div()
                .flex()
                .items_center()
                .gap(gap)
                .child(card.flex_1())
                .child(avatars),
        )
        .child(inbox)
        .child(favourites)
        .child(
            node("lists-status")
                .role(Role::Status)
                .aria_live(Live::Polite)
                .aria_label(last.clone())
                .child(last),
        )
        .into_any_element()
}
