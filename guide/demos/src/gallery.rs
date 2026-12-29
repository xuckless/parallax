//! The widget gallery (docs/site.md): one demo per widget added or enhanced in 0.6.1, shown on the local looks
//! page (`viewport_3d` only with the `gallery` feature). Each demo reads its
//! colours from the theme the page set, and keeps its state in `use_keyed_state` under a `gallery-` key (the host's
//! one view holds every demo's keys).

use parallax::gpui::AnyElement;
use parallax::{prelude::*, widgets::*};

use crate::host::Demo;

/// Gallery demo id → demo. Add a row per widget; site/web/looks.html shows one island per row.
pub const GALLERY: &[(&str, Demo)] = &[
    ("tab_bar_floating", tab_bar_floating),
    ("level_bar", level_bar),
    ("banner", banner),
    ("expander", expander),
    ("split_button", split_button),
    ("spin_button", spin_button),
    ("carousel", carousel),
    ("bottom_app_bar", bottom_app_bar),
    ("time_dial", time_dial),
    ("button_group", button_group),
    ("floating_toolbar", floating_toolbar),
    ("wide_rail", wide_rail),
    ("navigation_drawer", navigation_drawer),
    ("search_bar", search_bar),
    ("loading_morph", loading_morph),
    ("buttons_new", buttons_new),
    ("look_tour", look_tour),
    #[cfg(feature = "gallery")]
    ("viewport_3d", viewport_3d),
];

/// The tab bar's and the wide rail's destinations: (label, icon glyph). To add one: a row.
const DESTINATIONS: [(&str, &str); 3] = [("Home", "⌂"), ("Search", "⌕"), ("Settings", "⚙")];

/// The destinations as tab bar items.
fn destinations() -> [TabBarItem; 3] {
    DESTINATIONS.map(|(label, icon)| TabBarItem::new(label).icon(icon))
}

/// An icon-only ghost button, as bars and toolbars hold them.
fn icon_button(id: &'static str, label: &'static str, icon: &'static str) -> Button {
    Button::new(id)
        .variant(ButtonVariant::Ghost)
        .accessibility_label(label)
        .icon(icon)
}

/// The other expansion: what the floating toolbar's FAB and the wide rail's menu button switch to.
fn flip(expansion: Expansion) -> Expansion {
    // `Expansion` is non_exhaustive: anything but expanded counts as folded and expands.
    match expansion {
        Expansion::Expanded => Expansion::Collapsed,
        _ => Expansion::Expanded,
    }
}

/// A bottom tab bar under a page of content. Its shape is the look's (`theme.size.nav.tab_bar_shape`): floating in the neutral
/// look and under liquid27, docked elsewhere; a tab bar has no shape of its own.
fn tab_bar_floating(window: &mut Window, cx: &mut App) -> AnyElement {
    let selected = window.use_keyed_state("gallery-tab-bar", cx, |_, _| 0usize);
    let chosen = *selected.read(cx);
    div()
        .w(px(390.))
        .h(px(420.))
        .flex()
        .flex_col()
        .child(
            div()
                .flex_1()
                .flex()
                .items_center()
                .justify_center()
                .child(DESTINATIONS[chosen].0),
        )
        .child(
            TabBar::new("gallery-tab-bar")
                .accessibility_label("Destinations")
                .safe_area(false)
                .selected(chosen)
                .items(destinations())
                .on_select(move |ix, _, cx| {
                    selected.update(cx, |selected, cx| {
                        *selected = ix;
                        cx.notify();
                    })
                }),
        )
        .into_any_element()
}

/// Level bars low, high and full (coloured by the offset topping each), and one of discrete blocks.
fn level_bar(_: &mut Window, _: &mut App) -> AnyElement {
    // (id, value): one continuous bar per default offset. To add one: a row.
    const LEVELS: [(&str, f32); 3] = [
        ("gallery-level-low", 0.2),
        ("gallery-level-high", 0.6),
        ("gallery-level-full", 1.),
    ];
    div()
        .w(px(320.))
        .flex()
        .flex_col()
        .gap_4()
        .children(LEVELS.map(|(id, value)| {
            LevelBar::new(id)
                .accessibility_label("Battery")
                .value(value)
        }))
        .child(
            LevelBar::new("gallery-level-discrete")
                .accessibility_label("Signal")
                .range(0., 5.)
                .mode(LevelMode::Discrete)
                .value(3.),
        )
        .into_any_element()
}

