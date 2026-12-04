//! The catalogue: every stock GTK 4 and libadwaita widget and state, one page per group, each widget under the id
//! `<page>-<item>`. Checklist: libadwaita 1.10.0's Adwaita Demo (demo/pages/) and GTK 4.24.2's Widget Factory
//! (demos/widget-factory/), read as lists of widgets only (LGPL: no code is taken). examples/widgets' Donux
//! catalogue (src/catalogue.rs) shows the same pages under the same ids. To add a widget: a line in its page's
//! builder; a new page: a row in `PAGES`.

use std::rc::Rc;

use adw::prelude::*;
use gtk::{gio, glib};

use crate::named;

/// A built page: its content, what opens its overlay once it has settled, and the motion `--record` captures.
pub struct Built {
    pub content: gtk::Widget,
    pub open: Rc<dyn Fn()>,
    pub motion: Rc<dyn Fn()>,
}

impl Built {
    fn still(content: impl IsA<gtk::Widget>) -> Self {
        Self { content: content.upcast(), open: Rc::new(|| {}), motion: Rc::new(|| {}) }
    }

    /// A page whose overlay opens after it settles; recording it records the opening.
    fn opens(content: impl IsA<gtk::Widget>, open: impl Fn() + 'static) -> Self {
        let open: Rc<dyn Fn()> = Rc::new(open);
        Self { content: content.upcast(), open: open.clone(), motion: open }
    }

    /// A still page with a motion to record.
    fn moves(content: impl IsA<gtk::Widget>, motion: impl Fn() + 'static) -> Self {
        Self { content: content.upcast(), open: Rc::new(|| {}), motion: Rc::new(motion) }
    }
}

/// One page: its name (`--page`), the window's size, and its builder.
pub struct Page {
    pub name: &'static str,
    pub size: (i32, i32),
    pub build: fn(&adw::ApplicationWindow) -> Built,
}

/// The desktop window of examples/widgets (lib.rs `open_window`).
const PHONE: (i32, i32) = (420, 720);
/// Wide enough for AdwHeaderBar's wide view switcher and floating dialogs (libadwaita's 450 sp breakpoint).
const WIDE: (i32, i32) = (800, 720);

/// The pages. To add one: a row and its builder.
pub const PAGES: [Page; 22] = [
    Page { name: "gallery", size: PHONE, build: gallery },
    Page { name: "buttons", size: WIDE, build: buttons },
    Page { name: "toggles", size: WIDE, build: toggles },
    Page { name: "entries", size: WIDE, build: entries },
    Page { name: "ranges", size: WIDE, build: ranges },
    Page { name: "rows", size: WIDE, build: rows },
    Page { name: "header", size: WIDE, build: header },
    Page { name: "tabs", size: WIDE, build: tabs },
    Page { name: "feedback", size: WIDE, build: feedback },
    Page { name: "calendar", size: WIDE, build: calendar },
    Page { name: "carousel", size: WIDE, build: carousel },
    Page { name: "split", size: WIDE, build: split },
    Page { name: "sidebar", size: WIDE, build: sidebar },
    Page { name: "popover", size: WIDE, build: popover },
    Page { name: "menu", size: WIDE, build: menu },
    Page { name: "dropdown", size: WIDE, build: dropdown },
    Page { name: "alert", size: WIDE, build: alert },
    Page { name: "dialog", size: WIDE, build: dialog },
    Page { name: "sheet", size: PHONE, build: sheet },
    Page { name: "toast", size: WIDE, build: toast },
    Page { name: "push", size: WIDE, build: push },
    Page { name: "switch", size: WIDE, build: switch },
];

const GAP: i32 = 12;

fn column(id: &str) -> gtk::Box {
    let b = named(gtk::Box::new(gtk::Orientation::Vertical, GAP), id);
    for set in [gtk::Widget::set_margin_top, gtk::Widget::set_margin_bottom, gtk::Widget::set_margin_start, gtk::Widget::set_margin_end] {
        set(b.upcast_ref(), GAP);
    }
    b
}

fn row() -> gtk::Box {
    gtk::Box::new(gtk::Orientation::Horizontal, GAP)
}

/// A page in a toolbar view under a header bar titled `title`, scrolled.
fn page(title: &str, content: &impl IsA<gtk::Widget>) -> adw::ToolbarView {
    let view = adw::ToolbarView::new();
    let bar = named(adw::HeaderBar::new(), "header-bar");
    bar.set_title_widget(Some(&adw::WindowTitle::new(title, "")));
    view.add_top_bar(&bar);
    let scroll = gtk::ScrolledWindow::builder().hscrollbar_policy(gtk::PolicyType::Never).child(content).build();
    view.set_content(Some(&scroll));
    view
}

fn button(id: &str, label: &str, classes: &[&str]) -> gtk::Button {
    let b = named(gtk::Button::with_label(label), id);
    for c in classes {
        b.add_css_class(c);
    }
    b
}

fn icon_button(id: &str, icon: &str, classes: &[&str]) -> gtk::Button {
    let b = named(gtk::Button::from_icon_name(icon), id);
    for c in classes {
        b.add_css_class(c);
    }
    b
}

