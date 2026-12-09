//! parallax-native-ui's example (docs/native-ui-checks.md): a button per item and mode; each result shows in the
//! live status `native-ui-status` and is logged, both as `native-ui: <item> <result>`. checks/expected.json says
//! which route each item takes per target and how each input drives it; checks.rs replays it on GPUI's test
//! platform and scripts/widgets-checks.sh --app native-ui on every target.

#[cfg(test)]
mod checks;

use std::fmt::Display;

use parallax::gpui::{
    App, AppContext as _, BackGesturePhase, Bounds, Context, Entity, Global, KeyBinding, Menu,
    MenuItem, Pixels, Role, SharedString, Task, WeakEntity, Window, WindowBounds, WindowOptions,
    div, prelude::*, px, size,
};
use parallax::platform::behaviour::current_behaviour;
use parallax::widgets::jiff::civil::{DateTime, date};
use parallax::widgets::{self, ActiveTheme, Appearance, Button, ButtonVariant, Root, Theme};
use parallax_native_ui::{
    ActionSheet, Alert, AlertButton, AppMenuBar, ColourPick, DateMode, DatePick, Error, FilePick,
    ImageKinds, ImagePick, Item, NativeContextMenuExt, NativeMenuItem, SaveFile, Share,
    ShareOutcome,
};

parallax::gpui::actions!(native_ui_example, [NewDocument, FocusNext, FocusPrevious]);

/// Where every check's date starts: fixed, so the expected lines are too.
const INITIAL: DateTime = date(2026, 12, 3).at(9, 30, 0, 0);

/// The window's content: the buttons and the last result.
pub struct Demo {
    last: SharedString,
}

/// Every open demo: the app menu's action is app-wide, since an OS menu bar dispatches to the focused element and the
/// demo may have none focused (then only app-wide listeners hear it).
#[derive(Default)]
struct Demos(Vec<WeakEntity<Demo>>);

impl Global for Demos {}

impl Demo {
    /// A demo, listed for the app menu's action.
    pub fn new(cx: &mut Context<Self>) -> Self {
        let demo = cx.weak_entity();
        cx.default_global::<Demos>().0.push(demo);
        Self {
            last: "native-ui: ready".into(),
        }
    }

    fn show(&mut self, line: String, cx: &mut Context<Self>) {
        log::info!("{line}");
        self.last = line.into();
        cx.notify();
    }
}

/// Waits for `task` and shows `native-ui: <item> <result>`, the result written by `say`.
fn report<T: 'static>(
    cx: &mut App,
    demo: Entity<Demo>,
    item: &'static str,
    task: Task<Result<T, Error>>,
    say: fn(T) -> String,
) {
    cx.spawn(async move |cx| {
        let said = match task.await {
            Ok(value) => say(value),
            Err(error) => format!("error {error}"),
        };
        demo.update(cx, |demo, cx| {
            demo.show(format!("native-ui: {item} {said}"), cx)
        });
    })
    .detach();
}

/// Where a popover points (iPad, macOS): the press that opened it.
fn pressed(window: &Window) -> Bounds<Pixels> {
    Bounds::new(window.mouse_position(), size(px(1.), px(1.)))
}

fn choice<T: Display>(value: Option<T>) -> String {
    value.map_or("dismissed".into(), |value| value.to_string())
}

/// What one button does.
type Open = fn(Entity<Demo>, &mut Window, &mut App);

