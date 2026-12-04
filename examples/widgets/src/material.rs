//! The Catalogue tab (docs/presets-checks.md): Material 3's stock components drawn with parallax-widgets, a page
//! each, under the ids of the Compose reference app's catalogue (refapps/compose, Catalogue.kt), so Gate 10 measures
//! each against Android's own. A page button (`cat-<page>`) shows a page; overlay pages open their overlay as they
//! show, so a capture of the page is still once it has come in. Components with no widget yet are left out (the
//! reference app still draws them: docs/presets-matter.md lists them).

use parallax::gpui::{
    AnyElement, App, Context, Entity, Role, SharedString, Window, div, prelude::*, px,
};
use parallax::widgets::{
    ActiveTheme, AppBar, Badge, BadgeContent, BottomAppBar, Button, ButtonGroup, ButtonGroupItem,
    ButtonGroupKind, ButtonGroupSelection, ButtonVariant, Calendar, CalendarState, Card, Carousel,
    CarouselState, ControlSize, Dialog, DropdownMenu, Expansion, FloatingToolbar, HourCycle, List,
    ListRow, ListSection, MenuBuilder, MenuItem, Modals, NavigationDrawer, NavigationDrawerItem,
    Placement, SearchBar, SegmentItem, SegmentedControl, Slider, SliderState, SliderValue, Spinner,
    SpinnerLook, SplitButton, TabBar, TabBarItem, TabBarLayout, TabItem, Tabs, TimeDial,
    TimeDialState, Toast, ToastIcon, ToastTimeout, Toasts,
    jiff::civil::{date, time},
    text_field,
};

use crate::{Demo, node, screens::column};

/// A page: its name (the reference app's `page` extra), how it draws, and the overlay it opens as it shows.
struct Page {
    name: &'static str,
    draw: fn(&Material, &mut Window, &mut Context<Demo>) -> AnyElement,
    open: Option<fn(&mut Window, &mut App)>,
}

/// The pages, in the reference app's order. To add one: a row, and its page in Catalogue.kt and gallery.json.
const PAGES: [Page; 16] = [
    Page {
        name: "actions",
        draw: actions,
        open: None,
    },
    Page {
        name: "inputs",
        draw: inputs,
        open: None,
    },
    Page {
        name: "containers",
        draw: containers,
        open: None,
    },
    Page {
        name: "bars",
        draw: bars,
        open: None,
    },
    Page {
        name: "dialog",
        draw: empty,
        open: Some(dialog),
    },
    Page {
        name: "menu",
        draw: menu,
        open: None,
    },
    Page {
        name: "sheet",
        draw: empty,
        open: Some(sheet),
    },
    Page {
        name: "snackbar",
        draw: empty,
        open: Some(snackbar),
    },
    Page {
        name: "date",
        draw: date_page,
        open: None,
    },
    Page {
        name: "time",
        draw: time_page,
        open: None,
    },
    Page {
        name: "expressive",
        draw: expressive,
        open: None,
    },
    Page {
        name: "rail",
        draw: rail,
        open: None,
    },
    Page {
        name: "carousel",
        draw: carousel,
        open: None,
    },
    Page {
        name: "drawer",
        draw: drawer,
        open: None,
    },
    Page {
        name: "search",
        draw: search,
        open: None,
    },
    Page {
        name: "loading",
        draw: loading,
        open: None,
    },
];

/// The Material catalogue's state: the page shown, the fields, sliders, calendar, time dial and carousel its pages draw,
/// the drawer's selected destination and the search bar's field.
pub struct Material {
    page: usize,
    fields: [Entity<text_field::TextField>; 4],
    sliders: [Entity<SliderState>; 3],
    calendar: Entity<CalendarState>,
    time: Entity<TimeDialState>,
    carousel: Entity<CarouselState>,
    drawer: usize,
    search: Entity<text_field::TextField>,
}

/// The outlined text fields: (id, value, error, disabled), as the reference app's.
const FIELDS: [(&str, &str, Option<&str>, bool); 4] = [
    ("m3-field-outlined", "", None, false),
    ("m3-field-outlined-value", "Value", None, false),
    ("m3-field-error", "Value", Some("Error"), false),
    ("m3-field-disabled", "Value", None, true),
];