fn menu_model() -> gio::Menu {
    let menu = gio::Menu::new();
    for (label, action) in [("New Window", "app.new"), ("Preferences", "app.prefs"), ("About", "app.about")] {
        menu.append(Some(label), Some(action));
    }
    menu
}

fn label(id: &str, text: &str, classes: &[&str]) -> gtk::Label {
    let l = named(gtk::Label::new(Some(text)), id);
    l.set_xalign(0.);
    for c in classes {
        l.add_css_class(c);
    }
    l
}

// ---- gallery ----------------------------------------------------------------------------------------------------

/// examples/widgets' Gallery rows (src/gallery.rs), same ids. Adwaita has no outline button: its default button
/// stands in for Outline.
fn gallery(_: &adw::ApplicationWindow) -> Built {
    const BUTTONS: [(&str, &str, &[&str], bool); 6] = [
        ("gallery-button-primary", "Primary", &["suggested-action"], true),
        ("gallery-button-secondary", "Secondary", &[], true),
        ("gallery-button-outline", "Outline", &[], true),
        ("gallery-button-ghost", "Ghost", &["flat"], true),
        ("gallery-button-danger", "Danger", &["destructive-action"], true),
        ("gallery-button-disabled", "Disabled", &["suggested-action"], false),
    ];
    const SWITCHES: [(&str, &str, bool, bool); 3] = [
        ("gallery-switch-off", "Off", false, true),
        ("gallery-switch-on", "On", true, true),
        ("gallery-switch-disabled", "Disabled", true, false),
    ];
    const CHECKBOXES: [(&str, &str, bool, bool, bool); 4] = [
        ("gallery-checkbox-unchecked", "Unchecked", false, false, true),
        ("gallery-checkbox-checked", "Checked", true, false, true),
        ("gallery-checkbox-mixed", "Mixed", false, true, true),
        ("gallery-checkbox-disabled", "Disabled", true, false, false),
    ];
    let screen = column("screen-gallery");
    for line in BUTTONS.chunks(3) {
        let line_box = row();
        for (id, text, classes, enabled) in line {
            let b = button(id, text, classes);
            b.set_sensitive(*enabled);
            line_box.append(&b);
        }
        screen.append(&line_box);
    }
    let switches = row();
    for (id, text, on, enabled) in SWITCHES {
        // The switch and its label are one row, as the Gallery's: the box carries the id.
        let cell = named(gtk::Box::new(gtk::Orientation::Horizontal, 8), id);
        let switch = gtk::Switch::builder().active(on).sensitive(enabled).valign(gtk::Align::Center).build();
        switch.update_property(&[gtk::accessible::Property::Label(text)]);
        cell.append(&switch);
        cell.append(&gtk::Label::new(Some(text)));
        switches.append(&cell);
    }
    screen.append(&switches);
    let checks = row();
    for (id, text, checked, mixed, enabled) in CHECKBOXES {
        let check = named(gtk::CheckButton::with_label(text), id);
        check.set_active(checked);
        check.set_inconsistent(mixed);
        check.set_sensitive(enabled);
        checks.append(&check);
    }
    screen.append(&checks);
    screen.append(&radios("gallery-radio", &[("gallery-radio-a", "First"), ("gallery-radio-b", "Second")]));
    let slider = named(gtk::Scale::with_range(gtk::Orientation::Horizontal, 0., 100., 1.), "gallery-slider");
    slider.set_value(40.);
    screen.append(&slider);
    let progress = named(gtk::ProgressBar::new(), "gallery-progress");
    progress.set_fraction(0.6);
    screen.append(&progress);
    Built::still(screen)
}

fn radios(id: &str, items: &[(&str, &str)]) -> gtk::Box {
    let group = named(gtk::Box::new(gtk::Orientation::Vertical, GAP), id);
    let mut first: Option<gtk::CheckButton> = None;
    for (id, text) in items {
        let radio = named(gtk::CheckButton::with_label(text), id);
        match &first {
            None => {
                radio.set_active(true);
                first = Some(radio.clone());
            }
            Some(head) => radio.set_group(Some(head)),
        }
        group.append(&radio);
    }
    group
}

// ---- buttons ----------------------------------------------------------------------------------------------------