/// (node id, label, what it opens): one button per item and mode. To add one: a row.
const BUTTONS: &[(&str, &str, Open)] = &[
    ("open-alert", "Alert", |demo, window, cx| {
        let alert = Alert::new("Delete the file?")
            .message("This cannot be undone.")
            .button(AlertButton::cancel("Cancel"))
            .button(AlertButton::destructive("Delete"));
        let task = parallax_native_ui::alert(window, cx, alert);
        report(cx, demo, Item::Alert.name(), task, choice);
    }),
    ("open-prompt", "window.prompt", |demo, window, cx| {
        let answer = window.prompt(
            parallax::gpui::PromptLevel::Info,
            "Keep the draft?",
            None,
            &[
                parallax::gpui::PromptButton::cancel("Discard"),
                "Keep".into(),
            ],
            cx,
        );
        let task = cx.spawn(async move |_| answer.await.map_err(|e| Error::Os(e.to_string())));
        report(cx, demo, "prompt", task, |index| index.to_string());
    }),
    ("open-sheet", "Action sheet", |demo, window, cx| {
        let sheet = ActionSheet::new(pressed(window))
            .title("Photo")
            .action(AlertButton::new("Save"))
            .action(AlertButton::destructive("Delete"))
            .action(AlertButton::cancel("Cancel"));
        let task = parallax_native_ui::action_sheet(window, cx, sheet);
        report(cx, demo, Item::ActionSheet.name(), task, choice);
    }),
    ("open-popup", "Popup menu", |demo, window, cx| {
        let items = vec![
            NativeMenuItem::new("copy", "Copy"),
            NativeMenuItem::new("wrap", "Word wrap").checked(true),
            NativeMenuItem::separator(),
            NativeMenuItem::new("delete", "Delete").destructive(),
        ];
        let at = window.mouse_position();
        let task = parallax_native_ui::popup_menu(window, cx, at, items);
        report(cx, demo, Item::PopupMenu.name(), task, |id| {
            choice(id.as_ref().map(|id| id.as_str().to_string()))
        });
    }),
    ("open-date", "Date", |demo, window, cx| {
        let task = parallax_native_ui::pick_date(
            window,
            cx,
            DatePick::new(DateMode::Date, INITIAL).anchor(pressed(window)),
        );
        report(cx, demo, Item::PickDate.name(), task, choice);
    }),
    ("open-time", "Time", |demo, window, cx| {
        let pick = DatePick::new(DateMode::Time, INITIAL)
            .minute_interval(5)
            .anchor(pressed(window));
        let task = parallax_native_ui::pick_date(window, cx, pick);
        report(cx, demo, Item::PickDate.name(), task, choice);
    }),
    ("open-datetime", "Date and time", |demo, window, cx| {
        let pick = DatePick::new(DateMode::DateTime, INITIAL)
            .min(date(2026, 1, 1).at(0, 0, 0, 0))
            .anchor(pressed(window));
        let task = parallax_native_ui::pick_date(window, cx, pick);
        report(cx, demo, Item::PickDate.name(), task, choice);
    }),
    ("open-share", "Share", |demo, window, cx| {
        let share = Share::new()
            .text("Parallax")
            .url("https://github.com/xuckless/parallax")
            .anchor(pressed(window));
        let task = parallax_native_ui::share(window, cx, share);
        report(
            cx,
            demo,
            Item::Share.name(),
            task,
            |outcome| match outcome {
                ShareOutcome::Shared { target } => format!("shared {}", choice(target)),
                ShareOutcome::Copied => "copied".into(),
                ShareOutcome::Dismissed => "dismissed".into(),
                other => format!("{other:?}"),
            },
        );
    }),
    ("open-files", "Open files", |demo, window, cx| {
        let pick = FilePick::new().multiple(true).filter(
            parallax::gpui::PathFilter::new("Text")
                .extensions(["txt", "md"])
                .mime(["text/plain"]),
        );
        let task = parallax_native_ui::pick_files(window, cx, pick);
        report(cx, demo, Item::PickFiles.name(), task, files);
    }),
    ("open-images", "Photos", |demo, window, cx| {
        let task = parallax_native_ui::pick_images(window, cx, ImagePick::new(ImageKinds::Images));
        report(cx, demo, Item::PickImages.name(), task, files);
    }),
    ("open-save", "Save file", |demo, window, cx| {
        let save = SaveFile::new("notes.txt", b"Saved by parallax-native-ui\n".to_vec())
            .filter(parallax::gpui::PathFilter::new("Text").extensions(["txt"]));
        let task = parallax_native_ui::save_file(window, cx, save);
        report(cx, demo, Item::SaveFile.name(), task, |saved| {
            choice(saved.map(|saved| format!("saved {}", saved.name)))
        });
    }),
    ("open-colour", "Colour", |demo, window, cx| {
        let pick = ColourPick::new(parallax::gpui::rgb(0x3b82f6).into()).alpha(true);
        let task = parallax_native_ui::pick_colour(window, cx, pick);
        report(cx, demo, Item::PickColour.name(), task, |colour| {
            choice(colour.map(|c| {
                let c = parallax::gpui::Rgba::from(c);
                let byte = |v: f32| (v * 255.).round() as u8;
                format!(
                    "#{:02x}{:02x}{:02x}{:02x}",
                    byte(c.r),
                    byte(c.g),
                    byte(c.b),
                    byte(c.a)
                )
            }))
        });
    }),
];

fn files(files: Vec<parallax_native_ui::PickedFile>) -> String {
    match files.first() {
        None => "dismissed".into(),
        Some(first) => format!("{} {}", files.len(), first.name),
    }
}

