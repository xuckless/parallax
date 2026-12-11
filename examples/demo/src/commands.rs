//! What the keyboard and the menu bar do: the app's actions, one table of shortcuts (also the `?` sheet's rows), the
//! desktop menus (parallax-native-ui's `set_app_menus`: the OS menu bar on macOS and Windows, an in-window row on
//! Linux and the web) and the handlers, installed on the window's frame (lib.rs).
//!
//! Letters fire only while no text field has focus; chords with Cmd (Apple) or Ctrl (elsewhere) fire anywhere in the
//! frame.

use parallax::gpui::{
    Action, App, Entity, InteractiveElement, KeyBinding, KeyBindingContextPredicate, Menu,
    MenuItem, OperatingSystem, OsAction, ParentElement as _, Stateful, Styled as _, Window, div,
    px,
};
use parallax::widgets::text_field::Command;
use parallax::widgets::{Modals, Text};

use crate::nav::{self, Place, Route};
use crate::screens::{compose, settings};
use crate::state::Paraphrase;
use crate::theme::Palette;

parallax::gpui::actions!(
    paraphrase,
    [
        NewPost,
        Back,
        NextPost,
        PreviousPost,
        ShowShortcuts,
        Search,
        ToggleAppearance,
        ZoomIn,
        ZoomOut,
        ResetZoom,
        GoHome,
        GoNotifications,
        GoMessages,
        OpenSettings,
        About,
        Minimize,
        Quit,
    ]
);

/// The key context the frame sets.
pub const CONTEXT: &str = "Paraphrase";

/// When a shortcut fires: anywhere in the frame, or only while no text field (or combobox input) has focus, so a
/// letter types into a field instead.
#[derive(Clone, Copy, PartialEq, Eq)]
enum When {
    Always,
    NotTyping,
}

/// One shortcut: GPUI's keystroke (`secondary` is Cmd on Apple, Ctrl elsewhere), what the `?` sheet calls it, its
/// action and when it fires.
struct Shortcut {
    keys: &'static str,
    label: &'static str,
    action: fn() -> Box<dyn Action>,
    when: When,
}

/// X's keyboard shortcuts, as far as Paraphrase has them. To add one: a row (and its handler in `handle`).
const SHORTCUTS: [Shortcut; 14] = [
    key("n", "New post", || Box::new(NewPost), When::NotTyping),
    key(
        "secondary-n",
        "New post",
        || Box::new(NewPost),
        When::Always,
    ),
    // A focused field keeps Escape (it dismisses its own popup or selection).
    key("escape", "Back", || Box::new(Back), When::NotTyping),
    key("j", "Next post", || Box::new(NextPost), When::NotTyping),
    key(
        "k",
        "Previous post",
        || Box::new(PreviousPost),
        When::NotTyping,
    ),
    key("g h", "Home", || Box::new(GoHome), When::NotTyping),
    key(
        "g n",
        "Notifications",
        || Box::new(GoNotifications),
        When::NotTyping,
    ),
    key("g m", "Messages", || Box::new(GoMessages), When::NotTyping),
    key("secondary-k", "Search", || Box::new(Search), When::Always),
    key("/", "Search", || Box::new(Search), When::NotTyping),
    key(
        "?",
        "Keyboard shortcuts",
        || Box::new(ShowShortcuts),
        When::NotTyping,
    ),
    key(
        "secondary-=",
        "Larger text",
        || Box::new(ZoomIn),
        When::Always,
    ),
    key(
        "secondary--",
        "Smaller text",
        || Box::new(ZoomOut),
        When::Always,
    ),
    key(
        "secondary-0",
        "Actual text size",
        || Box::new(ResetZoom),
        When::Always,
    ),
];

const fn key(
    keys: &'static str,
    label: &'static str,
    action: fn() -> Box<dyn Action>,
    when: When,
) -> Shortcut {
    Shortcut {
        keys,
        label,
        action,
        when,
    }
}