impl Material {
    pub fn new(window: &mut Window, cx: &mut Context<Demo>) -> Self {
        let fields = FIELDS.map(|(id, value, error, disabled)| {
            cx.new(|cx| {
                let mut field = text_field::TextField::new(id, cx).label("Label");
                field.set_text(value, window, cx);
                field.set_invalid(error.map(SharedString::from), cx);
                if disabled {
                    field.set_editing(text_field::Editing::Disabled, window, cx);
                }
                field
            })
        });
        // (step, value): the stepped slider, the range, the disabled one; 0 to 100 as the reference's 0 to 1.
        let slider = |step: f32, value: SliderValue| {
            move |_: &mut Context<SliderState>| {
                SliderState::new()
                    .min(0.)
                    .max(100.)
                    .step(step)
                    .default_value(value)
            }
        };
        let sliders = [
            cx.new(slider(20., SliderValue::Single(40.))),
            cx.new(slider(1., SliderValue::Range(20., 70.))),
            cx.new(slider(1., SliderValue::Single(40.))),
        ];
        let calendar = cx.new(|cx| {
            let mut calendar = CalendarState::new(window, cx);
            calendar.apply_date(date(2026, 12, 4).into());
            calendar
        });
        let time =
            cx.new(|cx| TimeDialState::new(time(9, 30, 0, 0), cx).hour_cycle(HourCycle::H12));
        let search =
            cx.new(|cx| text_field::TextField::new("m3-search-field", cx).placeholder("Search"));
        Self {
            page: 0,
            fields,
            sliders,
            calendar,
            time,
            carousel: cx.new(CarouselState::new),
            drawer: 0,
            search,
        }
    }
}

/// The screen: a button per page, then the page shown.
pub fn material(demo: &Demo, window: &mut Window, cx: &mut Context<Demo>) -> AnyElement {
    let pages = PAGES.iter().enumerate().map(|(index, page)| {
        let id = SharedString::from(format!("cat-{}", page.name));
        Button::new(id.clone())
            .accessibility_id(id)
            .accessibility_label(page.name)
            .variant(ButtonVariant::Ghost)
            .size(ControlSize::Small)
            .selected(index == demo.screens.material.page)
            .child(page.name)
            .on_click(cx.listener(move |demo, _, window, cx| {
                demo.screens.material.page = index;
                if let Some(open) = PAGES[index].open {
                    open(window, cx);
                }
                cx.notify();
            }))
    });
    let page = &PAGES[demo.screens.material.page];
    let gap = cx.theme().size.overlay_padding;
    column("screen-catalogue", "Catalogue", cx)
        .child(div().flex().flex_wrap().gap(gap).children(pages))
        .child(
            node(SharedString::from(format!("page-{}", page.name)))
                .role(Role::Group)
                // 16 from the screen's edges, as the reference's page (the demo's own padding is 8).
                .px(px(8.))
                .flex()
                .flex_col()
                .gap(px(16.))
                .child((page.draw)(&demo.screens.material, window, cx)),
        )
        .into_any_element()
}

/// A wrapping row, 16 apart as the reference app's.
fn wrap() -> parallax::gpui::Div {
    div().flex().flex_wrap().items_center().gap(px(16.))
}

/// An icon: a glyph in the theme's font (parallax-widgets has no icon set; the reference draws Material Symbols).
fn glyph(text: &'static str) -> parallax::gpui::Div {
    div().child(text)
}

fn empty(_: &Material, _: &mut Window, _: &mut Context<Demo>) -> AnyElement {
    div().into_any_element()
}