/// Text buttons in every style class (`suggested-action`, `destructive-action`, `flat`, `pill`, `opaque`'s stock
/// neighbours), icon buttons (plain, flat, circular), toggle, linked group, split and menu buttons.
fn buttons(_: &adw::ApplicationWindow) -> Built {
    let c = column("screen-buttons");
    let styles = row();
    for (id, text, classes) in [
        ("buttons-regular", "Regular", &[][..]),
        ("buttons-suggested", "Suggested", &["suggested-action"][..]),
        ("buttons-destructive", "Destructive", &["destructive-action"][..]),
        ("buttons-flat", "Flat", &["flat"][..]),
    ] {
        styles.append(&button(id, text, classes));
    }
    c.append(&styles);
    let disabled = row();
    for (id, text, classes) in [
        ("buttons-regular-disabled", "Regular", &[][..]),
        ("buttons-suggested-disabled", "Suggested", &["suggested-action"][..]),
        ("buttons-destructive-disabled", "Destructive", &["destructive-action"][..]),
        ("buttons-flat-disabled", "Flat", &["flat"][..]),
    ] {
        let b = button(id, text, classes);
        b.set_sensitive(false);
        disabled.append(&b);
    }
    c.append(&disabled);
    // Hover and press, forced through the state flags GTK's CSS matches (`:hover`, `:active`).
    for (state, flag) in [("hover", gtk::StateFlags::PRELIGHT), ("active", gtk::StateFlags::ACTIVE)] {
        let line = row();
        for (style, text, classes) in [
            ("regular", "Regular", &[][..]),
            ("suggested", "Suggested", &["suggested-action"][..]),
            ("destructive", "Destructive", &["destructive-action"][..]),
            ("flat", "Flat", &["flat"][..]),
        ] {
            let b = button(&format!("buttons-{style}-{state}"), text, classes);
            b.set_state_flags(flag, false);
            line.append(&b);
        }
        c.append(&line);
    }
    let pills = row();
    pills.append(&button("buttons-pill", "Pill", &["pill"]));
    pills.append(&button("buttons-pill-suggested", "Pill Suggested", &["pill", "suggested-action"]));
    c.append(&pills);
    let icons = row();
    icons.append(&icon_button("buttons-icon", "edit-copy-symbolic", &[]));
    icons.append(&icon_button("buttons-icon-flat", "edit-copy-symbolic", &["flat"]));
    icons.append(&icon_button("buttons-circular", "list-add-symbolic", &["circular"]));
    icons.append(&icon_button("buttons-circular-suggested", "list-add-symbolic", &["circular", "suggested-action"]));
    let content = named(gtk::Button::new(), "buttons-icon-label");
    let inner = adw::ButtonContent::new();
    inner.set_icon_name("document-open-symbolic");
    inner.set_label("Open");
    content.set_child(Some(&inner));
    icons.append(&content);
    c.append(&icons);
    let toggles = row();
    toggles.append(&named(gtk::ToggleButton::with_label("Toggle off"), "buttons-toggle-off"));
    let on = named(gtk::ToggleButton::with_label("Toggle on"), "buttons-toggle-on");
    on.set_active(true);
    toggles.append(&on);
    let flat_on = named(gtk::ToggleButton::with_label("Flat on"), "buttons-toggle-flat-on");
    flat_on.add_css_class("flat");
    flat_on.set_active(true);
    toggles.append(&flat_on);
    c.append(&toggles);
    let linked = named(gtk::Box::new(gtk::Orientation::Horizontal, 0), "buttons-linked");
    linked.add_css_class("linked");
    for (id, text) in [("buttons-linked-a", "Left"), ("buttons-linked-b", "Center"), ("buttons-linked-c", "Right")] {
        linked.append(&button(id, text, &[]));
    }
    let menus = row();
    menus.append(&linked);
    let split = named(adw::SplitButton::new(), "buttons-split");
    split.set_label("Split");
    split.set_menu_model(Some(&menu_model()));
    menus.append(&split);
    let menu = named(gtk::MenuButton::new(), "buttons-menu");
    menu.set_label("Menu");
    menu.set_menu_model(Some(&menu_model()));
    menus.append(&menu);
    let menu_icon = named(gtk::MenuButton::new(), "buttons-menu-icon");
    menu_icon.set_icon_name("open-menu-symbolic");
    menu_icon.set_menu_model(Some(&menu_model()));
    menus.append(&menu_icon);
    c.append(&menus);
    Built::still(page("Buttons", &c))
}

// ---- toggles ----------------------------------------------------------------------------------------------------

/// Switches, check boxes, radios and toggle groups (plain, `flat`, `round`), each in its states.
fn toggles(_: &adw::ApplicationWindow) -> Built {
    let c = column("screen-toggles");
    let switches = row();
    for (id, on, enabled) in [
        ("toggles-switch-off", false, true),
        ("toggles-switch-on", true, true),
        ("toggles-switch-off-disabled", false, false),
        ("toggles-switch-on-disabled", true, false),
    ] {
        switches.append(&named(gtk::Switch::builder().active(on).sensitive(enabled).valign(gtk::Align::Center).build(), id));
    }
    c.append(&switches);
    let checks = row();
    for (id, text, checked, mixed, enabled) in [
        ("toggles-check-off", "Off", false, false, true),
        ("toggles-check-on", "On", true, false, true),
        ("toggles-check-mixed", "Mixed", false, true, true),
        ("toggles-check-off-disabled", "Off", false, false, false),
        ("toggles-check-on-disabled", "On", true, false, false),
    ] {
        let check = named(gtk::CheckButton::with_label(text), id);
        check.set_active(checked);
        check.set_inconsistent(mixed);
        check.set_sensitive(enabled);
        checks.append(&check);
    }
    c.append(&checks);
    let radios_row = row();
    radios_row.append(&radios("toggles-radio", &[("toggles-radio-on", "Selected"), ("toggles-radio-off", "Not selected")]));
    let disabled = named(gtk::CheckButton::with_label("Disabled"), "toggles-radio-disabled");
    disabled.set_group(Some(&gtk::CheckButton::new()));
    disabled.set_sensitive(false);
    radios_row.append(&disabled);
    c.append(&radios_row);
    for (id, classes) in [("toggles-group", &[][..]), ("toggles-group-flat", &["flat"][..]), ("toggles-group-round", &["round"][..])] {
        let group = named(adw::ToggleGroup::new(), id);
        for (name, text) in [("day", "Day"), ("week", "Week"), ("month", "Month")] {
            group.add(adw::Toggle::builder().name(name).label(text).build());
        }
        group.set_active_name(Some("week"));
        for cl in classes {
            group.add_css_class(cl);
        }
        group.set_halign(gtk::Align::Start);
        c.append(&group);
    }
    Built::still(page("Toggles", &c))
}

