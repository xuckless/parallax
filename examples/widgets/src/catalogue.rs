//! The catalogue (`--page <name>`, docs/examples-widgets.md): one page of parallax-widgets per page of the GTK
//! reference app's catalogue (refapps/gtk/src/pages.rs), under the same ids wherever Parallax has the widget, so the
//! Donux look is measured against GNOME's own widgets (docs/looks-donux.md). A page replaces the tabbed demo; the
//! overlay pages (alert, sheet, toast) open theirs as the window opens. To add a page: a row in `PAGES`, its function,
//! and its ids in the refapp's page of the same name.

use parallax::gpui::{
    AnyElement, App, AppContext as _, Context, Entity, ParentElement as _, Styled as _, Window,
    div, prelude::*, px, relative,
};
use parallax::widgets::{
    ActiveTheme, AppBar, Avatar, AvatarSize, Banner, Button, ButtonPart, ButtonVariant, Calendar,
    CalendarState, Card, Carousel, CarouselDots, CarouselState, Checkbox, CheckboxState,
    ControlSize, Dialog, Disclosure, Expander, LevelBar, LevelMode, List, ListRow, ListSection,
    ListStyle, MenuBuilder as _, MenuItem, Modals, ProgressBar, Radio, RadioGroup, SegmentItem,
    SegmentedControl, Slider, SliderState, SpinButton, SpinButtonState, Spinner, SplitButton,
    Switch, Toast, Toasts, TypeStyle,
    actions::{Cancel, Confirm},
    jiff::civil::date,
    text_field,
};

use crate::{Demo, node, screens::column};

/// A page: its `--page` name, how it draws, and what it opens once the window is up (an overlay page's overlay).
pub struct Page {
    pub name: &'static str,
    pub draw: fn(&Demo, &mut Window, &mut Context<Demo>) -> AnyElement,
    pub open: Option<fn(&mut Window, &mut App)>,
}

/// The pages, named as the reference app's. To add one: a row.
pub const PAGES: [Page; 22] = [
    Page {
        name: "buttons",
        draw: buttons,
        open: None,
    },
    Page {
        name: "toggles",
        draw: toggles,
        open: None,
    },
    Page {
        name: "entries",
        draw: entries,
        open: None,
    },
    Page {
        name: "ranges",
        draw: ranges,
        open: None,
    },
    Page {
        name: "rows",
        draw: rows,
        open: None,
    },
    Page {
        name: "header",
        draw: header,
        open: None,
    },
    Page {
        name: "feedback",
        draw: feedback,
        open: None,
    },
    Page {
        name: "calendar",
        draw: calendar,
        open: None,
    },
    Page {
        name: "carousel",
        draw: carousel,
        open: None,
    },
    Page {
        name: "alert",
        draw: behind,
        open: Some(alert),
    },
    Page {
        name: "sheet",
        draw: behind,
        open: Some(sheet),
    },
    Page {
        name: "toast",
        draw: behind,
        open: Some(toast),
    },
    Page {
        name: "split",
        draw: split,
        open: None,
    },
    // Not a reference app page: the type ramp and spacing steps (docs/widgets-typography.md, docs/widgets-space.md).
    Page {
        name: "type-space",
        draw: crate::type_space::draw,
        open: None,
    },
    // Not a reference app page: controls on every surface tier (docs/widgets-surface.md).
    Page {
        name: "surface",
        draw: crate::surface::draw,
        open: Some(crate::surface::open),
    },
    // Not a reference app page: the layout containers (docs/widgets-layout.md).
    Page {
        name: "layout",
        draw: crate::layout::draw,
        open: None,
    },
    // Not a reference app page: the generic controls hug or fill, at three column widths (docs/widgets-fluid.md).
    Page {
        name: "fluid",
        draw: crate::fluid::draw,
        open: None,
    },
    // Not a reference app page: the adaptive form (docs/widgets-form.md).
    Page {
        name: "form",
        draw: crate::form::draw,
        open: None,
    },
    // Not a reference app page: the Scaffold, its slots and the drawer's edge swipe (docs/widgets-scaffold.md).
    Page {
        name: "scaffold",
        draw: crate::scaffold::draw,
        open: None,
    },
    // Not a reference app page: cards in an AutoGrid reflowing with the width (docs/widgets-grid.md).
    Page {
        name: "grid",
        draw: crate::grid::draw,
        open: None,
    },
    // Not a reference app page: something that loads, fails and loads again (docs/loadable.md).
    Page {
        name: "loadable",
        draw: crate::loadable::draw,
        open: None,
    },
    // Not a reference app page: a tab bar, rail or sidebar by size class (docs/widgets-navigation-shell.md).
    Page {
        name: "shell",
        draw: crate::shell::draw,
        open: None,
    },
];