/// The buttons: (id, variant, size, icon, label, selected, disabled). To add one: a row, and its composable.
type ButtonRow = (
    &'static str,
    ButtonVariant,
    ControlSize,
    Option<&'static str>,
    Option<&'static str>,
    bool,
    bool,
);
const ACTIONS: [[ButtonRow; 4]; 2] = [
    [
        (
            "m3-fab-small",
            ButtonVariant::Fab,
            ControlSize::Medium,
            Some("+"),
            None,
            false,
            false,
        ),
        (
            "m3-fab",
            ButtonVariant::Fab,
            ControlSize::Large,
            Some("+"),
            None,
            false,
            false,
        ),
        (
            "m3-fab-extended",
            ButtonVariant::Fab,
            ControlSize::Large,
            Some("+"),
            Some("Create"),
            false,
            false,
        ),
        (
            "m3-button-elevated",
            ButtonVariant::Elevated,
            ControlSize::Medium,
            None,
            Some("Elevated"),
            false,
            false,
        ),
    ],
    [
        (
            "m3-icon-button",
            ButtonVariant::Ghost,
            ControlSize::Medium,
            Some("\u{2665}\u{fe0e}"),
            None,
            false,
            false,
        ),
        (
            "m3-icon-button-filled",
            ButtonVariant::Primary,
            ControlSize::Medium,
            Some("\u{2665}\u{fe0e}"),
            None,
            false,
            false,
        ),
        (
            "m3-icon-button-tonal",
            ButtonVariant::Secondary,
            ControlSize::Medium,
            Some("\u{2665}\u{fe0e}"),
            None,
            false,
            false,
        ),
        (
            "m3-icon-button-outlined",
            ButtonVariant::Outline,
            ControlSize::Medium,
            Some("\u{2665}\u{fe0e}"),
            None,
            false,
            false,
        ),
    ],
];
const MORE: [ButtonRow; 2] = [
    (
        "m3-button-icon",
        ButtonVariant::Primary,
        ControlSize::Medium,
        Some("+"),
        Some("Add"),
        false,
        false,
    ),
    (
        "m3-button-text",
        ButtonVariant::Ghost,
        ControlSize::Medium,
        None,
        Some("Text"),
        false,
        false,
    ),
];
const CHIPS: [ButtonRow; 5] = [
    (
        "m3-chip-assist",
        ButtonVariant::Chip,
        ControlSize::Small,
        None,
        Some("Assist"),
        false,
        false,
    ),
    (
        "m3-chip-filter",
        ButtonVariant::Chip,
        ControlSize::Small,
        None,
        Some("Filter"),
        false,
        false,
    ),
    (
        "m3-chip-filter-selected",
        ButtonVariant::Chip,
        ControlSize::Small,
        Some("✓"),
        Some("Filter"),
        true,
        false,
    ),
    (
        "m3-chip-suggestion",
        ButtonVariant::Chip,
        ControlSize::Small,
        None,
        Some("Suggestion"),
        false,
        false,
    ),
    (
        "m3-chip-disabled",
        ButtonVariant::Chip,
        ControlSize::Small,
        None,
        Some("Disabled"),
        false,
        true,
    ),
];

fn button((id, variant, size, icon, label, selected, disabled): ButtonRow) -> Button {
    Button::new(id)
        .accessibility_id(id)
        .accessibility_label(label.unwrap_or("Favourite"))
        .variant(variant)
        .size(size)
        .selected(selected)
        .disabled(disabled)
        .when_some(icon, |b, icon| b.icon(glyph(icon)))
        .when_some(label, |b, label| b.label(label))
}

/// FABs, icon buttons, the elevated, icon and text buttons, segmented buttons and the chips.
fn actions(_: &Material, _: &mut Window, _: &mut Context<Demo>) -> AnyElement {
    div()
        .flex()
        .flex_col()
        .gap(px(16.))
        .children(ACTIONS.map(|row| wrap().children(row.map(button))))
        .child(wrap().children(MORE.map(button)))
        .child(
            SegmentedControl::new("m3-segmented")
                .accessibility_id("m3-segmented")
                .accessibility_label("Range")
                .selected(Some(0))
                .segments(["Day", "Week", "Month"].map(SegmentItem::new)),
        )
        .child(wrap().children(CHIPS.map(button)))
        .into_any_element()
}