/// The switch flipping on, for `--record`.
fn switch(_: &adw::ApplicationWindow) -> Built {
    let c = column("screen-switch");
    let s = named(gtk::Switch::builder().halign(gtk::Align::Start).build(), "switch-motion");
    c.append(&s);
    let group = named(adw::ToggleGroup::new(), "switch-group");
    for (name, text) in [("a", "First"), ("b", "Second"), ("c", "Third")] {
        group.add(adw::Toggle::builder().name(name).label(text).build());
    }
    group.set_active_name(Some("a"));
    group.set_halign(gtk::Align::Start);
    c.append(&group);
    Built::moves(page("Switch", &c), move || {
        s.set_active(true);
        group.set_active_name(Some("c"));
    })
}

// ---- entries ----------------------------------------------------------------------------------------------------

/// Text entries (placeholder, text, password, search, error, warning, success, disabled), spin buttons, a drop-down.
fn entries(_: &adw::ApplicationWindow) -> Built {
    let c = column("screen-entries");
    let entry = |id: &str, text: &str, placeholder: &str, classes: &[&str]| {
        let e = named(gtk::Entry::new(), id);
        e.set_text(text);
        e.set_placeholder_text(Some(placeholder));
        for cl in classes {
            e.add_css_class(cl);
        }
        e
    };
    let a = row();
    a.append(&entry("entries-placeholder", "", "Placeholder", &[]));
    a.append(&entry("entries-text", "Text", "", &[]));
    let disabled = entry("entries-disabled", "Disabled", "", &[]);
    disabled.set_sensitive(false);
    a.append(&disabled);
    c.append(&a);
    let b = row();
    b.append(&entry("entries-error", "Error", "", &["error"]));
    b.append(&entry("entries-warning", "Warning", "", &["warning"]));
    b.append(&entry("entries-success", "Success", "", &["success"]));
    c.append(&b);
    let d = row();
    let password = named(gtk::PasswordEntry::new(), "entries-password");
    password.set_text("secret");
    password.set_show_peek_icon(true);
    d.append(&password);
    let search = named(gtk::SearchEntry::new(), "entries-search");
    search.set_placeholder_text(Some("Search"));
    d.append(&search);
    c.append(&d);
    let e = row();
    let spin = named(gtk::SpinButton::with_range(0., 100., 1.), "entries-spin");
    spin.set_value(42.);
    e.append(&spin);
    let vspin = named(gtk::SpinButton::with_range(0., 100., 1.), "entries-spin-vertical");
    vspin.set_orientation(gtk::Orientation::Vertical);
    vspin.set_value(7.);
    e.append(&vspin);
    let drop = named(gtk::DropDown::from_strings(&["Apple", "Banana", "Cherry"]), "entries-dropdown");
    drop.set_valign(gtk::Align::Start);
    e.append(&drop);
    c.append(&e);
    Built::still(page("Entries", &c))
}

// ---- ranges -----------------------------------------------------------------------------------------------------

/// Scales (plain, with marks, disabled, vertical), progress bars (plain, `osd`), level bars (continuous, discrete,
/// at each offset), spinners.
fn ranges(_: &adw::ApplicationWindow) -> Built {
    let c = column("screen-ranges");
    let scale = |id: &str, value: f64| {
        let s = named(gtk::Scale::with_range(gtk::Orientation::Horizontal, 0., 100., 1.), id);
        s.set_value(value);
        s.set_hexpand(true);
        s
    };
    c.append(&scale("ranges-scale", 40.));
    let marks = scale("ranges-scale-marks", 50.);
    for m in [0., 25., 50., 75., 100.] {
        marks.add_mark(m, gtk::PositionType::Bottom, None);
    }
    c.append(&marks);
    let disabled = scale("ranges-scale-disabled", 60.);
    disabled.set_sensitive(false);
    c.append(&disabled);
    let progress = |id: &str, fraction: f64, classes: &[&str]| {
        let p = named(gtk::ProgressBar::new(), id);
        p.set_fraction(fraction);
        for cl in classes {
            p.add_css_class(cl);
        }
        p
    };
    c.append(&progress("ranges-progress", 0.6, &[]));
    c.append(&progress("ranges-progress-osd", 0.6, &["osd"]));
    for (id, value) in [("ranges-level-low", 0.2), ("ranges-level-high", 0.6), ("ranges-level-full", 1.)] {
        let l = named(gtk::LevelBar::for_interval(0., 1.), id);
        l.set_value(value);
        c.append(&l);
    }
    let discrete = named(gtk::LevelBar::for_interval(0., 5.), "ranges-level-discrete");
    discrete.set_mode(gtk::LevelBarMode::Discrete);
    discrete.set_value(3.);
    c.append(&discrete);
    let spinners = row();
    for (id, size) in [("ranges-spinner-16", 16), ("ranges-spinner-32", 32), ("ranges-spinner-64", 64)] {
        let s = named(adw::Spinner::new(), id);
        s.set_size_request(size, size);
        spinners.append(&s);
    }
    let vertical = named(gtk::Scale::with_range(gtk::Orientation::Vertical, 0., 100., 1.), "ranges-scale-vertical");
    vertical.set_value(30.);
    vertical.set_size_request(-1, 120);
    spinners.append(&vertical);
    c.append(&spinners);
    Built::still(page("Ranges", &c))
}

