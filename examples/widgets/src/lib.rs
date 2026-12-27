//! The widgets demo (docs/examples-widgets.md): one window, a tab per widget group (screens.rs) and a light/dark
//! theme switch, inside the safe area on every side, on parallax-widgets with its neutral theme. Every widget's node
//! has a stable id; a11y/expected.json says what each must show and how each input (keyboard, mouse, touch, screen
//! reader) drives it, and Gate 8's checks replay it here (checks.rs) and on every target
//! (scripts/widgets-checks.sh, docs/widgets-checks.md).

mod catalogue;
mod color;
mod feedback;
mod fluid;
mod form;
mod gallery;
mod grid;
mod layout;
mod lists;
mod loadable;
mod material;
mod materials;
mod options;
mod scaffold;
mod screens;
mod shell;
mod speed;
mod surface;
mod type_space;

#[cfg(test)]
mod checks;
#[cfg(all(test, target_os = "linux"))]
mod goldens;

use options::Options;
use parallax::gpui::{
    AnyView, App, Bounds, Context, Div, KeyBinding, Role, SharedString, Stateful, Window,
    WindowBounds, WindowOptions, div, prelude::*, px, size,
};
use parallax::platform::behaviour::{Behaviour, device_behaviour};
use parallax::widgets::{self, ActiveTheme, Appearance, Root, Switch};
use screens::{SCREENS, Screens};

parallax::gpui::actions!(widgets, [FocusNext, FocusPrevious]);

/// A node with `id` as both its GPUI element id and its accessibility id (the table finds nodes by it).
fn node(id: impl Into<SharedString>) -> Stateful<Div> {
    let id = id.into();
    div().id(id.clone()).accessibility_id(id)
}

/// The window's content (inside parallax-widgets' `Root`): the tabs, the theme switch and the shown screen.
pub struct Demo {
    shown: usize,
    /// This target's behaviour row: the theme's touch-target minimum comes from it.
    behaviour: Behaviour,
    /// The look and appearance it opened in (`--look`, `--appearance`); the theme switch keeps the look.
    options: Options,
    screens: Screens,
    /// The OS's live system colours (docs/system-colors.md).
    system: color::System,
}

impl Demo {
    fn new(
        behaviour: Behaviour,
        options: Options,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        Self {
            shown: 0,
            behaviour,
            options,
            screens: Screens::new(window, cx),
            system: color::System::new(window, cx),
        }
        .opening(window, cx)
    }

    /// Opens the catalogue page's overlay (an alert, a sheet, a toast) once the window is up.
    fn opening(self, window: &mut Window, cx: &mut Context<Self>) -> Self {
        if let Some(open) = self.options.page.and_then(|p| catalogue::PAGES[p].open) {
            window.defer(cx, open);
        }
        self
    }

    /// Shows screen `index` and focuses its first control, so a keyboard user lands on it.
    fn show(&mut self, index: usize, window: &mut Window, cx: &mut Context<Self>) {
        self.shown = index;
        if let Some(first) = (SCREENS[index].first)(&self.screens, cx) {
            window.focus(&first, cx);
        }
        log::info!("widgets: screen {}", SCREENS[index].label);
        cx.notify();
    }
}

impl Render for Demo {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        if let Some(page) = self.options.page {
            let colors = cx.theme().colors;
            return div()
                .id("widgets")
                .size_full()
                .bg(colors.background)
                .text_color(colors.foreground)
                .child((catalogue::PAGES[page].draw)(self, window, cx))
                .into_any_element();
        }
        let screen = (SCREENS[self.shown].draw)(self, window, cx);
        let colors = cx.theme().colors;
        let tabs = SCREENS.iter().enumerate().map(|(index, row)| {
            let shown = index == self.shown;
            node(row.tab)
                .role(Role::Tab)
                .aria_label(row.label)
                .aria_selected(shown)
                .focusable()
                .tab_stop(true)
                .cursor_pointer()
                .min_h(cx.theme().size.min_touch_target)
                .flex()
                .items_center()
                .px(cx.theme().size.overlay_padding)
                .rounded(cx.theme().radius.md)
                .bg(if shown {
                    colors.primary
                } else {
                    colors.secondary
                })
                .text_color(if shown {
                    colors.primary_foreground
                } else {
                    colors.secondary_foreground
                })
                .child(row.label)
                .on_click(cx.listener(move |demo, _, window, cx| demo.show(index, window, cx)))
        });
        let dark = cx.theme().appearance == Appearance::Dark;
        let theme = Switch::new("theme")
            .accessibility_id("theme")
            .accessibility_label("Dark theme")
            .checked(dark)
            .child("Dark theme")
            .on_change({
                let (behaviour, options) = (self.behaviour, self.options);
                move |dark, _, _, cx| {
                    let next = if dark {
                        Appearance::Dark
                    } else {
                        Appearance::Light
                    };
                    options.theme(next, &behaviour).set(cx);
                }
            });
        // Inside the status bar, the home indicator and any cutout: the safe area on every side.
        let safe = window.insets().safe_area;
        div()
            .id("widgets")
            .key_context("Widgets")
            .on_action(|_: &FocusNext, window, cx| window.focus_next(cx))
            .on_action(|_: &FocusPrevious, window, cx| window.focus_prev(cx))
            .size_full()
            .pt(safe.top)
            .pr(safe.right)
            .pb(safe.bottom)
            .pl(safe.left)
            .bg(colors.background)
            .text_color(colors.foreground)
            .child(
                div()
                    .size_full()
                    .flex()
                    .flex_col()
                    .gap(cx.theme().size.overlay_padding)
                    .p(cx.theme().size.overlay_padding)
                    .child(
                        node("tabs")
                            .role(Role::TabList)
                            .aria_label("Widgets")
                            .flex()
                            .flex_wrap()
                            .gap(cx.theme().size.overlay_offset)
                            .children(tabs),
                    )
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .justify_between()
                            .child(theme)
                            .child(color::system_strip(&self.system, cx)),
                    )
                    .child(screen),
            )
            .into_any_element()
    }
}