/// A banner a button slides in and out; its own button hides it.
fn banner(window: &mut Window, cx: &mut App) -> AnyElement {
    let revealed = window.use_keyed_state("gallery-banner", cx, |_, _| true);
    let shown = *revealed.read(cx);
    let hide = revealed.clone();
    div()
        .w(px(360.))
        .flex()
        .flex_col()
        .gap_4()
        .child(
            Banner::new("gallery-banner")
                .title("Metered network")
                .button_label("Dismiss")
                .revealed(shown)
                .on_button(move |_, _, cx| {
                    hide.update(cx, |revealed, cx| {
                        *revealed = false;
                        cx.notify();
                    })
                }),
        )
        .child(
            Button::new("gallery-banner-toggle")
                .variant(ButtonVariant::Secondary)
                .child(if shown { "Hide banner" } else { "Show banner" })
                .on_click(move |_, _, cx| {
                    revealed.update(cx, |revealed, cx| {
                        *revealed = !*revealed;
                        cx.notify();
                    })
                }),
        )
        .into_any_element()
}

/// Two expander rows: one plain, one with its enable switch (starting off).
fn expander(window: &mut Window, cx: &mut App) -> AnyElement {
    // (key, title, subtitle, enable switch, first state). To add a row: a row.
    const ROWS: [(&str, &str, &str, bool, Disclosure); 2] = [
        (
            "gallery-expander",
            "Advanced",
            "More settings",
            false,
            Disclosure::Collapsed,
        ),
        (
            "gallery-expander-switch",
            "Proxy",
            "Turn on to edit",
            true,
            Disclosure::Off,
        ),
    ];
    let rows = ROWS.map(|(key, title, subtitle, switch, first)| {
        let state = window.use_keyed_state(key, cx, move |_, _| first);
        Expander::new(key)
            .title(title)
            .subtitle(subtitle)
            .enable_switch(switch)
            .state(*state.read(cx))
            .on_change(move |next, _, cx| {
                state.update(cx, |state, cx| {
                    *state = next;
                    cx.notify();
                })
            })
            .child(div().p_3().child("Content shown while expanded."))
    });
    div()
        .w(px(360.))
        .flex()
        .flex_col()
        .gap_2()
        .children(rows)
        .into_any_element()
}

/// A split button: the main action, and an arrow opening its menu.
fn split_button(_: &mut Window, _: &mut App) -> AnyElement {
    SplitButton::new("gallery-split")
        .variant(ButtonVariant::Primary)
        .label("Save")
        .on_click(|_, _, _| log::info!("saved"))
        .items([
            MenuItem::new("Save as…").on_select(|_, _| log::info!("save as")),
            MenuItem::new("Save all").on_select(|_, _| log::info!("save all")),
        ])
        .into_any_element()
}

/// Two spin buttons: whole copies 1 to 99, and a temperature in half degrees with one decimal.
fn spin_button(window: &mut Window, cx: &mut App) -> AnyElement {
    let copies = window.use_keyed_state("gallery-spin-copies", cx, |window, cx| {
        SpinButtonState::new(4., "Copies", window, cx).range(1., 99.)
    });
    let temperature = window.use_keyed_state("gallery-spin-temperature", cx, |window, cx| {
        SpinButtonState::new(20.5, "Temperature", window, cx)
            .range(10., 30.)
            .steps(0.5, 2.)
            .digits(1)
    });
    div()
        .flex()
        .flex_col()
        .gap_4()
        .child(SpinButton::new("gallery-spin-copies", &copies).accessibility_label("Copies"))
        .child(
            SpinButton::new("gallery-spin-temperature", &temperature)
                .accessibility_label("Temperature"),
        )
        .into_any_element()
}

/// Four pages in the theme's colours, swiped or dragged one at a time, over their dots.
pub(crate) fn carousel(window: &mut Window, cx: &mut App) -> AnyElement {
    let state = window.use_keyed_state("gallery-carousel", cx, |_, cx| CarouselState::new(cx));
    let colors = cx.theme().colors;
    let radius = cx.theme().radius.lg;
    // (title, fill, text): a page per theme colour pair. To add a page: a row.
    let pages = [
        ("Primary", colors.primary, colors.primary_foreground),
        ("Secondary", colors.secondary, colors.secondary_foreground),
        ("Accent", colors.accent, colors.accent_foreground),
        ("Muted", colors.muted, colors.muted_foreground),
    ];
    div()
        .w(px(360.))
        .flex()
        .flex_col()
        .items_center()
        .gap_4()
        .child(
            div().w_full().h(px(220.)).child(
                Carousel::new("gallery-carousel", &state)
                    .accessibility_label("Colours")
                    .spacing(px(8.))
                    .children(pages.map(|(title, fill, text)| {
                        div()
                            .size_full()
                            .rounded(radius)
                            .bg(fill)
                            .text_color(text)
                            .flex()
                            .items_center()
                            .justify_center()
                            .child(title)
                    })),
            ),
        )
        .child(CarouselDots::new(&state))
        .into_any_element()
}

