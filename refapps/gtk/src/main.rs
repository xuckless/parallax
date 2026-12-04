//! The GTK 4 + libadwaita reference app (docs/refapps.md): GTK's and libadwaita's stock widgets, every one under an
//! id that AT-SPI reports as its accessible id, so scripts/presets-checks.py crops both apps the same way. The twin
//! for Donux. Our own code, Apache-2.0.
//!
//! Pages: `gallery` (examples/widgets' Gallery rows) and the catalogue (pages.rs: every stock widget and state of
//! Adwaita Demo and GTK Widget Factory, read as a checklist only). Launch options:
//!
//! - `--appearance light|dark`: default light.
//! - `--page <name>`: the page shown (default `gallery`).
//! - `--measure <dir>`: after the page settles, write `<page>-<appearance>.png` (the window, drawn by GTK's own
//!   renderer) and `.json` (every id'd widget and its CSS nodes: bounds, colour, font), then quit. Popovers are
//!   their own surfaces: each is written as `<page>-<appearance>-<id>.png`, its nodes in its own coordinates.
//! - `--record <dir>`: run the page's motion and write each frame after it is painted, named by its frame-clock
//!   time in µs, then quit.
//!
//! scripts/gtk-ref.sh runs it in Fedora 45's GNOME 51 (headless) and scripts/gtk-ref-measure.py reads the output.

mod pages;

use std::{cell::RefCell, path::PathBuf, rc::Rc, time::Duration};

use adw::prelude::*;
use gtk::{gdk, glib, graphene};

const APP_ID: &str = "io.github.xuckless.parallax.refapp.gtk";
/// How long a page gets to settle (animations, fonts) before it is measured.
const SETTLE: Duration = Duration::from_millis(1500);
/// How long a motion is recorded for: longer than every libadwaita transition.
const RECORD: Duration = Duration::from_millis(1200);
/// Still frames drawn before a recorded motion starts.
const WARM_UP: Duration = Duration::from_millis(400);

/// The launch options, parsed once.
struct Options {
    appearance: &'static str,
    page: String,
    out: Out,
}

/// What the run writes: nothing (an interactive run), the measured page, or a motion's frames.
enum Out {
    Show,
    Measure(PathBuf),
    Record(PathBuf),
}

fn options() -> Options {
    let args: Vec<String> = std::env::args().collect();
    let value = |flag: &str| args.iter().position(|a| a == flag).and_then(|i| args.get(i + 1)).cloned();
    let appearance = match value("--appearance").as_deref() {
        Some("dark") => "dark",
        _ => "light",
    };
    let out = match (value("--measure"), value("--record")) {
        (Some(dir), _) => Out::Measure(dir.into()),
        (None, Some(dir)) => Out::Record(dir.into()),
        (None, None) => Out::Show,
    };
    Options { appearance, page: value("--page").unwrap_or_else(|| "gallery".into()), out }
}

/// Names a widget: its widget name and its buildable id, which GTK reports to AT-SPI as the accessible id
/// (gtk_widget_accessible_get_accessible_id returns the buildable id; the widget name is not exported).
pub fn named<W: IsA<gtk::Widget>>(widget: W, id: &str) -> W {
    widget.set_widget_name(id);
    let id = std::ffi::CString::new(id).expect("ids hold no NUL");
    // SAFETY: GtkWidget's buildable `get_id` reads the object data under "gtk-builder-set-id" as a C string, and the
    // object owns it: g_strdup's copy is freed by g_free when the object goes.
    unsafe {
        glib::gobject_ffi::g_object_set_data_full(
            widget.upcast_ref::<gtk::Widget>().as_ptr().cast(),
            c"gtk-builder-set-id".as_ptr(),
            glib::ffi::g_strdup(id.as_ptr()).cast(),
            Some(glib::ffi::g_free),
        );
    }
    widget
}

/// The widget tree under `root` as JSON objects: every node of an id'd subtree with its type, CSS name and classes,
/// bounds in `relative_to`'s coordinates, CSS colour and, for labels, the font and the text's ink and logical size.
fn nodes(root: &gtk::Widget, relative_to: &gtk::Widget, owner: Option<String>, out: &mut Vec<String>) {
    let id = root.buildable_id().map(|s| s.to_string());
    let owner = id.clone().or(owner);
    if let Some(owner) = &owner {
        let bounds = root.compute_bounds(relative_to).unwrap_or_else(|| graphene::Rect::new(0., 0., 0., 0.));
        let c = root.color();
        let mut extra = String::new();
        if let Some(label) = root.downcast_ref::<gtk::Label>() {
            let layout = label.layout();
            let (ink, logical) = layout.pixel_extents();
            let font = label.pango_context().font_description().map(|f| f.to_string()).unwrap_or_default();
            extra = format!(
                r#","text":{:?},"font":{:?},"baseline":{},"ink":[{},{},{},{}],"logical":[{},{},{},{}]"#,
                label.text().as_str(),
                font,
                layout.baseline() / gtk::pango::SCALE,
                ink.x(),
                ink.y(),
                ink.width(),
                ink.height(),
                logical.x(),
                logical.y(),
                logical.width(),
                logical.height()
            );
        }
        out.push(format!(
            r#"{{"owner":{:?},"id":{:?},"type":{:?},"css":{:?},"classes":{:?},"x":{},"y":{},"w":{},"h":{},"color":[{},{},{},{}],"opacity":{},"drawn":{}{}}}"#,
            owner,
            id.unwrap_or_default(),
            root.type_().name(),
            root.css_name().as_str(),
            root.css_classes().iter().map(|s| s.to_string()).collect::<Vec<_>>(),
            bounds.x(),
            bounds.y(),
            bounds.width(),
            bounds.height(),
            c.red(),
            c.green(),
            c.blue(),
            c.alpha(),
            root.opacity(),
            root.is_drawable(),
            extra
        ));
    }
    let mut child = root.first_child();
    while let Some(c) = child {
        // A popover is its own surface: measured against itself and drawn to its own file.
        let base = if c.is::<gtk::Popover>() { c.clone() } else { relative_to.clone() };
        nodes(&c, &base, owner.clone(), out);
        child = c.next_sibling();
    }
}

