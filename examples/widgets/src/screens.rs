//! The demo's screens, one row of `SCREENS` each: a widget group with every widget's accessibility node named by a
//! stable id, the ids a11y/expected.json's rows use (docs/examples-widgets.md).

use std::{cell::OnceCell, rc::Rc};

use parallax::gpui::{
    Action, AnyElement, App, ClickEvent, Context, Div, Entity, FocusHandle, Focusable, Role,
    ScrollHandle, Stateful, Window,
    accesskit::{HasPopup, Live},
    div,
    prelude::*,
    px,
};
use parallax::motion::navigator::{Navigator, Route};
use parallax::widgets::{
    ActiveTheme, AppBar, Button, ButtonVariant, Calendar, CalendarState, Checkbox, CheckboxState,
    CloseReason, Combobox, ComboboxState, DateEntry, DatePicker, DatePickerState, DateRangePreset,
    Detent, Dialog, DropdownMenu, Granularity, HourCycle, KeyboardBehavior, LabelSide, MenuBuilder,
    MenuItem, Modals, OverlayPresentation, PickerPresentation, Placement, Popover, Radio,
    RadioGroup, SegmentItem, SegmentedControl, Select, SelectItem, SelectState, SizeClassLayout,
    Slider, SliderState, Switch, TabBar, TabBarItem, TabItem, TabStacks, Tabs, TimeField,
    TimeFieldState, Tooltip,
    actions::{Cancel, Confirm},
    jiff::civil::{Time, date},
    text_field,
};

use crate::{Demo, node};

/// A screen draws from the demo's state; its listeners change that state.
type Draw = fn(&Demo, &mut Window, &mut Context<Demo>) -> AnyElement;

/// One tab: its node's id and label, how it draws, and which control takes focus when it opens (so a keyboard user
/// lands on the screen; `None`: nothing to focus yet).
pub struct Screen {
    pub tab: &'static str,
    pub label: &'static str,
    pub draw: Draw,
    pub first: fn(&Screens, &mut Context<Demo>) -> Option<FocusHandle>,
}

/// The tabs, in order. Add a screen: a row, its function, its state in `Screens`, and its rows in a11y/expected.json.
pub const SCREENS: [Screen; 13] = [
    Screen {
        tab: "tab-buttons",
        label: "Buttons",
        draw: buttons,
        first: |screens, _| Some(screens.save.clone()),
    },
    Screen {
        tab: "tab-text-field",
        label: "Text field",
        draw: text_field,
        first: |screens, cx| Some(screens.name.focus_handle(cx)),
    },
    Screen {
        tab: "tab-select",
        label: "Select",
        draw: select,
        first: |screens, cx| Some(screens.fruit.focus_handle(cx)),
    },
    Screen {
        tab: "tab-overlays",
        label: "Overlays",
        draw: overlays,
        first: |screens, _| Some(screens.bold.clone()),
    },
    Screen {
        tab: "tab-dates",
        label: "Dates",
        draw: dates,
        first: |screens, _| Some(screens.picker.clone()),
    },
    Screen {
        tab: "tab-controls",
        label: "Controls",
        draw: controls,
        first: |screens, _| Some(screens.wifi_focus.clone()),
    },
    Screen {
        tab: "tab-lists",
        label: "Lists",
        draw: crate::lists::lists,
        first: |screens, _| Some(screens.lists.bluetooth.clone()),
    },
    Screen {
        tab: "tab-feedback",
        label: "Feedback",
        draw: crate::feedback::feedback,
        first: |screens, _| Some(screens.feedback.first.clone()),
    },
    Screen {
        tab: "tab-color",
        label: "Colour",
        draw: crate::color::color,
        first: |screens, _| Some(screens.color.first.clone()),
    },
    // Every widget in its static states for Gate 10's screenshots: nothing takes focus, so its captures are still.
    Screen {
        tab: "tab-gallery",
        label: "Gallery",
        draw: crate::gallery::gallery,
        first: |_, _| None,
    },
    // Material 3's components, a page each, for Gate 10's Android parity (the Compose reference's catalogue).
    Screen {
        tab: "tab-catalogue",
        label: "Catalogue",
        draw: crate::material::material,
        first: |_, _| None,
    },
    Screen {
        tab: "tab-materials",
        label: "Materials",
        draw: crate::materials::materials,
        first: |screens, _| Some(screens.materials.first.clone()),
    },
    Screen {
        tab: "tab-navigation",
        label: "Navigation",
        draw: navigation,
        // The segmented control's segments keep their own focus: Tab reaches it after the theme switch. Last, so
        // Tab from its tab goes straight to the theme switch.
        first: |_, _| None,
    },
];