/// A bottom app bar under a page: icon actions from the start, a floating action button at the end.
fn bottom_app_bar(_: &mut Window, _: &mut App) -> AnyElement {
    div()
        .w(px(390.))
        .h(px(360.))
        .flex()
        .flex_col()
        .child(
            div()
                .flex_1()
                .flex()
                .items_center()
                .justify_center()
                .child("Notes"),
        )
        .child(
            BottomAppBar::new("gallery-bottom-app-bar")
                .label("Actions")
                .safe_area(false)
                .action(icon_button("gallery-bottom-search", "Search", "⌕"))
                .action(icon_button(
                    "gallery-bottom-favourite",
                    "Favourite",
                    "♥\u{fe0e}",
                ))
                .action(icon_button("gallery-bottom-share", "Share", "↗"))
                .fab(
                    Button::new("gallery-bottom-fab")
                        .variant(ButtonVariant::Fab)
                        .accessibility_label("New note")
                        .icon("+"),
                ),
        )
        .into_any_element()
}

/// The time picker's dial at 09:30 on a 12-hour clock: pick the hour, then the minutes.
pub(crate) fn time_dial(window: &mut Window, cx: &mut App) -> AnyElement {
    let state = window.use_keyed_state("gallery-time-dial", cx, |_, cx| {
        TimeDialState::new(jiff::civil::time(9, 30, 0, 0), cx).hour_cycle(HourCycle::H12)
    });
    TimeDial::new("gallery-time-dial", &state).into_any_element()
}

/// A standard group (one chosen; a pressed item grows into its neighbours) and a connected one (any number chosen).
pub(crate) fn button_group(window: &mut Window, cx: &mut App) -> AnyElement {
    let range = window.use_keyed_state("gallery-group-range", cx, |_, _| 0usize);
    let styles = window.use_keyed_state("gallery-group-styles", cx, |_, _| vec![0usize]);
    let chosen_range = *range.read(cx);
    let chosen_styles = styles.read(cx).clone();
    div()
        .flex()
        .flex_col()
        .items_start()
        .gap_4()
        .child(
            ButtonGroup::new("gallery-group-range")
                .accessibility_label("Range")
                .kind(ButtonGroupKind::Standard)
                .selection(ButtonGroupSelection::Single(Some(chosen_range)))
                .items(["Day", "Week", "Month"].map(SegmentItem::new))
                .on_select(move |ix, _, cx| {
                    range.update(cx, |range, cx| {
                        *range = ix;
                        cx.notify();
                    })
                }),
        )
        .child(
            ButtonGroup::new("gallery-group-styles")
                .accessibility_label("Text style")
                .kind(ButtonGroupKind::Connected)
                .selection(ButtonGroupSelection::Multiple(chosen_styles))
                .items(["Bold", "Italic", "Underline"].map(SegmentItem::new))
                .on_select(move |ix, _, cx| {
                    styles.update(cx, |styles, cx| {
                        match styles.iter().position(|chosen| *chosen == ix) {
                            Some(at) => {
                                styles.remove(at);
                            }
                            None => styles.push(ix),
                        }
                        cx.notify();
                    })
                }),
        )
        .into_any_element()
}