// ---- rows -------------------------------------------------------------------------------------------------------

/// Preference groups of boxed-list rows: action (title, subtitle, suffix, activatable), switch, combo, spin, entry,
/// password, expander (closed and open), button rows; a plain `boxed-list` list box; a `card`.
fn rows(_: &adw::ApplicationWindow) -> Built {
    let prefs = named(adw::PreferencesPage::new(), "screen-rows");
    let group = named(adw::PreferencesGroup::new(), "rows-group");
    group.set_title("Group");
    group.set_description(Some("A description under the title"));
    let action = named(adw::ActionRow::builder().title("Action row").subtitle("Subtitle").activatable(true).build(), "rows-action");
    action.add_suffix(&gtk::Image::from_icon_name("go-next-symbolic"));
    group.add(&action);
    group.add(&named(adw::ActionRow::builder().title("Title only").build(), "rows-title"));
    group.add(&named(adw::SwitchRow::builder().title("Switch row").active(true).build(), "rows-switch"));
    group.add(&named(
        adw::ComboRow::builder().title("Combo row").model(&gtk::StringList::new(&["Apple", "Banana"])).build(),
        "rows-combo",
    ));
    let spin = named(adw::SpinRow::with_range(0., 100., 1.), "rows-spin");
    spin.set_title("Spin row");
    spin.set_value(5.);
    group.add(&spin);
    prefs.add(&group);
    let second = named(adw::PreferencesGroup::new(), "rows-group-entries");
    second.set_title("Entries");
    second.add(&named(adw::EntryRow::builder().title("Entry row").build(), "rows-entry"));
    let filled = named(adw::EntryRow::builder().title("Name").text("Ada").build(), "rows-entry-filled");
    second.add(&filled);
    let password = named(adw::PasswordEntryRow::new(), "rows-password");
    password.set_title("Password");
    second.add(&password);
    let closed = named(adw::ExpanderRow::builder().title("Expander row").subtitle("Closed").build(), "rows-expander");
    closed.add_row(&adw::ActionRow::builder().title("Hidden").build());
    second.add(&closed);
    let open = named(adw::ExpanderRow::builder().title("Expander row").subtitle("Open").expanded(true).build(), "rows-expander-open");
    open.add_row(&named(adw::ActionRow::builder().title("Nested row").build(), "rows-expander-child"));
    second.add(&open);
    second.add(&named(adw::ButtonRow::builder().title("Button row").start_icon_name("list-add-symbolic").build(), "rows-button"));
    prefs.add(&second);
    let third = named(adw::PreferencesGroup::new(), "rows-group-plain");
    third.set_title("Boxed list and card");
    let list = named(gtk::ListBox::new(), "rows-boxed-list");
    list.add_css_class("boxed-list");
    list.set_selection_mode(gtk::SelectionMode::None);
    for (id, text) in [("rows-boxed-a", "First"), ("rows-boxed-b", "Second")] {
        let r = named(gtk::ListBoxRow::new(), id);
        let l = gtk::Label::new(Some(text));
        l.set_xalign(0.);
        l.set_margin_top(GAP);
        l.set_margin_bottom(GAP);
        l.set_margin_start(GAP);
        r.set_child(Some(&l));
        list.append(&r);
    }
    third.add(&list);
    let card = named(gtk::Box::new(gtk::Orientation::Vertical, 6), "rows-card");
    card.add_css_class("card");
    card.set_margin_top(GAP);
    for (id, text, classes) in [("rows-card-title", "Card", &["heading"][..]), ("rows-card-body", "A box with the card style class.", &[][..])] {
        let l = label(id, text, classes);
        l.set_margin_start(GAP);
        l.set_margin_end(GAP);
        card.append(&l);
    }
    card.first_child().expect("a title").set_margin_top(GAP);
    card.last_child().expect("a body").set_margin_bottom(GAP);
    third.add(&card);
    prefs.add(&third);
    let view = adw::ToolbarView::new();
    let bar = named(adw::HeaderBar::new(), "header-bar");
    bar.set_title_widget(Some(&adw::WindowTitle::new("Rows", "")));
    view.add_top_bar(&bar);
    view.set_content(Some(&prefs));
    Built::still(view)
}

// ---- header bar and view switchers --------------------------------------------------------------------------------

