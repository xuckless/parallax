// Ported from longbridge/gpui-kit crates/component/src/title_bar.rs @ 57db94a. Copyright 2024 - 2026 Longbridge.
// Apache-2.0, see third_party/gpui-kit/LICENSE.
//
// Kept: `TITLE_BAR_HEIGHT` (34) and the start padding (`TITLE_BAR_LEFT_PADDING`: 80 on macOS, clear of the traffic
// lights, 12 elsewhere) as `ScaffoldTokens` fields; `title_bar_options` (a transparent title bar, traffic lights at 9, 9)
// and `window_options`' `app_owns_titlebar_drag`; `window_button_layout` (the desktop's layout on Linux, else minimize,
// maximize and close at the end) and `supported_buttons`; the controls drawn only while the window is client-decorated
// on Linux, as `WindowControlArea`s on Windows and never on macOS or the web; Linux's press and click handlers;
// double click zooms (Linux) or runs the title bar's double-click action (macOS); a press that no control took moves
// the window on the first drag (`should_move`), the right button opens the window menu on Linux.
// Changed: the bar paints the theme's ground (the gradient and border colours are gpui-kit's theme's); the button
// icons are parallax-icons' (`minus`, `maximize`, `minimize`, `x`); `should_move` is an enum.
// Dropped: per-button corner radii, the fullscreen inset, the button-layout change subscription, `on_close_window`,
// test support, the text-selection hand-off (parallax-widgets has no global selection).

//! The window's own title bar, drawn by the [`crate::Scaffold`] when the window is client-decorated (Linux without
//! server decorations) or its chrome is [`WindowChrome::Client`]: a drag region, the window controls and, on macOS,
//! room for the traffic lights. See docs/widgets-scaffold.md.

use gpui::{
    AnyElement, App, Decorations, ElementId, InteractiveElement as _, IntoElement, MouseButton,
    ParentElement as _, Pixels, StatefulInteractiveElement as _, Styled as _, TitlebarOptions,
    Window, WindowButton, WindowButtonLayout, WindowControlArea, WindowOptions, div, point,
    prelude::FluentBuilder as _, px,
};

use crate::{ActiveTheme as _, scaffold::ScaffoldTokens};

/// Who draws a desktop window's title bar. `parallax::app` picks one per target from a visible table; a window opened
/// by the app takes [`WindowChrome::options`] into its `WindowOptions` and tells its [`crate::Scaffold`] the same.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum WindowChrome {
    /// The OS draws it (server-side decorations). A Linux compositor that refuses them leaves the window
    /// client-decorated, and the Scaffold then draws the bar anyway.
    #[default]
    Native,
    /// The app draws it: the content runs under a transparent title bar (macOS keeps its traffic lights, inset at the
    /// start; Windows and Linux get Parallax's window controls).
    Client,
}

impl WindowChrome {
    /// This chrome's part of a window's options: a transparent title bar and the app owning its drag for
    /// [`WindowChrome::Client`] (gpui-kit's `TitleBar::window_options`), client decorations on Linux.
    pub fn options(self, options: WindowOptions) -> WindowOptions {
        match self {
            WindowChrome::Native => options,
            WindowChrome::Client => WindowOptions {
                titlebar: Some(TitlebarOptions {
                    title: options.titlebar.and_then(|titlebar| titlebar.title),
                    appears_transparent: true,
                    traffic_light_position: Some(point(px(9.), px(9.))),
                }),
                window_decorations: Some(gpui::WindowDecorations::Client),
                app_owns_titlebar_drag: true,
                ..options
            },
        }
    }

    /// Whether the Scaffold draws a title bar in `window`: client chrome on a desktop target, or a window the platform
    /// left client-decorated (it has no title bar otherwise).
    pub(crate) fn draws_bar(self, window: &Window) -> bool {
        let desktop = !cfg!(any(
            target_os = "ios",
            target_os = "android",
            target_family = "wasm"
        ));
        let client = matches!(window.window_decorations(), Decorations::Client { .. });
        desktop && (self == WindowChrome::Client || client)
    }
}

/// Where a press on the bar is: one that no control took moves the window on its first drag.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Press {
    Idle,
    MovesWindow,
}

/// The window buttons on each side: the desktop's layout on Linux, else minimize, maximize and close at the end
/// (gpui-kit's fallback, which is `WindowButtonLayout::linux_default`'s too).
fn button_layout(cx: &App) -> WindowButtonLayout {
    let fallback = WindowButtonLayout {
        left: [None; gpui::MAX_BUTTONS_PER_SIDE],
        right: [
            Some(WindowButton::Minimize),
            Some(WindowButton::Maximize),
            Some(WindowButton::Close),
        ],
    };
    cfg_select! {
        target_os = "linux" => cx.button_layout().unwrap_or(fallback),
        _ => {
            let _ = cx;
            fallback
        }
    }
}