/// Outlined text fields, the stepped, range and disabled sliders, determinate circular progress.
fn inputs(c: &Material, _: &mut Window, _: &mut Context<Demo>) -> AnyElement {
    let sliders = ["m3-slider-steps", "m3-slider-range", "m3-slider-disabled"];
    div()
        .flex()
        .flex_col()
        .gap(px(16.))
        .children(c.fields.iter().cloned())
        .children(c.sliders.iter().zip(sliders).map(|(state, id)| {
            Slider::new(state)
                .accessibility_id(id)
                .accessibility_label("Level")
                .disabled(id == "m3-slider-disabled")
        }))
        .child(
            wrap().child(
                Spinner::new("m3-progress-circular")
                    .accessibility_id("m3-progress-circular")
                    .accessibility_label("Progress")
                    .look(SpinnerLook::Circular)
                    .value(Some(0.6)),
            ),
        )
        .into_any_element()
}

/// The filled card, list rows of one, two and three lines, badges and primary tabs.
fn containers(_: &Material, _: &mut Window, _: &mut Context<Demo>) -> AnyElement {
    // The badge folds into its child's description and has no node of its own, so its bubble is not cropped.
    let badge = |id: &'static str, content, icon: &'static str| {
        Badge::new(id, content, node(format!("{id}-anchor")).child(icon))
    };
    div()
        .flex()
        .flex_col()
        .gap(px(16.))
        .child(
            wrap().child(
                Card::new("m3-card-filled")
                    .accessibility_id("m3-card-filled")
                    .accessibility_label("Filled")
                    .w(px(110.))
                    .h(px(80.))
                    .child("Filled"),
            ),
        )
        .child(
            List::new("m3-list").section(
                ListSection::new("m3-list-section")
                    .row(
                        ListRow::new("m3-list-one")
                            .accessibility_id("m3-list-one")
                            .leading(glyph("●"))
                            .title("One line"),
                    )
                    .row(
                        ListRow::new("m3-list-two")
                            .accessibility_id("m3-list-two")
                            .title("Two lines")
                            .subtitle("Supporting text")
                            .trailing(div().child("Meta")),
                    )
                    .row(
                        ListRow::new("m3-list-three")
                            .accessibility_id("m3-list-three")
                            .title("Three lines")
                            .subtitle(
                                "Supporting text that is long enough to need a second line here",
                            ),
                    ),
            ),
        )
        .child(
            wrap()
                .child(badge("m3-badge-dot", BadgeContent::Dot, "⌂"))
                .child(badge("m3-badge-count", BadgeContent::Count(8), "★"))
                .child(badge("m3-badge-large", BadgeContent::Count(1000), "⚙").max(999)),
        )
        // Tabs and the app bar name their own nodes: a node around each carries the reference's id.
        .child(
            node("m3-tabs-primary").role(Role::Group).child(
                Tabs::new("m3-tabs")
                    .accessibility_label("Library")
                    .selected(0)
                    .tabs(["Songs", "Albums", "Artists"].map(TabItem::new)),
            ),
        )
        .into_any_element()
}

/// The top app bar, the navigation bar and the navigation rail.
fn bars(_: &Material, _: &mut Window, _: &mut Context<Demo>) -> AnyElement {
    let items = || {
        [("Home", "⌂"), ("Search", "⌕"), ("Settings", "⚙")]
            .map(|(label, icon)| TabBarItem::new(label).icon(glyph(icon)))
    };
    div()
        .flex()
        .flex_col()
        .gap(px(16.))
        .child(
            node("m3-app-bar").role(Role::Group).child(
                AppBar::new("app-bar")
                    .title("Title")
                    .safe_area(false)
                    .leading(glyph("☰"))
                    .action(glyph("⋮")),
            ),
        )
        .child(
            BottomAppBar::new("m3-bottom-app-bar")
                .accessibility_id("m3-bottom-app-bar")
                .label("Actions")
                .safe_area(false)
                .action(
                    Button::new("m3-bottom-app-bar-0")
                        .variant(ButtonVariant::Ghost)
                        .accessibility_label("Search")
                        .icon(glyph("⌕")),
                )
                .action(
                    Button::new("m3-bottom-app-bar-1")
                        .variant(ButtonVariant::Ghost)
                        .accessibility_label("Favourite")
                        .icon(glyph("♥︎")),
                ),
        )
        .child(
            TabBar::new("m3-nav-bar")
                .accessibility_label("Destinations")
                .safe_area(false)
                .selected(0)
                .items(items()),
        )
        .child(
            div().h(px(280.)).flex().child(
                TabBar::new("m3-nav-rail")
                    .accessibility_label("Destinations")
                    .rail(true)
                    .safe_area(false)
                    .selected(0)
                    .items(items()),
            ),
        )
        .into_any_element()
}