/// Each screen's state.
pub struct Screens {
    /// Buttons: how often "Save" was pressed, and its focus (the screen's first control).
    saved: usize,
    pinned: bool,
    save: FocusHandle,
    /// Text field: a name; an email checked when it loses focus (helper text, then an error); a password with a
    /// Show / Hide button; notes in a multi-line field (3 to 6 rows, Ctrl/Cmd+Enter submits).
    name: Entity<text_field::TextField>,
    email: Entity<text_field::TextField>,
    password: Entity<text_field::TextField>,
    notes: Entity<text_field::TextField>,
    /// Controls: the switch (and its focus, the screen's first control), the check box, the chosen size, the volume.
    wifi: bool,
    wifi_focus: FocusHandle,
    files: CheckboxState,
    size: usize,
    volume: Entity<SliderState>,
    /// Dates: the date picker's trigger (the screen's first control) and the calendar's grid.
    picker: FocusHandle,
    calendar: FocusHandle,
    /// Select and combobox: a fruit (Cherry chosen, Blueberry disabled) and a language typed with suggestions.
    fruit: Entity<SelectState>,
    /// The same fruits, always in a sheet (`OverlayPresentation::Sheet`), to see the compact-touch sheet anywhere.
    fruit_sheet: Entity<SelectState>,
    language: Entity<ComboboxState>,
    /// A city by region (groups), with each city's country (descriptions); Nairobi chosen, clearable.
    city: Entity<SelectState>,
    /// Overlays: what the menu, dialog or sheet last did (a polite live status), the menu's check row, and the
    /// tooltip's trigger (the screen's first control).
    last: &'static str,
    wrap: bool,
    bold: FocusHandle,
    /// The details sheet's note field.
    note: Entity<text_field::TextField>,
    /// Lists: settings rows, a card, avatars and the virtual inbox (lists.rs).
    pub lists: crate::lists::ListsScreen,
    /// Navigation: the segmented control's choice, the tabs' section, and two tab stacks (Feed, Inbox).
    view: usize,
    section: usize,
    stacks: Entity<TabStacks>,
    /// Feedback: toasts, progress, spinners, a skeleton and a badge (feedback.rs).
    pub(crate) feedback: crate::feedback::Feedback,
    /// Colour: the colour picker (color.rs).
    pub(crate) color: crate::color::Color,
    /// Materials: two material shaders of the app's own on widget parts (materials.rs).
    pub(crate) materials: crate::materials::Materials,
    /// Gallery: every widget's static states (gallery.rs).
    pub(crate) gallery: crate::gallery::Gallery,
    /// The catalogue's pages (`--page`).
    pub(crate) catalogue: crate::catalogue::Catalogue,
    /// Catalogue tab: the Material 3 pages beside Compose's catalogue (material.rs).
    pub(crate) material: crate::material::Material,
    /// The form page's sign-up values (form.rs).
    pub(crate) form: crate::form::SignUp,
}