/// Draws `widget` (a window or a popover) with its surface's renderer, as the compositor gets it.
fn draw(widget: &gtk::Widget) -> Option<gdk::Texture> {
    let renderer = widget.native()?.renderer()?;
    let paintable = gtk::WidgetPaintable::new(Some(widget));
    let snapshot = gtk::Snapshot::new();
    let (w, h) = (widget.width() as f64, widget.height() as f64);
    paintable.snapshot(&snapshot, w, h);
    let node = snapshot.to_node()?;
    Some(renderer.render_texture(&node, Some(&graphene::Rect::new(0., 0., w as f32, h as f32))))
}

/// Every popover under `root` that is showing.
fn popovers(root: &gtk::Widget, out: &mut Vec<gtk::Widget>) {
    let mut child = root.first_child();
    while let Some(c) = child {
        if c.is::<gtk::Popover>() && c.is_visible() {
            out.push(c.clone());
        }
        popovers(&c, out);
        child = c.next_sibling();
    }
}

fn measure(window: &gtk::Window, dir: &std::path::Path, stem: &str) {
    std::fs::create_dir_all(dir).expect("the measure directory is writable");
    let root = window.upcast_ref::<gtk::Widget>();
    if let Some(texture) = draw(root) {
        texture.save_to_png(dir.join(format!("{stem}.png"))).expect("the window's PNG is written");
    }
    let mut shown = Vec::new();
    popovers(root, &mut shown);
    for popover in &shown {
        let id = popover.buildable_id().map(|s| s.to_string()).unwrap_or_else(|| "popover".into());
        if let Some(texture) = draw(popover) {
            texture.save_to_png(dir.join(format!("{stem}-{id}.png"))).expect("the popover's PNG is written");
        }
    }
    let mut lines = Vec::new();
    nodes(root, root, None, &mut lines);
    let json = format!(
        r#"{{"window":[{},{}],"scale":{},"nodes":[{}]}}"#,
        window.width(),
        window.height(),
        window.scale_factor(),
        lines.join(",\n")
    );
    std::fs::write(dir.join(format!("{stem}.json")), json).expect("the JSON is written");
}

/// Writes every frame after it is painted until `RECORD` has passed since the motion started.
fn record(window: &gtk::Window, dir: PathBuf, start: Rc<dyn Fn()>) {
    std::fs::create_dir_all(&dir).expect("the record directory is writable");
    let clock = window.frame_clock().expect("a mapped window has a frame clock");
    let frames: Rc<RefCell<Vec<(i64, gdk::Texture)>>> = Rc::default();
    let begun = clock.frame_time();
    let win = window.clone();
    let kept = frames.clone();
    clock.connect_after_paint(move |clock| {
        if let Some(texture) = draw(win.upcast_ref()) {
            kept.borrow_mut().push((clock.frame_time() - begun, texture));
        }
    });
    // Keep the clock ticking so still frames are drawn too (GTK paints only on change otherwise).
    window.add_tick_callback(|_, _| glib::ControlFlow::Continue);
    // Still frames first: the renderer's first frames are slow (shaders compile), and the analysis needs the
    // frame before the motion as its start.
    glib::timeout_add_local_once(WARM_UP, move || start());
    let win = window.clone();
    glib::timeout_add_local_once(WARM_UP + RECORD, move || {
        for (us, texture) in frames.borrow().iter() {
            texture.save_to_png(dir.join(format!("{us:08}.png"))).expect("a frame is written");
        }
        win.application().expect("the window has its app").quit();
    });
}

fn main() -> glib::ExitCode {
    let options = Rc::new(options());
    let app = adw::Application::builder().application_id(APP_ID).build();
    app.connect_activate(move |app| {
        adw::StyleManager::default().set_color_scheme(match options.appearance {
            "dark" => adw::ColorScheme::ForceDark,
            _ => adw::ColorScheme::ForceLight,
        });
        let page = pages::PAGES
            .iter()
            .find(|p| p.name == options.page)
            .unwrap_or_else(|| panic!("no page {:?}; pages: {:?}", options.page, pages::PAGES.map(|p| p.name)));
        let window = adw::ApplicationWindow::builder()
            .application(app)
            .title("Parallax Gallery")
            .default_width(page.size.0)
            .default_height(page.size.1)
            .build();
        let built = (page.build)(&window);
        window.set_content(Some(&built.content));
        window.present();
        let stem = format!("{}-{}", page.name, options.appearance);
        let options = options.clone();
        let win: gtk::Window = window.upcast();
        glib::timeout_add_local_once(SETTLE, move || {
            match &options.out {
                Out::Record(dir) => record(&win, dir.join(&stem), built.motion.clone()),
                Out::Show | Out::Measure(_) => {
                    (built.open)();
                    // An overlay opened above gets the same time to settle before anything is measured.
                    glib::timeout_add_local_once(SETTLE, move || {
                        if let Out::Measure(dir) = &options.out {
                            measure(&win, dir, &stem);
                            win.application().expect("the window has its app").quit();
                        }
                    });
                }
            }
        });
    });
    // The arguments above are ours, not GApplication's.
    app.run_with_args::<&str>(&[])
}