/// The dropdown menu, open under its button.
fn menu(_: &Material, _: &mut Window, _: &mut Context<Demo>) -> AnyElement {
    DropdownMenu::new("m3-menu")
        .accessibility_id("m3-menu")
        .accessibility_label("Menu")
        .trigger(
            Button::new("m3-menu-anchor")
                .accessibility_id("m3-menu-anchor")
                .variant(ButtonVariant::Ghost)
                .child("Menu"),
        )
        .open(true)
        .items(
            ["Edit", "Settings", "Send feedback"]
                .into_iter()
                .enumerate()
                .map(|(index, label)| {
                    MenuItem::new(label).accessibility_id(format!("m3-menu-item-{index}"))
                }),
        )
        .into_any_element()
}

/// The calendar, inline, on the reference app's day.
fn date_page(c: &Material, _: &mut Window, _: &mut Context<Demo>) -> AnyElement {
    Calendar::new("m3-date", &c.calendar)
        .accessibility_id("m3-date")
        .into_any_element()
}

/// The time picker's dial, at 09:30 on a 12-hour clock.
fn time_page(c: &Material, _: &mut Window, _: &mut Context<Demo>) -> AnyElement {
    TimeDial::new("m3-time", &c.time)
        .accessibility_id("m3-time")
        .into_any_element()
}

/// The navigation drawer's content, inline (a modal one is this in a start-edge sheet): a headline and the
/// reference's three destinations.
fn drawer(c: &Material, _: &mut Window, cx: &mut Context<Demo>) -> AnyElement {
    let select = cx.listener(|demo, index: &usize, _, cx| {
        demo.screens.material.drawer = *index;
        cx.notify();
    });
    NavigationDrawer::new("m3-drawer")
        .accessibility_label("Mail")
        .w(px(360.))
        .selected(c.drawer)
        .headline("Mail")
        .items(
            [("Home", "⌂"), ("Search", "⌕"), ("Settings", "⚙")]
                .map(|(label, icon)| NavigationDrawerItem::new(label).icon(glyph(icon))),
        )
        .on_select(move |index, window, cx| select(&index, window, cx))
        .into_any_element()
}

/// The search bar, its field holding the hint text; a node around it carries the reference's id (the whole bar,
/// as the reference tags its `DockedSearchBar`).
fn search(c: &Material, _: &mut Window, _: &mut Context<Demo>) -> AnyElement {
    node("m3-search")
        .role(Role::Group)
        .child(
            SearchBar::new("m3-search-bar", &c.search)
                .accessibility_label("Search")
                .on_submit(|query, _, _| log::info!("widgets: search for {query}")),
        )
        .into_any_element()
}

/// A carousel of five cards 205 high and 8 apart in a full-width 220 box, as the reference's multi-browse carousel.
fn carousel(c: &Material, _: &mut Window, _: &mut Context<Demo>) -> AnyElement {
    node("m3-carousel")
        .role(Role::Group)
        .w_full()
        .h(px(220.))
        .child(
            Carousel::new("m3-carousel-pages", &c.carousel)
                .accessibility_label("Items")
                .spacing(px(8.))
                .children((0..5).map(|i| {
                    Card::new(("m3-carousel-card", i as usize))
                        .accessibility_id(format!("m3-carousel-{i}"))
                        .h(px(205.))
                        .child(format!("Item {i}"))
                })),
        )
        .into_any_element()
}

/// Material 3 Expressive's loading indicator, bare and contained, endless: the spinner's morph look at the
/// container's 48 px.
fn loading(_: &Material, _: &mut Window, _: &mut Context<Demo>) -> AnyElement {
    wrap()
        .children(
            [("m3-loading", false), ("m3-loading-contained", true)].map(|(id, contained)| {
                Spinner::new(id)
                    .accessibility_id(id)
                    .accessibility_label("Loading")
                    .look(SpinnerLook::Morph)
                    .contained(contained)
                    .size(px(48.))
            }),
        )
        .into_any_element()
}