/// Binds every shortcut. Once per process.
pub fn bind(cx: &mut App) {
    let bindings = SHORTCUTS.iter().filter_map(|row| {
        let context = match row.when {
            When::Always => CONTEXT.to_string(),
            When::NotTyping => format!("{CONTEXT} && !TextField && !Input"),
        };
        let predicate = KeyBindingContextPredicate::parse(&context).ok()?;
        KeyBinding::load(
            row.keys,
            (row.action)(),
            Some(predicate.into()),
            false,
            None,
            cx,
        )
        .map_err(|error| log::error!("paraphrase: shortcut {}: {error}", row.keys))
        .ok()
    });
    let bindings: Vec<KeyBinding> = bindings.collect();
    cx.bind_keys(bindings);
}

/// The menu bar. Its items dispatch the same actions as the shortcuts, and the Edit menu the text field's own.
pub fn menus() -> Vec<Menu> {
    vec![
        Menu::new("Paraphrase").items([
            MenuItem::action("About Paraphrase", About),
            MenuItem::action("Settings…", OpenSettings),
            MenuItem::separator(),
            MenuItem::action("Quit Paraphrase", Quit),
        ]),
        Menu::new("File").items([MenuItem::action("New Post", NewPost)]),
        Menu::new("Edit").items([
            MenuItem::os_action("Undo", Command::Undo, OsAction::Undo),
            MenuItem::os_action("Redo", Command::Redo, OsAction::Redo),
            MenuItem::separator(),
            MenuItem::os_action("Cut", Command::Cut, OsAction::Cut),
            MenuItem::os_action("Copy", Command::Copy, OsAction::Copy),
            MenuItem::os_action("Paste", Command::Paste, OsAction::Paste),
            MenuItem::os_action("Select All", Command::SelectAll, OsAction::SelectAll),
        ]),
        Menu::new("View").items([
            MenuItem::action("Toggle Appearance", ToggleAppearance),
            MenuItem::separator(),
            MenuItem::action("Larger Text", ZoomIn),
            MenuItem::action("Smaller Text", ZoomOut),
            MenuItem::action("Actual Text Size", ResetZoom),
        ]),
        Menu::new("Go").items([
            MenuItem::action("Home", GoHome),
            MenuItem::action("Search", Search),
            MenuItem::action("Notifications", GoNotifications),
            MenuItem::action("Messages", GoMessages),
        ]),
        Menu::new("Window").items([MenuItem::action("Minimize", Minimize)]),
        Menu::new("Help").items([MenuItem::action("Keyboard Shortcuts", ShowShortcuts)]),
    ]
}

/// The frame with every action's handler. One place for what each does.
pub fn handle(
    frame: Stateful<parallax::gpui::Div>,
    app: &Entity<Paraphrase>,
) -> Stateful<parallax::gpui::Div> {
    let on = |f: fn(&Entity<Paraphrase>, &mut Window, &mut App)| {
        let app = app.clone();
        move |window: &mut Window, cx: &mut App| f(&app, window, cx)
    };
    let new_post = on(compose::open);
    let back = on(nav::back);
    let next = on(|app, window, cx| step(app, 1, window, cx));
    let previous = on(|app, window, cx| step(app, -1, window, cx));
    let shortcuts = on(|_, window, cx| open_shortcuts(window, cx));
    let search = on(|app, window, cx| nav::open(app, Place::Explore, window, cx));
    let appearance =
        on(|app, window, cx| app.update(cx, |app, cx| app.toggle_appearance(window, cx)));
    let zoom_in = on(|app, window, cx| zoom(app, Some(0.1), window, cx));
    let zoom_out = on(|app, window, cx| zoom(app, Some(-0.1), window, cx));
    let reset = on(|app, window, cx| zoom(app, None, window, cx));
    let home = on(|app, window, cx| nav::open(app, Place::Home, window, cx));
    let notifications = on(|app, window, cx| nav::open(app, Place::Notifications, window, cx));
    let messages = on(|app, window, cx| nav::open(app, Place::Messages, window, cx));
    let open_settings = on(|app, window, cx| nav::open(app, Place::Settings, window, cx));
    let about =
        on(|app, window, cx| nav::push(app, Route::Setting(settings::Page::About), window, cx));
    frame
        .on_action(move |_: &NewPost, window, cx| new_post(window, cx))
        .on_action(move |_: &Back, window, cx| back(window, cx))
        .on_action(move |_: &NextPost, window, cx| next(window, cx))
        .on_action(move |_: &PreviousPost, window, cx| previous(window, cx))
        .on_action(move |_: &ShowShortcuts, window, cx| shortcuts(window, cx))
        .on_action(move |_: &Search, window, cx| search(window, cx))
        .on_action(move |_: &ToggleAppearance, window, cx| appearance(window, cx))
        .on_action(move |_: &ZoomIn, window, cx| zoom_in(window, cx))
        .on_action(move |_: &ZoomOut, window, cx| zoom_out(window, cx))
        .on_action(move |_: &ResetZoom, window, cx| reset(window, cx))
        .on_action(move |_: &GoHome, window, cx| home(window, cx))
        .on_action(move |_: &GoNotifications, window, cx| notifications(window, cx))
        .on_action(move |_: &GoMessages, window, cx| messages(window, cx))
        .on_action(move |_: &OpenSettings, window, cx| open_settings(window, cx))
        .on_action(move |_: &About, window, cx| about(window, cx))
        .on_action(|_: &Minimize, window, _| window.minimize_window())
        .on_action(|_: &Quit, _, cx| cx.quit())
}