/// One side's buttons the window manager honours (a tiling compositor may support neither minimize nor maximize).
fn controls(
    side: [Option<WindowButton>; gpui::MAX_BUTTONS_PER_SIDE],
    tokens: &ScaffoldTokens,
    window: &Window,
    cx: &App,
) -> Option<AnyElement> {
    let drawn = !cfg!(any(target_os = "macos", target_family = "wasm"))
        && (!cfg!(target_os = "linux")
            || matches!(window.window_decorations(), Decorations::Client { .. }));
    let supported = window.window_controls();
    let buttons: Vec<WindowButton> = side
        .into_iter()
        .flatten()
        .filter(|button| match button {
            WindowButton::Minimize => supported.minimize,
            WindowButton::Maximize => supported.maximize,
            WindowButton::Close => true,
        })
        .collect();
    if !drawn || buttons.is_empty() {
        return None;
    }
    let colors = cx.theme().colors;
    let icon_size = cx.theme().size.nav.icon_size * 0.75;
    let maximized = window.is_maximized();
    Some(
        div()
            .flex()
            .flex_row()
            .h_full()
            .flex_none()
            .children(buttons.into_iter().map(|button| {
                // Button → (icon, hover fill, caption area). Close is the danger colour, as every desktop draws it.
                let (icon, hover, area) = match button {
                    WindowButton::Minimize => {
                        ("minus", colors.secondary_hover, WindowControlArea::Min)
                    }
                    WindowButton::Maximize if maximized => {
                        ("minimize", colors.secondary_hover, WindowControlArea::Max)
                    }
                    WindowButton::Maximize => {
                        ("maximize", colors.secondary_hover, WindowControlArea::Max)
                    }
                    WindowButton::Close => ("x", colors.danger, WindowControlArea::Close),
                };
                div()
                    .id(button.id())
                    .flex()
                    .items_center()
                    .justify_center()
                    .w(tokens.title_bar_height)
                    .h_full()
                    .hover(move |style| style.bg(hover))
                    .when(cfg!(target_os = "windows"), |this| {
                        this.window_control_area(area)
                    })
                    .when(cfg!(target_os = "linux"), |this| {
                        this.on_mouse_down(MouseButton::Left, |_, window, cx| {
                            window.prevent_default();
                            cx.stop_propagation();
                        })
                        .on_click(move |_, window, cx| {
                            cx.stop_propagation();
                            match button {
                                WindowButton::Minimize => window.minimize_window(),
                                WindowButton::Maximize => window.zoom_window(),
                                WindowButton::Close => window.remove_window(),
                            }
                        })
                    })
                    .child(
                        parallax_icons::icon(icon)
                            .size(icon_size)
                            .color(colors.foreground),
                    )
            }))
            .into_any_element(),
    )
}

/// The title bar strip: the theme's ground, a drag region, the window controls; `children` sit in the drag region.
/// Its press state is keyed by the scaffold's `id`, so two scaffolds' bars never share it.
pub(crate) fn title_bar(
    id: &ElementId,
    tokens: &ScaffoldTokens,
    children: Vec<AnyElement>,
    window: &mut Window,
    cx: &mut App,
) -> AnyElement {
    let press = window.use_keyed_state((id.clone(), "title-bar"), cx, |_, _| Press::Idle);
    let layout = button_layout(cx);
    let start = controls(layout.left, tokens, window, cx);
    let end = controls(layout.right, tokens, window, cx);
    let is_linux = cfg!(target_os = "linux");
    let is_macos = cfg!(target_os = "macos");
    // macOS keeps its traffic lights on the left; elsewhere the bar's own padding.
    let start_padding: Pixels = match is_macos {
        true => tokens.traffic_light_inset,
        false => tokens.title_bar_padding,
    };
    let border = cx.theme().colors.border;
    div()
        .id("scaffold-title-bar")
        .flex()
        .flex_row()
        .flex_none()
        .items_center()
        .h(tokens.title_bar_height)
        .pl(start_padding)
        .border_b_1()
        .border_color(border)
        // A double click: gpui-kit's `on_double_click` is a click of count 2.
        .on_click(
            move |event, window, _| match (event.click_count() == 2, is_linux, is_macos) {
                (true, true, _) => window.zoom_window(),
                (true, false, true) => window.titlebar_double_click(),
                (true, false, false) | (false, _, _) => {}
            },
        )
        .on_mouse_down_out(window.listener_for(&press, |press, _, _, _| *press = Press::Idle))
        .on_mouse_down(
            MouseButton::Left,
            // A control that took the press (a button, a focusable select) prevents the default; its click must not
            // turn into a window move on the smallest motion.
            window.listener_for(&press, |press, _, window, _| {
                *press = match window.default_prevented() {
                    true => Press::Idle,
                    false => Press::MovesWindow,
                };
            }),
        )
        .on_mouse_up(
            MouseButton::Left,
            window.listener_for(&press, |press, _, _, _| *press = Press::Idle),
        )
        .on_mouse_move(window.listener_for(
            &press,
            |press, event: &gpui::MouseMoveEvent, window, _| {
                let moves =
                    *press == Press::MovesWindow && event.pressed_button == Some(MouseButton::Left);
                *press = Press::Idle;
                if moves {
                    window.start_window_move();
                }
            },
        ))
        .children(start)
        .child(
            div()
                .id("scaffold-title-bar-drag")
                .flex()
                .flex_row()
                .items_center()
                .h_full()
                .flex_1()
                .min_w_0()
                .window_control_area(WindowControlArea::Drag)
                .when(is_linux, |this| {
                    this.on_mouse_down(MouseButton::Right, |event, window, _| {
                        window.show_window_menu(event.position)
                    })
                })
                .children(children),
        )
        .children(end)
        .into_any_element()
}