/// The catalogue's state: the controls that keep a value.
pub struct Catalogue {
    scale: Entity<SliderState>,
    scale_disabled: Entity<SliderState>,
    placeholder: Entity<text_field::TextField>,
    text: Entity<text_field::TextField>,
    error: Entity<text_field::TextField>,
    spin: Entity<SpinButtonState>,
    calendar: Entity<CalendarState>,
    carousel: Entity<CarouselState>,
}

impl Catalogue {
    pub fn new(window: &mut Window, cx: &mut Context<Demo>) -> Self {
        let slider = |value: f32, cx: &mut Context<Demo>| {
            cx.new(|_| {
                SliderState::new()
                    .min(0.)
                    .max(100.)
                    .step(1.)
                    .default_value(value)
            })
        };
        let field =
            |id: &'static str, text: &'static str, window: &mut Window, cx: &mut Context<Demo>| {
                cx.new(|cx| {
                    let mut field = text_field::TextField::new(id, cx).placeholder("Placeholder");
                    field.set_text(text, window, cx);
                    field
                })
            };
        Self {
            scale: slider(40., cx),
            scale_disabled: slider(60., cx),
            placeholder: field("entries-placeholder", "", window, cx),
            text: field("entries-text", "Text", window, cx),
            error: cx.new(|cx| {
                let mut field = text_field::TextField::new("entries-error", cx).invalid("Error");
                field.set_text("Error", window, cx);
                field
            }),
            spin: cx.new(|cx| SpinButtonState::new(42., "Spin", window, cx).range(0., 100.)),
            calendar: cx.new(|cx| {
                let mut calendar = CalendarState::new(window, cx);
                calendar.apply_date(date(2026, 12, 4).into());
                calendar
            }),
            carousel: cx.new(CarouselState::new),
        }
    }
}

fn page(id: &'static str, cx: &Context<Demo>) -> parallax::gpui::Stateful<parallax::gpui::Div> {
    let gap = px(12.);
    column(id, id, cx).p(gap).gap(gap)
}

/// A named group around a widget that takes no accessibility id of its own, the size of what it holds.
fn group(id: &'static str) -> parallax::gpui::Stateful<parallax::gpui::Div> {
    node(id).role(parallax::gpui::Role::Group).aria_label(id)
}

fn row() -> parallax::gpui::Div {
    div().flex().flex_wrap().items_center().gap(px(12.))
}

/// The reference app's buttons: each style class as a variant, disabled, pills (large and round), a split button.
fn buttons(_: &Demo, _: &mut Window, cx: &mut Context<Demo>) -> AnyElement {
    // (id, label, variant): Adwaita's regular, `suggested-action`, `destructive-action` and `flat`. To add one: a row.
    const STYLES: [(&str, &str, ButtonVariant); 4] = [
        ("buttons-regular", "Regular", ButtonVariant::Secondary),
        ("buttons-suggested", "Suggested", ButtonVariant::Primary),
        ("buttons-destructive", "Destructive", ButtonVariant::Danger),
        ("buttons-flat", "Flat", ButtonVariant::Ghost),
    ];
    let line = |disabled: bool| {
        row().children(STYLES.map(|(id, label, variant)| {
            let id = if disabled {
                format!("{id}-disabled")
            } else {
                id.to_string()
            };
            Button::new(id.clone())
                .accessibility_id(id)
                .variant(variant)
                .disabled(disabled)
                .child(label)
        }))
    };
    let pill = |id: &'static str, label: &'static str, variant| {
        Button::new(id)
            .accessibility_id(id)
            .variant(variant)
            .size(ControlSize::Large)
            .part(ButtonPart::Surface, |s| s.rounded_full())
            .child(label)
    };
    page("screen-buttons", cx)
        .child(line(false))
        .child(line(true))
        .child(
            row()
                .child(pill("buttons-pill", "Pill", ButtonVariant::Secondary))
                .child(pill(
                    "buttons-pill-suggested",
                    "Pill Suggested",
                    ButtonVariant::Primary,
                )),
        )
        .child(
            row().child(
                SplitButton::new("buttons-split")
                    .label("Split")
                    .items(["New Window", "Preferences", "About"].map(MenuItem::new)),
            ),
        )
        .into_any_element()
}