impl Screens {
    pub fn new(window: &mut Window, cx: &mut Context<Demo>) -> Self {
        let fruits = ["Apple", "Banana", "Blueberry", "Cherry", "Grape", "Kiwi"]
            .map(|label| SelectItem::new(label).disabled(label == "Blueberry"));
        let languages = ["Rust", "Ruby", "Python", "Perl", "PHP", "Swift"].map(SelectItem::new);
        Self {
            saved: 0,
            pinned: false,
            save: cx.focus_handle().tab_stop(true),
            name: cx.new(|cx| text_field::TextField::new("field-name", cx).label("Name")),
            email: {
                let email = cx.new(|cx| {
                    text_field::TextField::new("field-email", cx)
                        .label("Email")
                        .description("We reply here")
                        .required(true)
                });
                // Validated on blur (and cleared on the next change), as forms do.
                cx.subscribe(&email, |_, email, event, cx| {
                    let check = match event {
                        text_field::TextFieldEvent::Blur => true,
                        text_field::TextFieldEvent::Change => false,
                        _ => return,
                    };
                    email.update(cx, |email, cx| {
                        let invalid = check && !email.text().contains('@');
                        email.set_invalid(invalid.then(|| "Enter an email with an @".into()), cx);
                    });
                })
                .detach();
                email
            },
            password: cx.new(|cx| {
                text_field::TextField::new("field-password", cx)
                    .label("Password")
                    .configuration(parallax::gpui::TextInputConfiguration {
                        secure: true,
                        ..Default::default()
                    })
            }),
            notes: cx.new(|cx| {
                text_field::TextField::new("field-notes", cx)
                    .label("Notes")
                    .placeholder("Several lines")
                    .multi_line(3, Some(6), Some(text_field::Chord::Secondary))
            }),
            wifi: false,
            wifi_focus: cx.focus_handle(),
            files: CheckboxState::Indeterminate,
            size: 1,
            volume: {
                let volume = cx.new(|_| {
                    SliderState::new()
                        .min(0.)
                        .max(10.)
                        .step(1.)
                        .default_value(2.)
                });
                // The readout under the slider follows its value.
                cx.observe(&volume, |_, _, cx| cx.notify()).detach();
                volume
            },
            picker: cx.focus_handle().tab_stop(true),
            calendar: cx.focus_handle().tab_stop(true),
            fruit: cx.new(|cx| SelectState::new(fruits.to_vec(), Some(3), cx)),
            fruit_sheet: cx.new(|cx| SelectState::new(fruits.to_vec(), Some(3), cx)),
            language: cx.new(|cx| {
                ComboboxState::new(
                    languages.to_vec(),
                    None,
                    |cx| {
                        text_field::TextField::new("combobox-language-field", cx).label("Language")
                    },
                    window,
                    cx,
                )
            }),
            city: cx.new(|cx| {
                // (region, city, country): one group per region.
                const CITIES: [(&str, &str, &str); 7] = [
                    ("Africa", "Lagos", "Nigeria"),
                    ("Africa", "Nairobi", "Kenya"),
                    ("Americas", "New York", "United States"),
                    ("Americas", "Newark", "United States"),
                    ("Americas", "São Paulo", "Brazil"),
                    ("Asia", "New Delhi", "India"),
                    ("Asia", "Tokyo", "Japan"),
                ];
                let cities = CITIES.map(|(region, city, country)| {
                    SelectItem::new(city).group(region).description(country)
                });
                SelectState::new(cities.to_vec(), Some(1), cx)
            }),
            last: "none",
            note: cx.new(|cx| text_field::TextField::new("sheet-note", cx).label("Note")),
            wrap: false,
            bold: cx.focus_handle().tab_stop(true),
            lists: crate::lists::ListsScreen::new(cx),
            view: 0,
            section: 0,
            stacks: {
                // The pages find their navigator through the stacks, made once the routes are.
                let cell: Rc<OnceCell<Entity<TabStacks>>> = Rc::default();
                let stacks = cx.new(|cx| {
                    TabStacks::new([feed_route(cell.clone()), inbox_route(cell.clone())], cx)
                });
                let _ = cell.set(stacks.clone());
                cx.observe(&stacks, |_, _, cx| cx.notify()).detach();
                stacks
            },
            feedback: crate::feedback::Feedback::new(cx),
            color: crate::color::Color::new(cx),
            materials: crate::materials::Materials::new(cx),
            gallery: crate::gallery::Gallery::new(cx),
            catalogue: crate::catalogue::Catalogue::new(window, cx),
            material: crate::material::Material::new(window, cx),
            form: crate::form::SignUp::new(),
        }
    }
}

/// A screen's column: its id names the screen's node, so a check knows which screen shows.
pub(crate) fn column(id: &'static str, label: &'static str, cx: &Context<Demo>) -> Stateful<Div> {
    node(id)
        .role(Role::Group)
        .aria_label(label)
        .flex()
        .flex_col()
        .gap(cx.theme().size.overlay_padding)
}

/// Buttons and the popover: "Save" counts presses into a polite live status; "Details" opens a popover whose
/// "Close" (or Escape) shuts it and gives focus back to "Details"; "Pin" is a toggle button (pressed or not).
fn buttons(demo: &Demo, _: &mut Window, cx: &mut Context<Demo>) -> AnyElement {
    let saved = match demo.screens.saved {
        1 => "Saved 1 time".to_string(),
        n => format!("Saved {n} times"),
    };
    let save = Button::new("button-save")
        .accessibility_id("button-save")
        .accessibility_label("Save")
        .variant(ButtonVariant::Primary)
        .track_focus(&demo.screens.save)
        .child("Save")
        .on_click(cx.listener(|demo, _, _, cx| {
            demo.screens.saved += 1;
            cx.notify();
        }));
    let details = Popover::new("popover")
        .accessibility_id("popover")
        .accessibility_label("Details")
        .trigger(
            Button::new("popover-trigger")
                .accessibility_id("popover-trigger")
                .accessibility_label("Details")
                .variant(ButtonVariant::Secondary)
                .child("Details"),
        )
        .content(|_, _, cx| {
            let state = cx.entity();
            node("popover-body")
                .role(Role::Group)
                .aria_label("Details panel")
                .flex()
                .flex_col()
                .gap(cx.theme().size.overlay_offset)
                .child("Saved files stay on this device.")
                .child(
                    Button::new("popover-close")
                        .accessibility_id("popover-close")
                        .accessibility_label("Close")
                        .child("Close")
                        .on_click(move |_, window, cx| {
                            state.update(cx, |state, cx| state.dismiss(window, cx))
                        }),
                )
        });
    column("screen-buttons", "Buttons and Popover", cx)
        .child(
            div()
                .flex()
                .items_center()
                .gap(cx.theme().size.overlay_padding)
                .child(save)
                .child(
                    node("button-status")
                        .role(Role::Status)
                        .aria_live(Live::Polite)
                        .aria_label(saved.clone())
                        .child(saved),
                ),
        )
        .child(
            div()
                .flex()
                .gap(cx.theme().size.overlay_padding)
                .child(details)
                .child(
                    Button::new("button-pin")
                        .accessibility_id("button-pin")
                        .accessibility_label("Pin")
                        .toggled(demo.screens.pinned)
                        .child("Pin")
                        .on_click(cx.listener(|demo, _, _, cx| {
                            demo.screens.pinned = !demo.screens.pinned;
                            cx.notify();
                        })),
                ),
        )
        .into_any_element()
}