/// A header bar with a wide view switcher, start and end buttons, a raised toolbar view; an inline view switcher; a
/// view switcher bar at the bottom; the type ramp's style classes.
fn header(_: &adw::ApplicationWindow) -> Built {
    let stack = adw::ViewStack::new();
    let c = column("screen-header");
    for (id, text, classes) in [
        ("type-title-1", "Title 1", &["title-1"][..]),
        ("type-title-2", "Title 2", &["title-2"][..]),
        ("type-title-3", "Title 3", &["title-3"][..]),
        ("type-title-4", "Title 4", &["title-4"][..]),
        ("type-heading", "Heading", &["heading"][..]),
        ("type-body", "Body text", &["body"][..]),
        ("type-caption-heading", "Caption heading", &["caption-heading"][..]),
        ("type-caption", "Caption", &["caption"][..]),
        ("type-dim", "Dimmed label", &["dimmed"][..]),
        ("type-monospace", "Monospace", &["monospace"][..]),
        ("type-plain", "Plain label", &[][..]),
    ] {
        c.append(&label(id, text, classes));
    }
    let inline = named(adw::InlineViewSwitcher::new(), "header-inline-switcher");
    let inner = adw::ViewStack::new();
    for (name, text) in [("a", "Albums"), ("b", "Artists"), ("c", "Songs")] {
        inner.add_titled(&gtk::Label::new(Some(text)), Some(name), text);
    }
    inline.set_stack(Some(&inner));
    inline.set_halign(gtk::Align::Start);
    c.append(&inline);
    for (name, text, icon) in [("music", "Music", "folder-music-symbolic"), ("photos", "Photos", "folder-pictures-symbolic"), ("videos", "Videos", "folder-videos-symbolic")] {
        let content = if name == "music" { c.clone().upcast::<gtk::Widget>() } else { gtk::Label::new(Some(text)).upcast() };
        stack.add_titled_with_icon(&content, Some(name), text, icon);
    }
    let view = adw::ToolbarView::new();
    view.set_top_bar_style(adw::ToolbarStyle::Raised);
    let bar = named(adw::HeaderBar::new(), "header-bar");
    let switcher = named(adw::ViewSwitcher::new(), "header-switcher");
    switcher.set_stack(Some(&stack));
    switcher.set_policy(adw::ViewSwitcherPolicy::Wide);
    bar.set_title_widget(Some(&switcher));
    bar.pack_start(&icon_button("header-start", "list-add-symbolic", &[]));
    let menu = named(gtk::MenuButton::new(), "header-menu");
    menu.set_icon_name("open-menu-symbolic");
    menu.set_menu_model(Some(&menu_model()));
    bar.pack_end(&menu);
    view.add_top_bar(&bar);
    view.set_content(Some(&stack));
    let bottom = named(adw::ViewSwitcherBar::new(), "header-switcher-bar");
    bottom.set_stack(Some(&stack));
    bottom.set_reveal(true);
    view.add_bottom_bar(&bottom);
    Built::still(view)
}

// ---- tabs -------------------------------------------------------------------------------------------------------

/// A tab bar over a tab view: three tabs, one selected, one pinned... libadwaita's own look for each.
fn tabs(_: &adw::ApplicationWindow) -> Built {
    let tab_view = named(adw::TabView::new(), "tabs-view");
    for (i, text) in ["Home", "Documents", "Downloads"].iter().enumerate() {
        let page = tab_view.append(&gtk::Label::new(Some(text)));
        page.set_title(text);
        if i == 0 {
            tab_view.set_selected_page(&page);
        }
    }
    let bar = named(adw::TabBar::new(), "tabs-bar");
    bar.set_view(Some(&tab_view));
    bar.set_autohide(false);
    let view = adw::ToolbarView::new();
    let header = named(adw::HeaderBar::new(), "header-bar");
    header.set_title_widget(Some(&adw::WindowTitle::new("Tabs", "")));
    view.add_top_bar(&header);
    view.add_top_bar(&bar);
    view.set_content(Some(&tab_view));
    Built::still(view)
}

// ---- feedback ---------------------------------------------------------------------------------------------------

/// A banner, a status page, avatars (sizes, initials, none), a tooltip-styled label and an OSD toolbar.
fn feedback(_: &adw::ApplicationWindow) -> Built {
    let c = gtk::Box::new(gtk::Orientation::Vertical, 0);
    let banner = named(adw::Banner::builder().title("Metered network").button_label("Settings").revealed(true).build(), "feedback-banner");
    c.append(&banner);
    let status = named(adw::StatusPage::builder().icon_name("folder-documents-symbolic").title("No Documents").description("Documents you open appear here").build(), "feedback-status");
    let open = button("feedback-status-button", "Open", &["pill", "suggested-action"]);
    open.set_halign(gtk::Align::Center);
    status.set_child(Some(&open));
    status.set_vexpand(true);
    c.append(&status);
    let avatars = row();
    avatars.set_margin_start(GAP);
    avatars.set_margin_bottom(GAP);
    for (id, size, text, initials) in [
        ("feedback-avatar-24", 24, "Ada Lovelace", true),
        ("feedback-avatar-32", 32, "Ada Lovelace", true),
        ("feedback-avatar-48", 48, "Grace Hopper", true),
        ("feedback-avatar-64", 64, "Alan Turing", true),
        ("feedback-avatar-none", 48, "", false),
    ] {
        avatars.append(&named(adw::Avatar::new(size, Some(text), initials), id));
    }
    c.append(&avatars);
    let osd = named(gtk::Box::new(gtk::Orientation::Horizontal, 6), "feedback-osd");
    osd.add_css_class("osd");
    osd.add_css_class("toolbar");
    osd.append(&icon_button("feedback-osd-play", "media-playback-start-symbolic", &[]));
    osd.append(&icon_button("feedback-osd-next", "media-skip-forward-symbolic", &[]));
    osd.set_halign(gtk::Align::Start);
    osd.set_margin_start(GAP);
    osd.set_margin_bottom(GAP);
    c.append(&osd);
    Built::still(page("Feedback", &c))
}