/// Switches, check boxes and radios in each state; a toggle group.
fn toggles(_: &Demo, _: &mut Window, cx: &mut Context<Demo>) -> AnyElement {
    const SWITCHES: [(&str, bool, bool); 4] = [
        ("toggles-switch-off", false, false),
        ("toggles-switch-on", true, false),
        ("toggles-switch-off-disabled", false, true),
        ("toggles-switch-on-disabled", true, true),
    ];
    const CHECKS: [(&str, &str, CheckboxState, bool); 5] = [
        ("toggles-check-off", "Off", CheckboxState::Unchecked, false),
        ("toggles-check-on", "On", CheckboxState::Checked, false),
        (
            "toggles-check-mixed",
            "Mixed",
            CheckboxState::Indeterminate,
            false,
        ),
        (
            "toggles-check-off-disabled",
            "Off",
            CheckboxState::Unchecked,
            true,
        ),
        (
            "toggles-check-on-disabled",
            "On",
            CheckboxState::Checked,
            true,
        ),
    ];
    page("screen-toggles", cx)
        .child(row().children(SWITCHES.map(|(id, on, disabled)| {
            Switch::new(id)
                .accessibility_id(id)
                .accessibility_label(id)
                .checked(on)
                .disabled(disabled)
        })))
        .child(row().children(CHECKS.map(|(id, label, state, disabled)| {
            Checkbox::new(id)
                .accessibility_id(id)
                .state(state)
                .disabled(disabled)
                .child(label)
        })))
        .child(
            RadioGroup::new("toggles-radio")
                .accessibility_id("toggles-radio")
                .accessibility_label("Choice")
                .selected_index(Some(0))
                .radios(
                    [
                        ("toggles-radio-on", "Selected"),
                        ("toggles-radio-off", "Not selected"),
                    ]
                    .map(|(id, label)| Radio::new(id).accessibility_id(id).child(label)),
                ),
        )
        .child(
            div().flex().child(
                SegmentedControl::new("toggles-group")
                    .accessibility_id("toggles-group")
                    .accessibility_label("Period")
                    .selected(1)
                    .segments(["Day", "Week", "Month"].map(SegmentItem::new)),
            ),
        )
        .into_any_element()
}

/// Entries (placeholder, text, error) and a spin button.
fn entries(demo: &Demo, _: &mut Window, cx: &mut Context<Demo>) -> AnyElement {
    let c = &demo.screens.catalogue;
    let w = px(168.);
    page("screen-entries", cx)
        .child(
            row()
                .child(div().w(w).child(c.placeholder.clone()))
                .child(div().w(w).child(c.text.clone()))
                .child(div().w(w).child(c.error.clone())),
        )
        .child(row().child(SpinButton::new("entries-spin", &c.spin).accessibility_label("Spin")))
        .into_any_element()
}