impl Render for Demo {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let colors = cx.theme().colors;
        let demo = cx.entity();
        let buttons = BUTTONS.iter().map(|(id, label, open)| {
            let demo = demo.clone();
            Button::new(*id)
                .accessibility_id(*id)
                .accessibility_label(*label)
                .variant(ButtonVariant::Secondary)
                .child(*label)
                .on_click(move |_, window, cx| open(demo.clone(), window, cx))
        });
        let context_demo = demo.clone();
        let context = div()
            .id("context-region")
            .accessibility_id("context-region")
            // A node of its own, so the checks can long-press it (Android's context menu row) or right-click it
            // (Windows').
            .role(Role::Group)
            .aria_label("Context menu region")
            .p(cx.theme().size.overlay_padding)
            .border_1()
            .border_color(colors.border)
            .child("Right-click or long-press here")
            .native_context_menu(
                "context-menu",
                |_, _| {
                    vec![
                        NativeMenuItem::new("rename", "Rename"),
                        NativeMenuItem::submenu("Share", vec![NativeMenuItem::new("mail", "Mail")]),
                    ]
                },
                move |id, _, cx| {
                    let line = format!("native-ui: {} {}", Item::ContextMenu.name(), id.as_str());
                    context_demo.update(cx, |demo, cx| demo.show(line, cx));
                },
            );
        let safe = window.insets().safe_area;
        let back_demo = demo.clone();
        div()
            .id("native-ui")
            .key_context("NativeUi")
            // iOS's edge swipe reaches GPUI beside UIKit's context menu interaction (patch 0135): the checks swipe
            // and read this line. Other targets keep their back (Android's leaves the app).
            .when(cfg!(target_os = "ios"), |demo| {
                demo.on_back_gesture(move |event, _, cx| {
                    if event.phase == BackGesturePhase::Committed {
                        let line = "native-ui: back committed".to_string();
                        back_demo.update(cx, |demo, cx| demo.show(line, cx));
                    }
                })
            })
            .on_action(|_: &FocusNext, window, cx| window.focus_next(cx))
            .on_action(|_: &FocusPrevious, window, cx| window.focus_prev(cx))
            .size_full()
            .pt(safe.top)
            .pr(safe.right)
            .pb(safe.bottom)
            .pl(safe.left)
            .bg(colors.background)
            .text_color(colors.foreground)
            .flex()
            .flex_col()
            .gap(cx.theme().size.overlay_padding)
            .child(AppMenuBar::new())
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .gap(cx.theme().size.overlay_offset)
                    .p(cx.theme().size.overlay_padding)
                    .children(buttons),
            )
            .child(context)
            .child(
                div()
                    .id("native-ui-status")
                    .accessibility_id("native-ui-status")
                    .role(Role::Status)
                    .aria_label(self.last.clone())
                    .p(cx.theme().size.overlay_padding)
                    .child(self.last.clone()),
            )
    }
}

/// Setup once per process: the widgets, the plugin (after them), Tab moving focus, the app's menus.
pub fn launch(cx: &mut App) {
    widgets::init(cx);
    parallax_native_ui::init(cx);
    cx.bind_keys([
        KeyBinding::new("tab", FocusNext, Some("NativeUi")),
        KeyBinding::new("shift-tab", FocusPrevious, Some("NativeUi")),
    ]);
    cx.on_action(|_: &NewDocument, cx| {
        let demos = cx.default_global::<Demos>().0.clone();
        for demo in demos.iter().filter_map(WeakEntity::upgrade) {
            demo.update(cx, |demo, cx| {
                demo.show(format!("native-ui: {} new", Item::AppMenus.name()), cx)
            });
        }
    });
    parallax_native_ui::set_app_menus(
        cx,
        vec![Menu::new("File").items([MenuItem::action("New", NewDocument)])],
    );
}

/// The window, its content in the widgets' `Root` (fallbacks draw in it).
pub fn open_window(cx: &mut App) {
    let behaviour = match current_behaviour() {
        Ok(behaviour) => behaviour,
        Err(error) => {
            log::error!("native-ui: no behaviour row for this target: {error}");
            return;
        }
    };
    Theme::neutral(Appearance::Light, &behaviour).set(cx);
    let bounds = Bounds::centered(None, size(px(420.), px(720.)), cx);
    let options = WindowOptions {
        window_bounds: Some(WindowBounds::Windowed(bounds)),
        ..Default::default()
    };
    let opened = cx.open_window(options, |window, cx| {
        let demo = cx.new(Demo::new);
        cx.new(|cx| Root::new(demo, window, cx))
    });
    // The window opens asynchronously; the detached task keeps the request alive.
    cx.spawn(async move |_| match opened.await {
        Ok(_) => log::info!("native-ui: window open"),
        Err(error) => log::error!("native-ui: cannot open the window: {error:#}"),
    })
    .detach();
    cx.activate(true);
}

/// Desktop and iOS entry point (main.rs).
#[cfg(not(any(target_os = "android", target_family = "wasm")))]
pub fn main() -> Result<(), parallax::platform::Error> {
    env_logger::Builder::from_env(
        env_logger::Env::default().default_filter_or("warn,native_ui_example=info"),
    )
    .init();
    parallax::run(|cx| {
        launch(cx);
        open_window(cx);
    })
}

parallax::android_main!(launch, open_window);

/// Web entry point. A browser gives GPUI no fonts: hello's Noto Sans (OFL).
#[cfg(target_family = "wasm")]
#[wasm_bindgen::prelude::wasm_bindgen(start)]
pub fn start() {
    parallax::platform::web_init();
    let started = parallax::run(|cx| {
        let font = include_bytes!("../../../../examples/hello/fonts/NotoSans-Regular.ttf");
        match cx.text_system().add_fonts(vec![font.as_slice().into()]) {
            Ok(()) => {
                launch(cx);
                open_window(cx);
            }
            Err(error) => log::error!("native-ui: cannot load the embedded font: {error:#}"),
        }
    });
    if let Err(error) = started {
        log::error!("native-ui: no web platform: {error}");
    }
}