/// A select (Enter, Space or a press opens it; arrows, Home/End and letters move; Enter chooses), a combobox
/// (typing filters the languages; Down and Enter choose one; a tap on the field opens it; ✕ clears) and a grouped,
/// described, clearable select of cities (letters with Space find "New York"). Each opens by the adaptive table (a
/// sheet for touch on a compact window, a popover otherwise); the size-class line shows the class of the column's
/// width, and the last select always opens its sheet.
fn select(demo: &Demo, _: &mut Window, cx: &mut Context<Demo>) -> AnyElement {
    column("screen-select", "Select and Combobox", cx)
        .child(SizeClassLayout::new("size-class", |available, _, _| {
            div()
                .id("size-class")
                .child(format!(
                    "Size class: {:?} ({:.0} px)",
                    available.size_class,
                    f32::from(available.width)
                ))
                .into_any_element()
        }))
        .child(
            Select::new("select-fruit", &demo.screens.fruit)
                .label("Fruit")
                .placeholder("Pick a fruit")
                .accessibility_id("select-fruit"),
        )
        .child(
            Combobox::new("combobox-language", &demo.screens.language)
                .label("Language")
                .cleanable(true)
                .accessibility_id("combobox-language"),
        )
        .child(
            Select::new("select-city", &demo.screens.city)
                .label("City")
                .placeholder("Pick a city")
                .description("Grouped by region")
                .cleanable(true)
                .accessibility_id("select-city"),
        )
        .child(
            Select::new("select-fruit-sheet", &demo.screens.fruit_sheet)
                .label("Fruit (sheet)")
                .presentation(OverlayPresentation::Sheet)
                .accessibility_id("select-fruit-sheet"),
        )
        .into_any_element()
}

/// Text fields: what is typed shows in each and is its accessible value; the email turns invalid on blur without an
/// @; "Show" reveals the password; the notes grow to six rows.
fn text_field(demo: &Demo, _: &mut Window, cx: &mut Context<Demo>) -> AnyElement {
    let s = &demo.screens;
    let shown = !s.password.read(cx).secure();
    let password = s.password.clone();
    let reveal = Button::new("password-reveal")
        .accessibility_id("password-reveal")
        .variant(ButtonVariant::Ghost)
        .accessibility_label(if shown { "Hide" } else { "Show" })
        .child(if shown { "Hide" } else { "Show" })
        .on_click(move |_, window, cx| {
            password.update(cx, |password, cx| {
                let secure = password.secure();
                password.set_secure(!secure, window, cx)
            })
        });
    column("screen-text-field", "Text fields", cx)
        .child(s.name.clone())
        .child(s.email.clone())
        .child(div().flex().gap_2().child(s.password.clone()).child(reveal))
        .child(s.notes.clone())
        .into_any_element()
}

/// (id, label) of the size radios, in order.
const SIZES: [(&str, &str); 3] = [
    ("radio-small", "Small"),
    ("radio-medium", "Medium"),
    ("radio-large", "Large"),
];