/// Scales, a progress bar, level bars at each offset and discrete, a spinner.
fn ranges(demo: &Demo, _: &mut Window, cx: &mut Context<Demo>) -> AnyElement {
    let c = &demo.screens.catalogue;
    // The level bars and the banner take no accessibility id: a group of their size carries it.
    let level = |id: &'static str, value: f32| {
        group(id).child(LevelBar::new(id).accessibility_label(id).value(value))
    };
    page("screen-ranges", cx)
        .child(
            Slider::new(&c.scale)
                .accessibility_id("ranges-scale")
                .accessibility_label("Scale"),
        )
        .child(
            Slider::new(&c.scale_disabled)
                .accessibility_id("ranges-scale-disabled")
                .accessibility_label("Disabled scale")
                .disabled(true),
        )
        .child(
            ProgressBar::new("ranges-progress")
                .accessibility_id("ranges-progress")
                .accessibility_label("Progress")
                .value(Some(60.)),
        )
        .child(level("ranges-level-low", 0.2))
        .child(level("ranges-level-high", 0.6))
        .child(level("ranges-level-full", 1.))
        .child(
            group("ranges-level-discrete").child(
                LevelBar::new("ranges-level-discrete")
                    .accessibility_label("Discrete")
                    .range(0., 5.)
                    .mode(LevelMode::Discrete)
                    .value(3.),
            ),
        )
        .child(row().child(Spinner::new("ranges-spinner-32").accessibility_label("Loading")))
        .into_any_element()
}

/// A boxed list (action, title-only and switch rows), an expander row, a card.
fn rows(_: &Demo, _: &mut Window, cx: &mut Context<Demo>) -> AnyElement {
    page("screen-rows", cx)
        .child(
            List::new("rows-group")
                .accessibility_id("rows-group")
                .accessibility_label("Group")
                .list_style(ListStyle::InsetGrouped)
                .section(
                    ListSection::new("rows-section")
                        .header("Group")
                        .row(
                            ListRow::new("rows-action")
                                .accessibility_id("rows-action")
                                .title("Action row")
                                .subtitle("Subtitle"),
                        )
                        .row(
                            ListRow::new("rows-title")
                                .accessibility_id("rows-title")
                                .title("Title only"),
                        )
                        .row(
                            ListRow::new("rows-switch")
                                .accessibility_id("rows-switch")
                                .title("Switch row")
                                .accessory(parallax::widgets::Accessory::Switch(true)),
                        ),
                ),
        )
        .child(
            Expander::new("rows-expander")
                .title("Expander row")
                .subtitle("Closed")
                .state(Disclosure::Collapsed)
                .child("Hidden"),
        )
        .child(
            Card::new("rows-card")
                .accessibility_id("rows-card")
                .header("Card")
                .child("A box with the card style class."),
        )
        .into_any_element()
}

/// A header bar over the type ramp, one label per role in the reference app's style classes.
fn header(_: &Demo, _: &mut Window, cx: &mut Context<Demo>) -> AnyElement {
    let t = &cx.theme().text;
    // (id, role): the style class each role stands for (docs/looks-donux.md). To add one: a row.
    let ramp: [(&str, &str, TypeStyle); 6] = [
        ("type-title-1", "Title 1", t.display),
        ("type-title-4", "Title 4", t.title),
        ("type-body", "Body text", t.body),
        ("type-caption-heading", "Caption heading", t.label_small),
        ("type-caption", "Caption", t.caption),
        ("type-plain", "Plain label", t.label),
    ];
    div()
        .flex()
        .flex_col()
        .child(
            group("header-bar").child(AppBar::new("header-bar").title("Header").safe_area(false)),
        )
        .child(
            page("screen-header", cx).children(ramp.map(|(id, text, style)| {
                node(id)
                    .text_size(style.size)
                    .font_weight(style.weight)
                    .line_height(relative(style.line_height))
                    .child(text)
            })),
        )
        .into_any_element()
}

