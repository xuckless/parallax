// What is ported: the rule (a press no control took, moved with the button down, moves the window; the double click and
// the right click of a title bar) from longbridge/gpui-kit crates/component/src/title_bar.rs @ 57db94a
// (`should_move`). Copyright 2024 - 2026 Longbridge. Apache-2.0, see third_party/gpui-kit/LICENSE.
// The distance a finger travels before it moves the window is Flutter's pan slop (`TouchDragKind::Pan`), as in
// leanflutter/window_manager's `DragToMoveArea` (MIT), whose `onPanStart` loses to a scroll view the same way.
//
// Changed: whether a control took the press is asked of GPUI (`Window::press_taken`), not of the controls' bounds; the
// state is one enum; a second click counts only after a first one on the bare area.

//! [`WindowDragArea`]: the parts of a window that move it, as its title bar does. See
//! docs/widgets-scaffold-chrome.md.

use gpui::{
    AnyElement, App, Div, ElementId, Entity, Hitbox, HitboxBehavior, InteractiveElement,
    Interactivity, IntoElement, MouseButton, MouseDownEvent, MouseMoveEvent, MouseUpEvent,
    ParentElement, Pixels, Point, RenderOnce, Stateful, StatefulInteractiveElement,
    StyleRefinement, Styled, TouchDragEvent, TouchDragKind, TouchDragStart, TouchEvent, TouchId,
    TouchPhase, Window, canvas, div, px,
};

/// Whether windows move here at all. Phones and browsers have none to move.
const MOVES_WINDOWS: bool = cfg!(any(
    target_os = "linux",
    target_os = "freebsd",
    target_os = "macos",
    target_os = "windows"
));

/// When a right click opens the window menu, per desktop.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[allow(dead_code, reason = "each target builds one of the rows")]
enum MenuOpens {
    /// GNOME and KDE. Wayland wants the press's serial.
    OnPress,
    /// Windows: a menu opened by the press would take the release as a pick.
    OnRelease,
    /// macOS has no such menu.
    Never,
}

const MENU_OPENS: MenuOpens = cfg_select! {
    any(target_os = "linux", target_os = "freebsd") => MenuOpens::OnPress,
    target_os = "windows" => MenuOpens::OnRelease,
    _ => MenuOpens::Never,
};

/// How far the pointer goes with the button down before the window moves: GPUI's own drag threshold and Flutter's pan
/// slop for a mouse (`kPrecisePointerPanSlop`), so that a click with a trembling hand stays a click.
const MOVE_SLOP: Pixels = px(2.);

/// An area of the window that moves it, as the system's own title bar does, on every desktop and by one rule:
///
/// - A press that nothing in the area took moves the window once the pointer moves. So does a finger or a pen, unless
///   a scroll view around the area wants the drag.
/// - A press on a button, a field, a tab, a menu trigger or any other element that listens for clicks, presses or
///   drags stays that element's: it never moves the window, and two of them never zoom it.
/// - A double click on the bare area does what one on the system's title bar does: macOS's and GNOME's setting,
///   elsewhere maximize and restore.
/// - A right click on the bare area opens the window menu on Windows and Linux.
///
/// It does nothing in full screen, on phones and on the web. The app asks for no platform and keeps no state. The area is
/// a box: style it, and put anything in it, other areas included. A [`crate::Scaffold`] has one in its title bar, and
/// over its background with [`crate::Scaffold::background_moves_window`].
///
/// A window whose own title bar is transparent over the area needs `app_owns_titlebar_drag` in its options, or macOS
/// takes the presses there first: [`crate::WindowChrome::options`] sets it.
///
/// A custom element that handles presses in its own mouse listeners calls `Window::take_press` in them.
#[derive(IntoElement)]
pub struct WindowDragArea {
    id: ElementId,
    base: Stateful<Div>,
    children: Vec<AnyElement>,
}

impl WindowDragArea {
    /// An area known by `id`, unique among its siblings.
    pub fn new(id: impl Into<ElementId>) -> Self {
        let id = id.into();
        Self {
            base: div().id(id.clone()),
            id,
            children: Vec::new(),
        }
    }
}

impl Styled for WindowDragArea {
    fn style(&mut self) -> &mut StyleRefinement {
        self.base.style()
    }
}