/// A floating toolbar beside its FAB; the FAB folds the toolbar away and back.
pub(crate) fn floating_toolbar(window: &mut Window, cx: &mut App) -> AnyElement {
    let expansion =
        window.use_keyed_state("gallery-floating-toolbar", cx, |_, _| Expansion::Expanded);
    let shown = *expansion.read(cx);
    // (FAB label, FAB glyph): what the FAB does next.
    let (label, glyph) = match shown {
        Expansion::Expanded => ("Collapse", "✕"),
        _ => ("Expand", "✎"),
    };
    FloatingToolbar::new("gallery-floating-toolbar")
        .accessibility_label("Formatting")
        .expansion(shown)
        .buttons([
            icon_button("gallery-toolbar-favourite", "Favourite", "♥\u{fe0e}"),
            icon_button("gallery-toolbar-star", "Star", "★"),
            icon_button("gallery-toolbar-settings", "Settings", "⚙"),
        ])
        .fab(
            Button::new("gallery-toolbar-fab")
                .variant(ButtonVariant::Fab)
                .accessibility_label(label)
                .icon(glyph)
                .on_click(move |_, _, cx| {
                    expansion.update(cx, |expansion, cx| {
                        *expansion = flip(*expansion);
                        cx.notify();
                    })
                }),
        )
        .into_any_element()
}

/// A wide navigation rail beside its page; the menu button in its header widens it (labels beside the icons) or
/// narrows it.
fn wide_rail(window: &mut Window, cx: &mut App) -> AnyElement {
    let expansion = window.use_keyed_state("gallery-wide-rail", cx, |_, _| Expansion::Expanded);
    let selected = window.use_keyed_state("gallery-wide-rail-selected", cx, |_, _| 0usize);
    let chosen = *selected.read(cx);
    let shown = *expansion.read(cx);
    div()
        .w(px(460.))
        .h(px(400.))
        .flex()
        .child(
            TabBar::new("gallery-wide-rail")
                .accessibility_label("Destinations")
                .layout(TabBarLayout::WideRail(shown))
                .safe_area(false)
                .header(icon_button("gallery-wide-rail-menu", "Menu", "☰").on_click(
                    move |_, _, cx| {
                        expansion.update(cx, |expansion, cx| {
                            *expansion = flip(*expansion);
                            cx.notify();
                        })
                    },
                ))
                .selected(chosen)
                .items(destinations())
                .on_select(move |ix, _, cx| {
                    selected.update(cx, |selected, cx| {
                        *selected = ix;
                        cx.notify();
                    })
                }),
        )
        .child(
            div()
                .flex_1()
                .flex()
                .items_center()
                .justify_center()
                .child(DESTINATIONS[chosen].0),
        )
        .into_any_element()
}

/// A navigation drawer's content, inline (a modal drawer is this in a start-edge sheet): two sections of
/// destinations, each under a headline, a divider between them.
fn navigation_drawer(window: &mut Window, cx: &mut App) -> AnyElement {
    let selected = window.use_keyed_state("gallery-drawer", cx, |_, _| 0usize);
    NavigationDrawer::new("gallery-drawer")
        .accessibility_label("Mail folders")
        .w(px(320.))
        .selected(*selected.read(cx))
        .headline("Mail")
        .items([
            NavigationDrawerItem::new("Inbox").icon("✉").badge("24"),
            NavigationDrawerItem::new("Outbox").icon("➤"),
            NavigationDrawerItem::new("Favourites").icon("★"),
        ])
        .divider()
        .headline("Labels")
        .items([
            NavigationDrawerItem::new("Family").icon("●"),
            NavigationDrawerItem::new("Work").icon("●"),
        ])
        .on_select(move |ix, _, cx| {
            selected.update(cx, |selected, cx| {
                *selected = ix;
                cx.notify();
            })
        })
        .into_any_element()
}

/// A search bar around a text field: the magnifier focuses it, Enter submits the query.
fn search_bar(window: &mut Window, cx: &mut App) -> AnyElement {
    let field = window.use_keyed_state("gallery-search", cx, |_, cx| {
        text_field::TextField::new("gallery-search-field", cx).placeholder("Search mail")
    });
    div()
        .w(px(360.))
        .child(
            SearchBar::new("gallery-search", &field)
                .accessibility_label("Search mail")
                .trailing(icon_button("gallery-search-more", "More", "⋮"))
                .on_submit(|query, _, _| log::info!("search for {query}")),
        )
        .into_any_element()
}

/// Material 3 Expressive's loading indicator: endless and at 60 %, bare and contained.
fn loading_morph(_: &mut Window, _: &mut App) -> AnyElement {
    // (id, value, contained). To add one: a row.
    const SPINNERS: [(&str, Option<f32>, bool); 4] = [
        ("gallery-morph", None, false),
        ("gallery-morph-value", Some(0.6), false),
        ("gallery-morph-contained", None, true),
        ("gallery-morph-contained-value", Some(0.6), true),
    ];
    div()
        .flex()
        .items_center()
        .gap_6()
        .children(SPINNERS.map(|(id, value, contained)| {
            Spinner::new(id)
                .accessibility_label("Loading")
                .look(SpinnerLook::Morph)
                .value(value)
                .contained(contained)
                .size(px(48.))
        }))
        .into_any_element()
}