/// A switch (label first, as a settings row), a check box starting mixed, a radio group owning its selection and a
/// slider that speaks its value as text, each writing its value back into the demo.
fn controls(demo: &Demo, _: &mut Window, cx: &mut Context<Demo>) -> AnyElement {
    let s = &demo.screens;
    let wifi = Switch::new("switch-wifi")
        .accessibility_id("switch-wifi")
        .accessibility_label("Wi-Fi")
        .track_focus(&s.wifi_focus)
        .checked(s.wifi)
        .label_side(LabelSide::Start)
        .child("Wi-Fi")
        .on_change(write(cx, |screens, on| screens.wifi = on));
    let files = Checkbox::new("checkbox-files")
        .accessibility_id("checkbox-files")
        .accessibility_label("All files")
        .state(s.files)
        .child("All files")
        .on_change(write(cx, |screens, state| screens.files = state));
    let radios = SIZES.iter().map(|(id, label)| {
        Radio::new(*id)
            .accessibility_id(*id)
            .accessibility_label(*label)
            .child(*label)
    });
    let size = RadioGroup::new("radio-size")
        .accessibility_id("radio-size")
        .accessibility_label("Size")
        .selected_index(Some(s.size))
        .on_change(write(cx, |screens, ix| screens.size = ix))
        .radios(radios);
    let volume = s.volume.read(cx).value().end();
    column("screen-controls", "Slider, Switch, Checkbox and Radio", cx)
        .child(wifi)
        .child(files)
        .child(size)
        .child(
            Slider::new(&s.volume)
                .accessibility_id("slider-volume")
                .accessibility_label("Volume")
                .value_text(|volume| format!("{volume} of 10").into()),
        )
        .child(format!("Volume: {volume}"))
        .into_any_element()
}

/// A control's `on_change`: writes the reported value into the demo's screens and redraws.
fn write<T: 'static>(
    cx: &Context<Demo>,
    set: impl Fn(&mut Screens, T) + 'static,
) -> impl Fn(T, &ClickEvent, &mut Window, &mut App) + 'static {
    let demo = cx.entity().downgrade();
    move |value, _, _, cx| {
        demo.update(cx, |demo, cx| {
            set(&mut demo.screens, value);
            cx.notify();
        })
        .ok();
    }
}

/// The date picker, an inline calendar, a typed date picker (segments, a calendar button, a clear button and a
/// "Christmas" preset) and a time field, the dates on 7 September 2026 so their ids hold still (today moves): a pick
/// shows in the picker's trigger and as the calendar's selected cell.
fn dates(demo: &Demo, window: &mut Window, cx: &mut Context<Demo>) -> AnyElement {
    let picker = window.use_keyed_state("dates-picker", cx, |window, cx| {
        let mut picker = DatePickerState::new(window, cx);
        picker.set_date(date(2026, 9, 7), window, cx);
        picker
    });
    let focus = demo.screens.calendar.clone();
    let calendar = window.use_keyed_state("dates-calendar", cx, move |window, cx| {
        let mut calendar = CalendarState::new(window, cx);
        calendar.focus_handle = focus;
        calendar.apply_date(date(2026, 9, 7).into());
        calendar
    });
    let typed = window.use_keyed_state("dates-typed", cx, |window, cx| {
        let mut picker = DatePickerState::new(window, cx);
        picker.set_date(date(2026, 9, 7), window, cx);
        picker
    });
    let time = window.use_keyed_state("dates-time", cx, |window, cx| {
        let mut field = TimeFieldState::new(window, cx).hour_cycle(HourCycle::H12, cx);
        field.set_time(Time::constant(9, 30, 0, 0), window, cx);
        field
    });
    // A date and time, picked in a bottom sheet (forced, so every window shows it; compact touch screens get one
    // by the picker's own table).
    let date_time = window.use_keyed_state("dates-date-time", cx, |window, cx| {
        let mut picker = DatePickerState::new(window, cx)
            .granularity(Granularity::Minute, cx)
            .default_time(Time::constant(9, 0, 0, 0), cx);
        picker.set_date(date(2026, 9, 7), window, cx);
        picker
    });
    column("screen-dates", "Calendar and Date picker", cx)
        .child(
            div().flex().child(
                DatePicker::new("date-picker", &picker)
                    .accessibility_id("date-picker")
                    .label("Pick a date")
                    .track_focus(&demo.screens.picker),
            ),
        )
        .child(Calendar::new("calendar", &calendar).accessibility_id("calendar"))
        .child(
            DatePicker::new("date-typed", &typed)
                .accessibility_id("date-typed")
                .label("Due date")
                .entry(DateEntry::Field)
                .cleanable(true)
                .presets([DateRangePreset::single("Christmas", date(2026, 12, 25))]),
        )
        .child(
            TimeField::new("time-field", &time)
                .accessibility_id("time-field")
                .label("Start time"),
        )
        .child(
            DatePicker::new("date-time", &date_time)
                .accessibility_id("date-time")
                .label("Start")
                .presentation(PickerPresentation::Sheet),
        )
        .into_any_element()
}

/// Records what an overlay did into the screen's live status.
fn record(demo: &Entity<Demo>, last: &'static str, cx: &mut App) {
    demo.update(cx, |demo, cx| {
        demo.screens.last = last;
        cx.notify();
    });
}