impl InteractiveElement for WindowDragArea {
    fn interactivity(&mut self) -> &mut Interactivity {
        self.base.interactivity()
    }
}

impl StatefulInteractiveElement for WindowDragArea {}

impl ParentElement for WindowDragArea {
    fn extend(&mut self, elements: impl IntoIterator<Item = AnyElement>) {
        self.children.extend(elements);
    }
}

impl RenderOnce for WindowDragArea {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        self.base
            .children(drag_layer(&self.id, window, cx))
            .children(self.children)
    }
}

/// The press the area follows.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Press {
    Idle,
    /// The last press was a click on the bare area.
    Clicked,
    /// A button went down in the window; whether the press is the area's shows when it bubbles there.
    Down {
        after_click: bool,
    },
    /// The area's own press.
    Held {
        button: MouseButton,
        at: Point<Pixels>,
        click: Click,
    },
    /// A finger on the bare area: a tap, a scroll or a drag to be.
    Touched {
        touch: TouchId,
        after_click: bool,
    },
}

/// What the area's own press is if it ends where it began.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Click {
    First,
    Second,
    /// Not the area's: a `WindowControlArea::Drag` element in it listens for clicks itself.
    Taken,
}

#[derive(Clone, Copy, Debug)]
enum Input {
    /// Any button went down, wherever it was.
    Down,
    /// The press got to the area with nobody in front taking it.
    Bare {
        button: MouseButton,
        at: Point<Pixels>,
        click_count: usize,
        click_taken: bool,
    },
    Moved {
        to: Point<Pixels>,
        left_down: bool,
    },
    Up {
        button: MouseButton,
        at: Point<Pixels>,
        inside: bool,
    },
    /// A finger went down on the bare area.
    Touched(TouchId),
    /// The finger's drag won over scrolls and taps.
    Dragged(TouchId),
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Action {
    MoveWindow,
    DoubleClick,
    OpenMenu(Point<Pixels>),
}

impl Press {
    /// State × input → the next state and what to do.
    fn next(self, input: Input) -> (Self, Option<Action>) {
        let after_click = match self {
            Self::Clicked => true,
            Self::Touched { after_click, .. } => after_click,
            Self::Idle | Self::Down { .. } | Self::Held { .. } => false,
        };
        match (self, input) {
            (_, Input::Down) => (Self::Down { after_click }, None),
            (_, Input::Touched(touch)) => (Self::Touched { touch, after_click }, None),
            (
                Self::Down { after_click },
                Input::Bare {
                    button,
                    at,
                    click_count,
                    click_taken,
                },
            ) => match (button, MENU_OPENS) {
                (MouseButton::Right, MenuOpens::OnPress) => {
                    (Self::Idle, Some(Action::OpenMenu(at)))
                }
                (MouseButton::Left, _) | (MouseButton::Right, MenuOpens::OnRelease) => {
                    let click = match (click_taken, after_click && click_count >= 2) {
                        (true, _) => Click::Taken,
                        (false, true) => Click::Second,
                        (false, false) => Click::First,
                    };
                    (Self::Held { button, at, click }, None)
                }
                (MouseButton::Right, MenuOpens::Never)
                | (MouseButton::Middle | MouseButton::Navigate(_), _) => (Self::Idle, None),
            },
            (
                Self::Held {
                    button: MouseButton::Left,
                    at,
                    ..
                },
                Input::Moved { to, left_down },
            ) => match (left_down, (to - at).magnitude() > f64::from(MOVE_SLOP)) {
                (true, true) => (Self::Idle, Some(Action::MoveWindow)),
                (true, false) => (self, None),
                // The release went elsewhere.
                (false, _) => (Self::Idle, None),
            },
            (
                Self::Held {
                    button: held,
                    click,
                    ..
                },
                Input::Up { button, at, inside },
            ) if held == button => match (inside, button, click) {
                (true, MouseButton::Left, Click::First) => (Self::Clicked, None),
                (true, MouseButton::Left, Click::Second) => (Self::Idle, Some(Action::DoubleClick)),
                (true, MouseButton::Right, _) => (Self::Idle, Some(Action::OpenMenu(at))),
                (false, _, _)
                | (true, MouseButton::Left, Click::Taken)
                | (true, MouseButton::Middle | MouseButton::Navigate(_), _) => (Self::Idle, None),
            },
            (Self::Touched { touch, .. }, Input::Dragged(dragged)) if touch == dragged => {
                (Self::Idle, Some(Action::MoveWindow))
            }
            (
                _,
                Input::Bare { .. } | Input::Moved { .. } | Input::Up { .. } | Input::Dragged(_),
            ) => (self, None),
        }
    }
}

/// Takes `input` and does what it asks. The state is free again when GPUI, giving the press to the system, ends it.
fn step(press: &Entity<Press>, input: Input, window: &mut Window, cx: &mut App) {
    let action = press.update(cx, |press, _| {
        let (next, action) = press.next(input);
        *press = next;
        action
    });
    match action {
        None => {}
        Some(Action::MoveWindow) => window.start_window_move(),
        Some(Action::DoubleClick) => window.titlebar_double_click(),
        Some(Action::OpenMenu(at)) => window.show_window_menu(at),
    }
}

/// The drag area as a layer over its parent's box. It must be the parent's first child: what is painted after it lies in
/// front, and takes its presses first. None where windows do not move.
pub(crate) fn drag_layer(id: &ElementId, window: &mut Window, cx: &mut App) -> Option<AnyElement> {
    if !MOVES_WINDOWS || window.is_fullscreen() {
        return None;
    }
    let press = window.use_keyed_state((id.clone(), "window-drag"), cx, |_, _| Press::Idle);
    Some(
        canvas(
            |bounds, window, _| window.insert_hitbox(bounds, HitboxBehavior::Normal),
            move |_, hitbox, window, _| listen(press, hitbox, window),
        )
        .absolute()
        .top_0()
        .left_0()
        .size_full()
        .into_any_element(),
    )
}

fn listen(press: Entity<Press>, hitbox: Hitbox, window: &mut Window) {
    window.on_mouse_event({
        let (press, hitbox) = (press.clone(), hitbox.clone());
        move |event: &MouseDownEvent, phase, window, cx| {
            if phase.capture() {
                step(&press, Input::Down, window, cx);
            } else if hitbox.is_hovered(window) && !window.press_taken() {
                let click_taken = window.click_taken();
                // An area around this one leaves the press alone.
                window.take_press();
                let bare = Input::Bare {
                    button: event.button,
                    at: event.position,
                    click_count: event.click_count,
                    click_taken,
                };
                step(&press, bare, window, cx);
            }
        }
    });
    window.on_mouse_event({
        let press = press.clone();
        move |event: &MouseMoveEvent, phase, window, cx| {
            if phase.capture() {
                let moved = Input::Moved {
                    to: event.position,
                    left_down: event.pressed_button == Some(MouseButton::Left),
                };
                step(&press, moved, window, cx);
            }
        }
    });
    window.on_mouse_event({
        let (press, hitbox) = (press.clone(), hitbox.clone());
        move |event: &MouseUpEvent, phase, window, cx| {
            if phase.capture() {
                let up = Input::Up {
                    button: event.button,
                    at: event.position,
                    inside: hitbox.is_hovered(window),
                };
                step(&press, up, window, cx);
            }
        }
    });
    window.on_mouse_event({
        let press = press.clone();
        move |event: &TouchEvent, phase, window, cx| {
            let lands = phase.bubble() && event.phase == TouchPhase::Started;
            if lands && hitbox.is_hovered(window) && !window.press_taken() {
                window.leave_touch_to_gestures(event.id);
                step(&press, Input::Touched(event.id), window, cx);
            }
        }
    });
    window.on_mouse_event(move |event: &TouchDragEvent, phase, window, cx| {
        let Some(touch) = window.current_touch_id() else {
            return;
        };
        let ours = matches!(press.read(cx), Press::Touched { touch: held, .. } if *held == touch);
        if !phase.bubble() || !ours || event.phase != TouchPhase::Started {
            return;
        }
        match event.start {
            TouchDragStart::Down => window.compete_for_touch_drag(TouchDragKind::Pan),
            TouchDragStart::PastSlop(TouchDragKind::Pan) => {
                cx.stop_propagation();
                step(&press, Input::Dragged(touch), window, cx);
            }
            TouchDragStart::PastSlop(TouchDragKind::Horizontal | TouchDragKind::Vertical) => {}
        }
    });
}