/// The elevated button, floating action buttons (icon and extended) and chips, the filter chip toggling.
fn buttons_new(window: &mut Window, cx: &mut App) -> AnyElement {
    let filtered = window.use_keyed_state("gallery-chip-filter", cx, |_, _| true);
    let on = *filtered.read(cx);
    // (id, label) of the chips that only show. To add one: a row.
    const CHIPS: [(&str, &str); 2] = [
        ("gallery-chip-assist", "Assist"),
        ("gallery-chip-suggestion", "Suggestion"),
    ];
    let chip = |id: &'static str, label: &'static str| {
        Button::new(id)
            .variant(ButtonVariant::Chip)
            .size(ControlSize::Small)
            .label(label)
    };
    div()
        .flex()
        .flex_col()
        .items_start()
        .gap_4()
        .child(
            div()
                .flex()
                .flex_wrap()
                .items_center()
                .gap_4()
                .child(
                    Button::new("gallery-elevated")
                        .variant(ButtonVariant::Elevated)
                        .label("Elevated"),
                )
                .child(
                    Button::new("gallery-fab")
                        .variant(ButtonVariant::Fab)
                        .size(ControlSize::Large)
                        .accessibility_label("Create")
                        .icon("+"),
                )
                .child(
                    Button::new("gallery-fab-extended")
                        .variant(ButtonVariant::Fab)
                        .size(ControlSize::Large)
                        .icon("+")
                        .label("Create"),
                ),
        )
        .child(
            div()
                .flex()
                .flex_wrap()
                .items_center()
                .gap_2()
                .children(CHIPS.map(|(id, label)| chip(id, label)))
                .child(
                    chip("gallery-chip-filter", "Filter")
                        .selected(on)
                        .when(on, |chip| chip.icon("✓"))
                        .on_click(move |_, _, cx| {
                            filtered.update(cx, |filtered, cx| {
                                *filtered = !*filtered;
                                cx.notify();
                            })
                        }),
                ),
        )
        .into_any_element()
}

/// Everyday widgets in one card, for the looks page to show once per look: buttons, toggles, radios, slider and
/// segmented control in one column; text field, progress, tabs and a list in the other. The columns sit side by side
/// at about 900 wide and stack under about 700. Reuses the guide's demos (and so their state).
fn look_tour(window: &mut Window, cx: &mut App) -> AnyElement {
    let column = || {
        div()
            .flex_1()
            .min_w(px(320.))
            .max_w(px(440.))
            .flex()
            .flex_col()
            .gap_4()
    };
    div()
        .w_full()
        .max_w(px(900.))
        .flex()
        .flex_wrap()
        .justify_center()
        .gap_6()
        .child(
            column()
                .child(crate::demo_button_variants(window, cx))
                .child(
                    div()
                        .flex()
                        .flex_wrap()
                        .items_center()
                        .gap_4()
                        .child(crate::demo_switch(window, cx))
                        .child(crate::demo_checkbox(window, cx)),
                )
                .child(crate::demo_radio(window, cx))
                .child(crate::demo_slider(window, cx))
                .child(crate::demo_segmented(window, cx)),
        )
        .child(
            column()
                .child(crate::demo_text_field(window, cx))
                .child(crate::demo_progress(window, cx))
                .child(crate::demo_tabs(window, cx))
                .child(crate::demo_list(window, cx)),
        )
        .into_any_element()
}

/// A lit turning cube in a 3D viewport (parallax-3d), made once and kept: the viewport owns a native view and a GPU
/// surface. Where the target has no native views (X11, the test platform) it shows nothing.
#[cfg(feature = "gallery")]
fn viewport_3d(window: &mut Window, cx: &mut App) -> AnyElement {
    let viewport = window.use_keyed_state("gallery-viewport-3d", cx, |window, cx| {
        let viewport = parallax_3d::Viewport3d::new(parallax_3d::LitCube::default(), window, cx);
        viewport.update(cx, |viewport, _| {
            viewport.set_accessibility_label("A turning cube")
        });
        viewport
    });
    div()
        .w(px(420.))
        .h(px(320.))
        .child(viewport.read(cx).clone())
        .into_any_element()
}