/// A banner over avatars at each size.
fn feedback(_: &Demo, _: &mut Window, cx: &mut Context<Demo>) -> AnyElement {
    const AVATARS: [(&str, AvatarSize, &str); 4] = [
        ("feedback-avatar-24", AvatarSize::XSmall, "Ada Lovelace"),
        ("feedback-avatar-32", AvatarSize::Small, "Ada Lovelace"),
        ("feedback-avatar-48", AvatarSize::Medium, "Grace Hopper"),
        ("feedback-avatar-64", AvatarSize::Large, "Alan Turing"),
    ];
    div()
        .flex()
        .flex_col()
        .child(
            group("feedback-banner").child(
                Banner::new("feedback-banner")
                    .title("Metered network")
                    .button_label("Settings")
                    .revealed(true),
            ),
        )
        .child(page("screen-feedback", cx).child(row().children(
            AVATARS.map(|(id, size, name)| node(id).child(Avatar::new().name(name).size(size))),
        )))
        .into_any_element()
}

fn calendar(demo: &Demo, _: &mut Window, cx: &mut Context<Demo>) -> AnyElement {
    page("screen-calendar", cx)
        .child(
            Calendar::new("calendar", &demo.screens.catalogue.calendar)
                .accessibility_id("calendar"),
        )
        .into_any_element()
}

/// A carousel of three cards over its dots.
fn carousel(demo: &Demo, _: &mut Window, cx: &mut Context<Demo>) -> AnyElement {
    let state = &demo.screens.catalogue.carousel;
    page("screen-carousel", cx)
        .child(
            Carousel::new("carousel", state)
                .accessibility_label("Pages")
                .children((1..=3).map(|i| {
                    Card::new(("carousel-page", i as usize))
                        .accessibility_id(format!("carousel-page-{i}"))
                        .child(format!("Page {i}"))
                })),
        )
        .child(CarouselDots::new(state))
        .into_any_element()
}

/// A sidebar of rows beside the content: the navigation split view at the reference app's width.
fn split(_: &Demo, _: &mut Window, cx: &mut Context<Demo>) -> AnyElement {
    let side = cx.theme().material.sidebar.fill();
    div()
        .flex()
        .size_full()
        .child(
            node("split-sidebar-list")
                .w(px(200.))
                .h_full()
                .bg(side)
                .p(px(6.))
                .children(
                    ["Inbox", "Starred", "Sent", "Drafts"]
                        .iter()
                        .enumerate()
                        .map(|(i, text)| {
                            node(format!("split-sidebar-{i}"))
                                .h(px(36.))
                                .px(px(12.))
                                .flex()
                                .items_center()
                                .child(*text)
                        }),
                ),
        )
        .child(div().flex_1())
        .into_any_element()
}

/// The page behind an overlay.
fn behind(_: &Demo, _: &mut Window, cx: &mut Context<Demo>) -> AnyElement {
    page("screen-behind", cx)
        .child(node("behind").child("Behind the overlay"))
        .into_any_element()
}

fn alert(window: &mut Window, cx: &mut App) {
    let opened = Modals::open(window, cx, |dialog: Dialog, _, _| {
        dialog
            .alert()
            .title("Delete File?")
            .description("It will be gone for good.")
            .accessibility_id("alert")
            .footer(
                Button::new("alert-cancel")
                    .child("Cancel")
                    .on_click(|_, window, cx| window.dispatch_action(Box::new(Cancel), cx)),
            )
            .footer(
                Button::new("alert-delete")
                    .variant(ButtonVariant::Danger)
                    .child("Delete")
                    .on_click(|_, window, cx| {
                        window.dispatch_action(Box::new(Confirm { secondary: false }), cx)
                    }),
            )
    });
    if let Err(error) = opened {
        log::error!("widgets: cannot open the alert: {error}");
    }
}

fn sheet(window: &mut Window, cx: &mut App) {
    let opened = Modals::open(window, cx, |dialog: Dialog, _, _| {
        dialog
            .sheet(parallax::widgets::Placement::Bottom)
            .title("Sheet")
            .accessibility_id("sheet")
            .child("A bottom sheet's content.")
    });
    if let Err(error) = opened {
        log::error!("widgets: cannot open the sheet: {error}");
    }
}

fn toast(window: &mut Window, cx: &mut App) {
    if let Err(error) = Toasts::show(window, cx, Toast::new("File deleted").id("toast")) {
        log::error!("widgets: cannot show the toast: {error}");
    }
}