/// A button that dispatches `action` from inside the dialog it sits in (its focus is there), so the dialog's own
/// decision and close order run.
fn dispatching(id: &'static str, label: &'static str, action: impl Action + Clone) -> Button {
    Button::new(id)
        .accessibility_id(id)
        .accessibility_label(label)
        .child(label)
        .on_click(move |_, window, cx| window.dispatch_action(action.boxed_clone(), cx))
}

/// Tooltip, menu, dialog and sheet: "Bold" has a tooltip; "Edit" opens a menu (Cut, a Word wrap check row, a Share
/// submenu with Mail); "Delete…" opens an alert dialog (Cancel, Delete); "Filters" opens a bottom sheet (Done). What
/// each did shows in the live status `overlay-status`.
fn overlays(demo: &Demo, _: &mut Window, cx: &mut Context<Demo>) -> AnyElement {
    let entity = cx.entity();
    let on = |last: &'static str| {
        let entity = entity.clone();
        move |_: &mut Window, cx: &mut App| record(&entity, last, cx)
    };
    let wrap = demo.screens.wrap;
    let toggle_wrap = {
        let entity = entity.clone();
        move |_: &mut Window, cx: &mut App| {
            entity.update(cx, |demo, cx| {
                demo.screens.wrap = !demo.screens.wrap;
                demo.screens.last = if demo.screens.wrap {
                    "Word wrap on"
                } else {
                    "Word wrap off"
                };
                cx.notify();
            })
        }
    };
    let bold = Tooltip::new("tooltip-bold", "Bold text")
        .accessibility_id("tooltip-bold")
        .trigger(
            Button::new("button-bold")
                .accessibility_id("button-bold")
                .accessibility_label("Bold")
                .track_focus(&demo.screens.bold)
                .child("B")
                .on_click({
                    let entity = entity.clone();
                    move |_, _, cx| record(&entity, "Bold", cx)
                }),
        );
    let menu = DropdownMenu::new("menu-edit")
        .accessibility_label("Edit")
        .accessibility_id("menu-edit")
        .trigger(
            Button::new("menu-edit-button")
                .accessibility_id("menu-edit-button")
                .accessibility_label("Edit")
                .variant(ButtonVariant::Secondary)
                .child("Edit"),
        )
        .items([
            MenuItem::new("Cut")
                .shortcut("Ctrl+X")
                .accessibility_id("menu-cut")
                .on_select(on("Cut")),
            MenuItem::new("Delete")
                .danger()
                .accessibility_id("menu-delete")
                .on_select(on("Delete")),
            MenuItem::separator(),
            MenuItem::label("View"),
            MenuItem::checkbox("Word wrap", wrap)
                .accessibility_id("menu-wrap")
                .on_select(toggle_wrap),
            MenuItem::submenu(
                "Share",
                [MenuItem::new("Mail")
                    .accessibility_id("menu-mail")
                    .on_select(on("Mail"))],
            )
            .accessibility_id("menu-share"),
        ]);
    // What a dialog's close reason records: `done` when confirmed, `kept` otherwise.
    let closed = |kept: &'static str, done: &'static str| {
        let entity = entity.clone();
        Rc::new(move |reason: CloseReason, cx: &mut App| {
            let last = match reason {
                CloseReason::Confirm => done,
                // Cancel, ScrimPress, Drag, Back and any reason a later release adds (`#[non_exhaustive]`).
                _ => kept,
            };
            record(&entity, last, cx);
        })
    };
    let delete = {
        let closed = closed("Kept", "Deleted");
        Button::new("dialog-open")
            .accessibility_id("dialog-open")
            .aria_has_popup(HasPopup::Dialog)
            .accessibility_label("Delete")
            .variant(ButtonVariant::Danger)
            .child("Delete…")
            .on_click(move |_, window, cx| {
                let closed = closed.clone();
                let opened = Modals::open(window, cx, move |dialog: Dialog, _, _| {
                    let closed = closed.clone();
                    dialog
                        .alert()
                        .title("Delete the file?")
                        .description("This cannot be undone.")
                        .accessibility_id("dialog-delete")
                        .footer(dispatching("dialog-cancel", "Cancel", Cancel))
                        .footer(dispatching(
                            "dialog-confirm",
                            "Delete",
                            Confirm { secondary: false },
                        ))
                        .on_close(move |reason, _, cx| closed(reason, cx))
                });
                if let Err(error) = opened {
                    log::error!("widgets: cannot open the dialog: {error}");
                }
            })
    };
    let sheet = {
        let closed = closed("Filters closed", "Filters applied");
        Button::new("sheet-open")
            .accessibility_id("sheet-open")
            .aria_has_popup(HasPopup::Dialog)
            .accessibility_label("Filters")
            .variant(ButtonVariant::Secondary)
            .child("Filters")
            .on_click(move |_, window, cx| {
                let closed = closed.clone();
                let opened = Modals::open(window, cx, move |dialog: Dialog, _, _| {
                    let closed = closed.clone();
                    dialog
                        .sheet(Placement::Bottom)
                        .title("Filters")
                        .accessibility_id("sheet-filters")
                        .child("Drag the handle down, or press Done.")
                        .footer(dispatching(
                            "sheet-done",
                            "Done",
                            Confirm { secondary: false },
                        ))
                        .on_close(move |reason, _, cx| closed(reason, cx))
                });
                if let Err(error) = opened {
                    log::error!("widgets: cannot open the dialog: {error}");
                }
            })
    };
    // A half and full height sheet (UIKit's medium and large detents) with a scrolling list and a text field: its
    // body grows the sheet to full before it scrolls, and the keyboard raises it to full.
    let details = {
        let closed = closed("Details closed", "Details saved");
        let note = demo.screens.note.clone();
        Button::new("details-open")
            .accessibility_id("details-open")
            .accessibility_label("Details")
            .aria_has_popup(HasPopup::Dialog)
            .variant(ButtonVariant::Secondary)
            .child("Details")
            .on_click(move |_, window, cx| {
                let (closed, note) = (closed.clone(), note.clone());
                let opened = Modals::open(window, cx, move |dialog: Dialog, _, _| {
                    let closed = closed.clone();
                    (1usize..=30)
                        .fold(
                            dialog
                                .sheet(Placement::Bottom)
                                .detents([Detent::MEDIUM, Detent::LARGE])
                                .keyboard_behavior(KeyboardBehavior::Extend)
                                .title("Details")
                                .accessibility_id("sheet-details")
                                .child(note.clone()),
                            |dialog, row| {
                                dialog.child(
                                    div()
                                        .id(("details-row", row))
                                        .py_2()
                                        .child(format!("Item {row}")),
                                )
                            },
                        )
                        .footer(dispatching(
                            "details-save",
                            "Save",
                            Confirm { secondary: false },
                        ))
                        .on_close(move |reason, _, cx| closed(reason, cx))
                });
                if let Err(error) = opened {
                    log::error!("widgets: cannot open the dialog: {error}");
                }
            })
    };
    let last = format!("Last: {}", demo.screens.last);
    let gap = cx.theme().size.overlay_padding;
    column("screen-overlays", "Tooltip, Menu, Dialog and Sheet", cx)
        .child(
            div()
                .flex()
                .flex_wrap()
                .items_center()
                .gap(gap)
                .child(bold)
                .child(menu)
                .child(delete)
                .child(sheet)
                .child(details),
        )
        .child(
            node("overlay-status")
                .role(Role::Status)
                .aria_live(Live::Polite)
                .aria_label(last.clone())
                .child(last),
        )
        .into_any_element()
}