/// View › Larger / Smaller Text: the app's text scale by `by`, or back to 1 (`None`).
fn zoom(app: &Entity<Paraphrase>, by: Option<f32>, window: &mut Window, cx: &mut App) {
    app.update(cx, |app, cx| {
        let scale = by.map_or(1., |by| app.theme.text_scale + by);
        app.set_text_scale(scale, window, cx);
    });
}

/// j / k: moves the home feed's cursor (`Paraphrase::cursor`) by `by` posts, showing Home first. The feed draws the
/// cursor's post highlighted and scrolls it into view.
fn step(app: &Entity<Paraphrase>, by: isize, window: &mut Window, cx: &mut App) {
    nav::open(app, Place::Home, window, cx);
    app.update(cx, |app, cx| {
        let last = app.store.for_you.len().saturating_sub(1);
        app.cursor = Some(match app.cursor {
            None => 0,
            Some(at) => at.saturating_add_signed(by).min(last),
        });
        cx.notify();
    });
}

/// The `?` sheet: every shortcut and its keys, as this OS writes them.
pub fn open_shortcuts(window: &mut Window, cx: &mut App) {
    let opened = Modals::open(window, cx, |dialog, _, _| {
        dialog
            .title("Keyboard shortcuts")
            .accessibility_id("shortcuts")
            .width(px(420.))
            .content(|_, _, cx| {
                let palette = Palette::of(cx);
                let apple = matches!(
                    cx.platform_info().os,
                    OperatingSystem::Mac | OperatingSystem::Ios
                );
                let secondary = if apple { "⌘ " } else { "Ctrl " };
                // One row per action, its keys side by side (`n` and Cmd+N both start a post).
                let mut rows: Vec<(&str, Vec<String>)> = Vec::new();
                for row in &SHORTCUTS {
                    let keys = row.keys.replace("secondary-", secondary).to_uppercase();
                    match rows.iter_mut().find(|(label, _)| *label == row.label) {
                        Some((_, all)) => all.push(keys),
                        None => rows.push((row.label, vec![keys])),
                    }
                }
                div()
                    .flex()
                    .flex_col()
                    .children(rows.into_iter().map(|(label, keys)| {
                        div()
                            .flex()
                            .items_center()
                            .justify_between()
                            .py(px(8.))
                            .border_b_1()
                            .border_color(palette.hairline)
                            .child(Text::body(label))
                            .child(div().flex().gap(px(6.)).children(keys.into_iter().map(
                                |keys| {
                                    div()
                                        .px(px(8.))
                                        .py(px(2.))
                                        .rounded(px(6.))
                                        .bg(palette.raised)
                                        .border_1()
                                        .border_color(palette.hairline)
                                        .child(Text::mono(keys))
                                },
                            )))
                    }))
            })
    });
    if let Err(error) = opened {
        log::error!("paraphrase: cannot open the shortcuts: {error}");
    }
}