/// The basic dialog the dialog page opens.
fn dialog(window: &mut Window, cx: &mut App) {
    let opened = Modals::open(window, cx, |dialog: Dialog, _, _| {
        dialog
            .title("Dialog title")
            .description("A dialog is a type of modal window that appears in front of app content.")
            .accessibility_id("m3-dialog")
            .footer(
                Button::new("m3-dialog-dismiss")
                    .variant(ButtonVariant::Ghost)
                    .child("Dismiss"),
            )
            .footer(
                Button::new("m3-dialog-confirm")
                    .accessibility_id("m3-dialog-confirm")
                    .variant(ButtonVariant::Ghost)
                    .child("Confirm"),
            )
    });
    if let Err(error) = opened {
        log::error!("widgets: cannot open the dialog: {error}");
    }
}

/// The bottom sheet the sheet page opens.
fn sheet(window: &mut Window, cx: &mut App) {
    let opened = Modals::open(window, cx, |dialog: Dialog, _, _| {
        dialog
            .sheet(Placement::Bottom)
            .accessibility_id("m3-sheet")
            .child(div().h(px(200.)).p(px(16.)).child("Sheet content"))
    });
    if let Err(error) = opened {
        log::error!("widgets: cannot open the sheet: {error}");
    }
}

/// The snackbar the snackbar page shows, with no action, as the reference's.
fn snackbar(window: &mut Window, cx: &mut App) {
    let toast = Toast::new("Message sent")
        .id("m3-snackbar")
        .icon(ToastIcon::None)
        .close_button(false)
        .timeout(ToastTimeout::Never);
    if let Err(error) = Toasts::show(window, cx, toast) {
        log::error!("widgets: cannot show the snackbar: {error}");
    }
}

/// Material 3 Expressive: a standard and a connected button group (Day, Week, Month, the first chosen) and a floating
/// toolbar of three icon buttons.
fn expressive(_: &Material, _: &mut Window, _: &mut Context<Demo>) -> AnyElement {
    let group = |id: &'static str, kind| {
        ButtonGroup::new(id)
            .accessibility_label("Range")
            .kind(kind)
            .selection(ButtonGroupSelection::Single(Some(0)))
            .items(["Day", "Week", "Month"].map(ButtonGroupItem::new))
    };
    let action = |id: &'static str, label: &'static str, icon| {
        Button::new(id)
            .accessibility_id(id)
            .accessibility_label(label)
            .variant(ButtonVariant::Ghost)
            .icon(glyph(icon))
    };
    div()
        .flex()
        .flex_col()
        .gap(px(16.))
        .child(
            div()
                .flex()
                .child(group("m3-button-group", ButtonGroupKind::Standard)),
        )
        .child(group(
            "m3-button-group-connected",
            ButtonGroupKind::Connected,
        ))
        .child(
            FloatingToolbar::new("m3-floating-toolbar")
                .accessibility_label("Actions")
                .expansion(Expansion::Expanded)
                .buttons([
                    action("m3-floating-toolbar-0", "Favorite", "♥"),
                    action("m3-floating-toolbar-1", "Star", "★"),
                    action("m3-floating-toolbar-2", "Settings", "⚙"),
                ]),
        )
        .child(
            node("m3-split-button")
                .role(Role::Group)
                .flex()
                .self_start()
                .child(
                    SplitButton::new("m3-split")
                        .variant(ButtonVariant::Primary)
                        .label("Save")
                        .items(["Save as", "Save all"].map(MenuItem::new)),
                ),
        )
        .into_any_element()
}

/// The wide navigation rail, expanded, on Inbox.
fn rail(_: &Material, _: &mut Window, _: &mut Context<Demo>) -> AnyElement {
    div()
        .h(px(320.))
        .flex()
        .child(
            TabBar::new("m3-wide-rail")
                .accessibility_label("Mail")
                .layout(TabBarLayout::WideRail(Expansion::Expanded))
                .safe_area(false)
                .selected(0)
                .items(
                    [("Inbox", "✉"), ("Outbox", "➤"), ("Favorites", "★")]
                        .map(|(label, icon)| TabBarItem::new(label).icon(glyph(icon))),
                ),
        )
        .into_any_element()
}