/// Tab `ix`'s navigator, for the page an app bar sits on.
fn navigator(cell: &OnceCell<Entity<TabStacks>>, ix: usize, cx: &App) -> Option<Entity<Navigator>> {
    Some(cell.get()?.read(cx).navigators().get(ix)?.clone())
}

/// The Feed tab's root: an app bar whose large title collapses over a long list, and "Open details", which pushes
/// a page whose app bar has a back button.
fn feed_route(cell: Rc<OnceCell<Entity<TabStacks>>>) -> Route {
    let list = ScrollHandle::new();
    Route::new(move |_, _, cx| {
        let (colors, pad) = (cx.theme().colors, cx.theme().size.overlay_padding);
        let nav = navigator(&cell, 0, cx);
        let open = {
            let (cell, nav) = (cell.clone(), nav.clone());
            Button::new("feed-open")
                .accessibility_id("feed-open")
                .accessibility_label("Open details")
                .child("Open details")
                .on_click(move |_, window, cx| {
                    if let Some(nav) = &nav {
                        let page = detail_route(cell.clone());
                        // Nobody waits for the details page's result.
                        nav.update(cx, |nav, cx| drop(nav.push::<()>(page, window, cx)));
                    }
                })
        };
        let rows = (1..=30).map(|n| {
            div()
                .p(pad)
                .border_b_1()
                .border_color(colors.border)
                .child(format!("Story {n}"))
        });
        div()
            .size_full()
            .flex()
            .flex_col()
            .bg(colors.background)
            .child(
                AppBar::new("feed")
                    .title("Feed")
                    .large_title(true)
                    .safe_area(false)
                    .scroll(&list)
                    .when_some(nav, |bar, nav| bar.navigator(&nav)),
            )
            .child(
                div()
                    .id("feed-list")
                    .flex_1()
                    .min_h_0()
                    .overflow_y_scroll()
                    .track_scroll(&list)
                    .child(div().p(pad).child(open))
                    .children(rows),
            )
            .into_any_element()
    })
    .name("feed")
}

