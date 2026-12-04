//! The GTK 4 + libadwaita reference app's Gallery (docs/refapps.md): GTK's stock widgets in the rows of
//! examples/widgets' Gallery (src/gallery.rs), each under the same id as its widget name, which AT-SPI reports as
//! the accessible id, so scripts/presets-checks.py crops both apps the same way. The twin for Donux. Our own code,
//! Apache-2.0. `--appearance light|dark` as the demo's launch option; none follows the system.

use adw::prelude::*;
use gtk::prelude::*;

const APP_ID: &str = "io.github.xuckless.parallax.refapp.gtk";
const GAP: i32 = 16;

/// The buttons: (id, label, css classes, enabled). Adwaita's own classes give the variants. To add a row: here and
/// in examples/widgets/a11y/gallery.json.
const BUTTONS: [(&str, &str, &[&str], bool); 6] = [
    ("gallery-button-primary", "Primary", &["suggested-action"], true),
    ("gallery-button-secondary", "Secondary", &[], true),
    // Adwaita has no outline button: its default button is the stock look to measure against.
    ("gallery-button-outline", "Outline", &[], true),
    ("gallery-button-ghost", "Ghost", &["flat"], true),
    ("gallery-button-danger", "Danger", &["destructive-action"], true),
    ("gallery-button-disabled", "Disabled", &["suggested-action"], false),
];
/// The switches: (id, label, on, enabled).
const SWITCHES: [(&str, &str, bool, bool); 3] = [
    ("gallery-switch-off", "Off", false, true),
    ("gallery-switch-on", "On", true, true),
    ("gallery-switch-disabled", "Disabled", true, false),
];
/// The check boxes: (id, label, checked, mixed, enabled).
const CHECKBOXES: [(&str, &str, bool, bool, bool); 4] = [
    ("gallery-checkbox-unchecked", "Unchecked", false, false, true),
    ("gallery-checkbox-checked", "Checked", true, false, true),
    ("gallery-checkbox-mixed", "Mixed", false, true, true),
    ("gallery-checkbox-disabled", "Disabled", true, false, false),
];
/// The radio buttons, the first selected: (id, label).
const RADIOS: [(&str, &str); 2] = [("gallery-radio-a", "First"), ("gallery-radio-b", "Second")];

fn row() -> gtk::Box {
    gtk::Box::new(gtk::Orientation::Horizontal, GAP)
}

fn named<W: IsA<gtk::Widget>>(widget: W, id: &str) -> W {
    widget.set_widget_name(id);
    widget
}

fn gallery() -> gtk::Box {
    let screen = named(gtk::Box::new(gtk::Orientation::Vertical, GAP), "screen-gallery");
    screen.set_margin_top(GAP);
    screen.set_margin_bottom(GAP);
    screen.set_margin_start(GAP);
    screen.set_margin_end(GAP);
    // Two lines of three: a wrapping row's order, at the demo's width.
    for line in BUTTONS.chunks(3) {
        let line_box = row();
        for (id, label, classes, enabled) in line {
            let button = named(gtk::Button::with_label(label), id);
            button.set_css_classes(classes);
            button.set_sensitive(*enabled);
            line_box.append(&button);
        }
        screen.append(&line_box);
    }
    let switches = row();
    for (id, label, on, enabled) in SWITCHES {
        // The switch and its label are one row, as the Gallery's: the box carries the id, the switch its name.
        let cell = named(gtk::Box::new(gtk::Orientation::Horizontal, 8), id);
        let switch = gtk::Switch::builder().active(on).sensitive(enabled).valign(gtk::Align::Center).build();
        switch.update_property(&[gtk::accessible::Property::Label(label)]);
        cell.append(&switch);
        cell.append(&gtk::Label::new(Some(label)));
        switches.append(&cell);
    }
    screen.append(&switches);
    let checks = row();
    for (id, label, checked, mixed, enabled) in CHECKBOXES {
        let check = named(gtk::CheckButton::with_label(label), id);
        check.set_active(checked);
        check.set_inconsistent(mixed);
        check.set_sensitive(enabled);
        checks.append(&check);
    }
    screen.append(&checks);
    let radios = named(gtk::Box::new(gtk::Orientation::Vertical, GAP), "gallery-radio");
    let mut first: Option<gtk::CheckButton> = None;
    for (id, label) in RADIOS {
        let radio = named(gtk::CheckButton::with_label(label), id);
        match &first {
            None => {
                radio.set_active(true);
                first = Some(radio.clone());
            }
            Some(group) => radio.set_group(Some(group)),
        }
        radios.append(&radio);
    }
    screen.append(&radios);
    let slider = named(gtk::Scale::with_range(gtk::Orientation::Horizontal, 0., 100., 1.), "gallery-slider");
    slider.set_value(40.);
    slider.set_draw_value(false);
    screen.append(&slider);
    let progress = named(gtk::ProgressBar::new(), "gallery-progress");
    progress.set_fraction(0.6);
    screen.append(&progress);
    screen
}

fn main() -> adw::glib::ExitCode {
    let args: Vec<String> = std::env::args().collect();
    let scheme = match args.iter().position(|a| a == "--appearance").and_then(|i| args.get(i + 1)).map(String::as_str) {
        Some("dark") => adw::ColorScheme::ForceDark,
        Some("light") => adw::ColorScheme::ForceLight,
        _ => adw::ColorScheme::Default,
    };
    let app = adw::Application::builder().application_id(APP_ID).build();
    app.connect_activate(move |app| {
        adw::StyleManager::default().set_color_scheme(scheme);
        let window = adw::ApplicationWindow::builder()
            .application(app)
            .title("Parallax Gallery")
            .default_width(420)
            .default_height(720)
            .content(&gallery())
            .build();
        window.present();
    });
    // The arguments above are ours, not GApplication's.
    app.run_with_args::<&str>(&[])
}