// ---- calendar ---------------------------------------------------------------------------------------------------

/// GtkCalendar on a fixed day (2026-12-04), so both apps show the same month.
fn calendar(_: &adw::ApplicationWindow) -> Built {
    let c = column("screen-calendar");
    let cal = named(gtk::Calendar::new(), "calendar");
    cal.set_year(2026);
    cal.set_month(11);
    cal.set_day(4);
    cal.set_halign(gtk::Align::Start);
    c.append(&cal);
    Built::still(page("Calendar", &c))
}

// ---- carousel ---------------------------------------------------------------------------------------------------

/// A carousel of three pages with dot and line indicators; the motion scrolls to the next page.
fn carousel(_: &adw::ApplicationWindow) -> Built {
    let c = column("screen-carousel");
    let car = named(adw::Carousel::new(), "carousel");
    for i in 1..=3 {
        let p = named(gtk::Box::new(gtk::Orientation::Vertical, 0), &format!("carousel-page-{i}"));
        p.add_css_class("card");
        p.set_size_request(-1, 200);
        p.set_hexpand(true);
        p.set_margin_start(GAP);
        p.set_margin_end(GAP);
        let l = gtk::Label::new(Some(&format!("Page {i}")));
        l.add_css_class("title-1");
        l.set_vexpand(true);
        p.append(&l);
        car.append(&p);
    }
    c.append(&car);
    let dots = named(adw::CarouselIndicatorDots::new(), "carousel-dots");
    dots.set_carousel(Some(&car));
    c.append(&dots);
    let lines = named(adw::CarouselIndicatorLines::new(), "carousel-lines");
    lines.set_carousel(Some(&car));
    c.append(&lines);
    let target = car.nth_page(1);
    Built::moves(page("Carousel", &c), move || car.scroll_to(&target, true))
}

// ---- split views ------------------------------------------------------------------------------------------------

/// A navigation split view (sidebar list and content), side by side at this width.
fn split(_: &adw::ApplicationWindow) -> Built {
    let list = named(gtk::ListBox::new(), "split-sidebar-list");
    list.add_css_class("navigation-sidebar");
    for (i, text) in ["Inbox", "Starred", "Sent", "Drafts"].iter().enumerate() {
        let r = named(gtk::ListBoxRow::new(), &format!("split-sidebar-{i}"));
        let l = gtk::Label::new(Some(text));
        l.set_xalign(0.);
        r.set_child(Some(&l));
        list.append(&r);
    }
    list.select_row(list.row_at_index(0).as_ref());
    let side = adw::ToolbarView::new();
    side.add_top_bar(&adw::HeaderBar::new());
    side.set_content(Some(&list));
    let content = adw::ToolbarView::new();
    content.add_top_bar(&adw::HeaderBar::new());
    content.set_content(Some(&adw::StatusPage::builder().title("Inbox").build()));
    let view = named(adw::NavigationSplitView::new(), "split-view");
    view.set_sidebar(Some(&adw::NavigationPage::new(&side, "Mail")));
    view.set_content(Some(&adw::NavigationPage::new(&content, "Inbox")));
    Built::still(view)
}

/// libadwaita 1.9's sidebar (AdwSidebar) in an overlay split view.
fn sidebar(_: &adw::ApplicationWindow) -> Built {
    let bar = named(adw::Sidebar::new(), "sidebar");
    let section = adw::SidebarSection::new();
    for (text, icon) in [("Home", "user-home-symbolic"), ("Music", "folder-music-symbolic"), ("Trash", "user-trash-symbolic")] {
        let item = adw::SidebarItem::new(text);
        item.set_icon_name(Some(icon));
        section.append(item);
    }
    bar.append(section);
    let side = adw::ToolbarView::new();
    side.add_top_bar(&adw::HeaderBar::new());
    side.set_content(Some(&bar));
    let content = adw::ToolbarView::new();
    content.add_top_bar(&adw::HeaderBar::new());
    content.set_content(Some(&adw::StatusPage::builder().title("Home").build()));
    let view = named(adw::OverlaySplitView::new(), "sidebar-view");
    view.set_sidebar(Some(&side));
    view.set_content(Some(&content));
    Built::still(view)
}

// ---- overlays -----------------------------------------------------------------------------------------------------

/// A page with one button in the middle that anchors an overlay.
fn anchor(id: &str, title: &str) -> (adw::ToolbarView, gtk::Box) {
    let c = column(&format!("screen-{id}"));
    c.set_valign(gtk::Align::Start);
    (page(title, &c), c)
}