/// The page "Open details" pushes: its app bar's back button pops it.
fn detail_route(cell: Rc<OnceCell<Entity<TabStacks>>>) -> Route {
    Route::new(move |_, _, cx| {
        let nav = navigator(&cell, 0, cx);
        div()
            .size_full()
            .flex()
            .flex_col()
            .bg(cx.theme().colors.background)
            .child(
                AppBar::new("detail")
                    .title("Story 1")
                    .safe_area(false)
                    .when_some(nav, |bar, nav| bar.navigator(&nav)),
            )
            .child(
                div()
                    .p(cx.theme().size.overlay_padding)
                    .child("Back, or the system back, returns to the feed."),
            )
            .into_any_element()
    })
    .name("detail")
}

/// The Inbox tab's root: its own stack, kept while the Feed tab shows.
fn inbox_route(cell: Rc<OnceCell<Entity<TabStacks>>>) -> Route {
    Route::new(move |_, _, cx| {
        let nav = navigator(&cell, 1, cx);
        div()
            .size_full()
            .flex()
            .flex_col()
            .bg(cx.theme().colors.background)
            .child(
                AppBar::new("inbox")
                    .title("Inbox")
                    .safe_area(false)
                    .when_some(nav, |bar, nav| bar.navigator(&nav)),
            )
            .child(
                div()
                    .p(cx.theme().size.overlay_padding)
                    .child("No new messages."),
            )
            .into_any_element()
    })
    .name("inbox")
}

/// Navigation chrome: a segmented control, tabs with panels, and a small phone frame with two tab stacks behind a
/// bottom tab bar, the Feed stack's app bar collapsing its large title over a long list.
fn navigation(demo: &Demo, _: &mut Window, cx: &mut Context<Demo>) -> AnyElement {
    let s = &demo.screens;
    let theme = cx.theme();
    let (colors, gap, radius) = (theme.colors, theme.size.overlay_padding, theme.radius.lg);
    let view = SegmentedControl::new("nav-view")
        .accessibility_id("nav-view")
        .accessibility_label("View")
        .selected(s.view)
        .segments(["Day", "Week", "Month"].map(SegmentItem::new))
        .on_change(change(cx, |screens, ix| screens.view = ix));
    let sections = [
        ("Overview", "A light, fast laptop."),
        ("Specs", "16 GB, 1 TB."),
        ("Reviews", "4.8 of 5."),
    ];
    let tabs = Tabs::new("nav-tabs")
        .accessibility_label("Sections")
        .selected(s.section)
        .tabs(sections.map(|(label, panel)| TabItem::new(label).panel(div().py(gap).child(panel))))
        .on_change(change(cx, |screens, ix| screens.section = ix));
    let stacks = s.stacks.clone();
    let icon = |round: bool| {
        div()
            .size_full()
            .border_2()
            .border_color(colors.foreground)
            .map(|this| {
                if round {
                    this.rounded_full()
                } else {
                    this.rounded_sm()
                }
            })
    };
    let bar = TabBar::new("nav-bar")
        .accessibility_label("Tabs")
        .safe_area(false)
        .selected(stacks.read(cx).selected())
        .item(TabBarItem::new("Feed").icon(icon(true)))
        .item(
            TabBarItem::new("Inbox")
                .icon(icon(false))
                .badge("2")
                .badge_label("2 unread"),
        )
        .on_select(move |ix, window, cx| {
            stacks.update(cx, |stacks, cx| stacks.select(ix, window, cx))
        });
    column(
        "screen-navigation",
        "App bar, Tab bar, Tabs and Segmented control",
        cx,
    )
    .child(view)
    .child(tabs)
    .child(
        div()
            .h(px(340.))
            .flex()
            .flex_col()
            .overflow_hidden()
            .border_1()
            .border_color(colors.border)
            .rounded(radius)
            .child(div().flex_1().min_h_0().child(s.stacks.clone()))
            .child(bar),
    )
    .into_any_element()
}

/// A listener that writes a chosen index into the screens' state.
fn change(
    cx: &Context<Demo>,
    set: impl Fn(&mut Screens, usize) + 'static,
) -> impl Fn(usize, &mut Window, &mut App) + 'static {
    let demo = cx.entity().downgrade();
    move |ix, _, cx| {
        demo.update(cx, |demo, cx| {
            set(&mut demo.screens, ix);
            cx.notify();
        })
        .ok();
    }
}