/// Setup once per process, after the facade's: parallax-widgets' bindings, and Tab and Shift-Tab moving focus
/// through the demo's controls. The theme is set as the window opens.
pub fn launch(cx: &mut App) {
    widgets::init(cx);
    cx.bind_keys([
        KeyBinding::new("tab", FocusNext, Some("Widgets")),
        KeyBinding::new("shift-tab", FocusPrevious, Some("Widgets")),
    ]);
}

/// Opens one window, its content in parallax-widgets' `Root` (overlays draw above it). Android and the web size it
/// themselves and ignore the bounds.
pub fn open_window(cx: &mut App) {
    let behaviour = match device_behaviour() {
        Ok(behaviour) => behaviour,
        Err(error) => {
            log::error!("widgets: no behaviour row for this target: {error}");
            return;
        }
    };
    let options = match options::parse(&launch_args()) {
        Ok(options) => options,
        Err(error) => {
            log::error!("widgets: {error}");
            return;
        }
    };
    options.theme(options.appearance, &behaviour).set(cx);
    let bounds = Bounds::centered(None, size(px(420.), px(720.)), cx);
    let window_options = WindowOptions {
        window_bounds: Some(WindowBounds::Windowed(bounds)),
        ..Default::default()
    };
    let opened = cx.open_window(window_options, move |window, cx| {
        let view: AnyView = match options.speed {
            None => cx
                .new(|cx| Demo::new(behaviour, options, window, cx))
                .into(),
            Some(rows) => cx.new(|cx| speed::Speed::new(rows, window, cx)).into(),
        };
        cx.new(|cx| Root::new(view, window, cx))
    });
    // The window opens asynchronously; the detached task keeps the request alive.
    cx.spawn(async move |_| match opened.await {
        Ok(_) => log::info!("widgets: window open"),
        Err(error) => log::error!("widgets: cannot open the window: {error:#}"),
    })
    .detach();
    cx.activate(true);
}

/// The launch options' arguments (options.rs): the command line on desktop and iOS, the page's query on the web,
/// the Activity's `look` and `appearance` extras on Android.
fn launch_args() -> Vec<String> {
    #[cfg(target_family = "wasm")]
    let args = web_sys::window()
        .and_then(|window| window.location().search().ok())
        .map(|query| options::query_args(&query))
        .unwrap_or_default();
    #[cfg(target_os = "android")]
    let args = parallax::android::launch_args().unwrap_or_else(|error| {
        log::error!("widgets: no launch extras: {error}");
        Vec::new()
    });
    #[cfg(not(any(target_os = "android", target_family = "wasm")))]
    let args = std::env::args().skip(1).collect();
    args
}

/// Desktop and iOS entry point (main.rs). `parallax::run` applies the platform behaviour table first.
#[cfg(not(any(target_os = "android", target_family = "wasm")))]
pub fn main() -> Result<(), parallax::platform::Error> {
    // stderr logger: warnings from every crate, `info` from widgets, unless RUST_LOG says otherwise.
    env_logger::Builder::from_env(
        env_logger::Env::default().default_filter_or("warn,widgets=info"),
    )
    .init();
    parallax::run(|cx| {
        launch(cx);
        open_window(cx);
    })
}

parallax::android_main!(launch, open_window);

/// Web entry point: wasm-bindgen runs it when the module loads. A browser gives GPUI no fonts: hello's Noto Sans
/// (OFL).
#[cfg(target_family = "wasm")]
#[wasm_bindgen::prelude::wasm_bindgen(start)]
pub fn start() {
    parallax::platform::web_init();
    let started = parallax::run(|cx| {
        let font = include_bytes!("../../hello/fonts/NotoSans-Regular.ttf");
        match cx.text_system().add_fonts(vec![font.as_slice().into()]) {
            Ok(()) => {
                launch(cx);
                open_window(cx);
            }
            Err(error) => log::error!("widgets: cannot load the embedded font: {error:#}"),
        }
    });
    if let Err(error) = started {
        log::error!("widgets: no web platform: {error}");
    }
}