/// A plain popover with a label and a button, popped from a menu button.
fn popover(_: &adw::ApplicationWindow) -> Built {
    let (view, c) = anchor("popover", "Popover");
    let pop = named(gtk::Popover::new(), "popover");
    let inner = gtk::Box::new(gtk::Orientation::Vertical, 6);
    inner.append(&label("popover-label", "A popover", &[]));
    inner.append(&button("popover-button", "Action", &[]));
    pop.set_child(Some(&inner));
    let open = named(gtk::MenuButton::new(), "popover-anchor");
    open.set_label("Popover");
    open.set_popover(Some(&pop));
    open.set_halign(gtk::Align::Center);
    c.append(&open);
    Built::opens(view, move || pop.popup())
}

/// A menu from a menu model (GtkPopoverMenu), with a section and a submenu row.
fn menu(_: &adw::ApplicationWindow) -> Built {
    let (view, c) = anchor("menu", "Menu");
    let model = menu_model();
    let section = gio::Menu::new();
    section.append(Some("Keyboard Shortcuts"), Some("app.shortcuts"));
    let sub = gio::Menu::new();
    sub.append(Some("One"), Some("app.one"));
    section.append_submenu(Some("More"), &sub);
    model.append_section(None, &section);
    let pop = named(gtk::PopoverMenu::from_model(Some(&model)), "menu");
    let open = named(gtk::MenuButton::new(), "menu-anchor");
    open.set_icon_name("open-menu-symbolic");
    open.set_popover(Some(&pop));
    open.set_halign(gtk::Align::Center);
    c.append(&open);
    Built::opens(view, move || pop.popup())
}

/// A drop-down's list popover, open.
fn dropdown(_: &adw::ApplicationWindow) -> Built {
    let (view, c) = anchor("dropdown", "Drop-down");
    let drop = named(gtk::DropDown::from_strings(&["Apple", "Banana", "Cherry"]), "dropdown");
    drop.set_halign(gtk::Align::Center);
    c.append(&drop);
    Built::opens(view, move || {
        drop.activate();
    })
}

/// An alert dialog with a cancel and a destructive response.
fn alert(window: &adw::ApplicationWindow) -> Built {
    let (view, c) = anchor("alert", "Alert");
    c.append(&label("alert-behind", "Behind the dialog", &[]));
    let window = window.clone();
    Built::opens(view, move || {
        let dialog = named(adw::AlertDialog::new(Some("Delete File?"), Some("It will be gone for good.")), "alert");
        dialog.add_responses(&[("cancel", "Cancel"), ("delete", "Delete")]);
        dialog.set_response_appearance("delete", adw::ResponseAppearance::Destructive);
        dialog.present(Some(&window));
    })
}

/// A floating dialog with a header bar and a preference group.
fn dialog(window: &adw::ApplicationWindow) -> Built {
    let (view, c) = anchor("dialog", "Dialog");
    c.append(&label("dialog-behind", "Behind the dialog", &[]));
    let window = window.clone();
    Built::opens(view, move || {
        let group = adw::PreferencesGroup::new();
        group.add(&adw::SwitchRow::builder().title("Option").build());
        let body = column("dialog-body");
        body.append(&group);
        let inner = adw::ToolbarView::new();
        inner.add_top_bar(&named(adw::HeaderBar::new(), "dialog-header"));
        inner.set_content(Some(&body));
        let d = named(adw::Dialog::builder().title("Dialog").content_width(360).child(&inner).build(), "dialog");
        d.present(Some(&window));
    })
}

/// A bottom sheet over a page, open.
fn sheet(_: &adw::ApplicationWindow) -> Built {
    let (view, c) = anchor("sheet", "Bottom sheet");
    c.append(&label("sheet-behind", "Behind the sheet", &[]));
    let body = column("sheet-body");
    body.append(&label("sheet-title", "Sheet", &["title-2"]));
    body.append(&label("sheet-text", "A bottom sheet's content.", &[]));
    let s = named(adw::BottomSheet::new(), "sheet");
    s.set_content(Some(&view));
    s.set_sheet(Some(&body));
    Built::opens(s.clone(), move || s.set_open(true))
}

/// A toast with a button, shown over a page.
fn toast(_: &adw::ApplicationWindow) -> Built {
    let (view, c) = anchor("toast", "Toast");
    c.append(&label("toast-behind", "Behind the toast", &[]));
    let overlay = named(adw::ToastOverlay::new(), "toast-overlay");
    overlay.set_child(Some(&view));
    let o = overlay.clone();
    Built::opens(overlay, move || {
        o.add_toast(adw::Toast::builder().title("File deleted").button_label("Undo").timeout(0).build());
    })
}

/// A navigation view pushing a second page.
fn push(_: &adw::ApplicationWindow) -> Built {
    let nav = named(adw::NavigationView::new(), "push-view");
    let first = column("push-first-body");
    first.append(&label("push-first-label", "First page", &["title-1"]));
    let first_view = page("First", &first);
    nav.add(&adw::NavigationPage::new(&first_view, "First"));
    let n = nav.clone();
    Built::opens(nav, move || {
        let second = column("push-second-body");
        second.append(&label("push-second-label", "Second page", &["title-1"]));
        n.push(&adw::NavigationPage::new(&page("Second", &second), "Second"));
    })
}

// `glib` is used by the builders' closures in some gtk4-rs versions only.
#[allow(unused_imports)]
use glib as _;
