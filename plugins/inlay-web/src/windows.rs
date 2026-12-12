//! `web_session` and `web_view` on WebView2's visual hosting (docs/inlay-windows.md): the session owns the page, the
//! view the DirectComposition visual on GPUI's own device it renders into, so there is no child window. WebView2 takes
//! no mouse input of its own there: the view sends it on.

mod session;

use std::cell::{Cell, RefCell};
use std::ffi::c_void;
use std::ptr::NonNull;
use std::rc::{Rc, Weak};

use parallax::gpui::{
    App, Edges, Modifiers, MouseButton, NavigationDirection, Pixels, PlatformInput, Point,
    ScrollDelta, Size, Window,
};
use parallax_inlay::value::Reader;
use parallax_inlay::wire::{Id, event};
use parallax_inlay::{Emitter, Error, Peers, RustInlay, Sight, take_props};
use raw_window_handle::{HasWindowHandle, RawWindowHandle};
use webview2_com::Microsoft::Web::WebView2::Win32::*;
use windows::Win32::Foundation::{HWND, RECT};
use windows::Win32::Graphics::DirectComposition::{IDCompositionDevice, IDCompositionVisual};
use windows::core::Interface as _;

use session::Session;

pub fn web_session(
    emitter: Emitter,
    window: &mut Window,
    _: &mut App,
) -> Result<Rc<dyn RustInlay>, Error> {
    Ok(Session::new(emitter, hwnd("web_session", window)?))
}

pub fn web_view(
    emitter: Emitter,
    window: &mut Window,
    _: &mut App,
) -> Result<Rc<dyn RustInlay>, Error> {
    let refused = |why: String| Error::Create("web_view", why);
    // The page's visual must be on GPUI's own device, the one its window's visual tree is on.
    let device = parallax::windows::composition_device(window)
        .ok_or_else(|| refused("the window has no DirectComposition device".into()))?;
    // SAFETY: plain creation on a live device, on its own (the main) thread.
    let visual = unsafe { device.CreateVisual() }.map_err(|error| refused(error.to_string()))?;
    let hwnd = hwnd("web_view", window)?;
    let view = Rc::new_cyclic(|this| View {
        this: this.clone(),
        emitter,
        hwnd,
        device,
        visual,
        props: RefCell::default(),
        session: RefCell::default(),
        place: Cell::default(),
        visible: Cell::new(true),
    });
    // A lost GPU device gives GPUI a new DirectComposition device, which this visual can't join. GPUI calls this inside
    // its recovery and never forgets it: only say so, and only while the view lives.
    let alive = Rc::downgrade(&view);
    let watching = parallax::windows::on_composition_device_changed(window, move || {
        if let Some(view) = alive.upgrade() {
            view.emitter.emit(event::LOST, Vec::new());
        }
    });
    if !watching {
        log::warn!("inlay-web: cannot watch the composition device; a lost GPU blanks the page");
    }
    Ok(view)
}

fn hwnd(kind: &'static str, window: &Window) -> Result<HWND, Error> {
    // `Window` has a `window_handle` of its own.
    match HasWindowHandle::window_handle(window).map(|handle| handle.as_raw()) {
        Ok(RawWindowHandle::Win32(handle)) => Ok(HWND(handle.hwnd.get() as _)),
        _ => Err(Error::Create(kind, "not a Win32 window".into())),
    }
}

/// Where a session's page shows.
struct View {
    this: Weak<View>,
    emitter: Emitter,
    hwnd: HWND,
    device: IDCompositionDevice,
    visual: IDCompositionVisual,
    props: RefCell<Props>,
    session: RefCell<Option<Rc<Session>>>,
    place: Cell<Place>,
    visible: Cell<bool>,
}

/// `web_view`'s props, in the spec's order.
#[derive(Default)]
struct Props {
    session: Id,
    transparent: bool,
    insets: Edges<f64>,
}

#[derive(Clone, Copy, Default)]
struct Place {
    origin: Point<Pixels>,
    size: Size<Pixels>,
    scale: f32,
}

impl View {
    /// Device px in the window. WebView2 renders at its visual's origin (GPUI places the visual), but places its popups
    /// (a `<select>`'s list, the context menu, the IME's candidates) from these bounds, as Microsoft's WinComp sample
    /// sets them.
    fn bounds(&self) -> RECT {
        let Place {
            origin,
            size,
            scale,
        } = self.place.get();
        let px = |length: Pixels| (f32::from(length) * scale).round() as i32;
        RECT {
            left: px(origin.x),
            top: px(origin.y),
            right: px(origin.x + size.width),
            bottom: px(origin.y + size.height),
        }
    }

    fn insets(&self) -> Edges<f64> {
        self.props.borrow().insets
    }

    fn transparent(&self) -> bool {
        self.props.borrow().transparent
    }

    fn with_session(&self, tell: impl FnOnce(&Session)) {
        let session = self.session.borrow().clone();
        if let Some(session) = session {
            tell(&session);
        }
    }

    fn placed(&self, change: impl FnOnce(&mut Place)) {
        let mut place = self.place.get();
        change(&mut place);
        self.place.set(place);
        self.with_session(|session| session.place(self));
    }

    /// WebView2's positions are device px from the page's top left.
    fn at(&self, position: Point<Pixels>) -> [i32; 2] {
        let scale = self.place.get().scale;
        [position.x, position.y].map(|logical| (f32::from(logical) * scale).round() as i32)
    }
}

impl RustInlay for View {
    fn view(&self) -> Option<NonNull<c_void>> {
        NonNull::new(self.visual.as_raw())
    }

    fn apply(&self, mask: u64, from: &mut Reader, peers: &Peers) {
        if take_props!(
            from,
            mask,
            self.props.borrow_mut(),
            [session, transparent, insets]
        )
        .is_none()
        {
            log::error!("inlay-web: web_view's props do not decode");
            return;
        }
        if mask & 1 != 0 {
            let next = peers.get::<Session>(self.props.borrow().session);
            let past = self.session.replace(next);
            if let Some(past) = past {
                past.leave(self);
            }
            self.with_session(|session| session.show(self));
        } else {
            self.with_session(|session| session.dress(self));
        }
    }

    fn command(&self, _: u16, _: &mut Reader, _: &Peers) {}

    fn sight(&self, sight: Sight) {
        // A hidden page stops painting and its timers slow down.
        self.visible.set(sight != Sight::Far);
        self.with_session(|session| session.reveal(self));
    }

    fn resize(&self, size: Size<Pixels>, scale: f32) {
        self.placed(|place| {
            place.size = size;
            place.scale = scale;
        });
    }

    fn moved(&self, origin: Point<Pixels>, scale: f32) {
        self.placed(|place| {
            place.origin = origin;
            place.scale = scale;
        });
    }

    fn focus(&self, focused: bool) {
        self.with_session(|session| session.focus(self, focused));
    }

    /// Keys never come here while the page has them: WebView2 takes the window's keyboard focus and reads them itself.
    fn input(&self, input: &PlatformInput) -> bool {
        let Some(session) = self.session.borrow().clone() else {
            return false;
        };
        let send = |kind, keys, data: i32, position| {
            session.mouse(kind, keys, data as u32, self.at(position));
        };
        match input {
            PlatformInput::MouseDown(event) => {
                let Some(button) = Button::of(event.button) else {
                    return false;
                };
                // Windows sends every second press of a run as a double click.
                let kind = match event.click_count % 2 {
                    0 => button.double,
                    _ => button.down,
                };
                let keys = virtual_keys(event.modifiers, Some(event.button));
                send(kind, keys, button.data, event.position);
                // Also when it is GPUI's focused view already: the window may have been left and come back to.
                session.focus(self, true);
                true
            }
            PlatformInput::MouseUp(event) => {
                let Some(button) = Button::of(event.button) else {
                    return false;
                };
                let keys = virtual_keys(event.modifiers, None);
                send(button.up, keys, button.data, event.position);
                true
            }
            PlatformInput::MouseMove(event) => {
                let keys = virtual_keys(event.modifiers, event.pressed_button);
                send(COREWEBVIEW2_MOUSE_EVENT_KIND_MOVE, keys, 0, event.position);
                session.show_cursor();
                true
            }
            PlatformInput::MouseExited(_) => {
                session.mouse(
                    COREWEBVIEW2_MOUSE_EVENT_KIND_LEAVE,
                    COREWEBVIEW2_MOUSE_EVENT_VIRTUAL_KEYS_NONE,
                    0,
                    [0, 0],
                );
                true
            }
            PlatformInput::Scroll(event) => {
                let notches = match event.delta {
                    ScrollDelta::Lines(lines) => [lines.x, lines.y].map(|n| n / LINES_PER_NOTCH),
                    ScrollDelta::Pixels(pixels) => {
                        [pixels.x, pixels.y].map(|n| f32::from(n) / PIXELS_PER_NOTCH)
                    }
                };
                let keys = virtual_keys(event.modifiers, None);
                // Away from the person is positive in both; right is positive in Windows' and negative in GPUI's.
                for (kind, notches) in [
                    (COREWEBVIEW2_MOUSE_EVENT_KIND_HORIZONTAL_WHEEL, -notches[0]),
                    (COREWEBVIEW2_MOUSE_EVENT_KIND_WHEEL, notches[1]),
                ] {
                    if notches != 0. {
                        let data = (notches * WHEEL_DELTA).round() as i32;
                        send(kind, keys, data, event.position);
                    }
                }
                true
            }
            // A key here means GPUI's window has the keyboard while its focus is on the page: the page gets the next
            // ones. Tab is the page's own way out (`Session::leave_by_tab`).
            PlatformInput::KeyDown(event) => {
                if event.keystroke.key != "tab" {
                    session.focus(self, true);
                }
                false
            }
            _ => false,
        }
    }
}

/// The page outlives its view: it goes on without one.
impl Drop for View {
    fn drop(&mut self) {
        self.with_session(|session| session.leave(self));
    }
}

/// A wheel notch in SendMouseInput's mouseData (WHEEL_DELTA), and the lines GPUI turns it into (Windows' default).
const WHEEL_DELTA: f32 = 120.;
const LINES_PER_NOTCH: f32 = 3.;
/// What a notch scrolls in Chromium on Windows: 3 lines of 100 / 3 px. A precise touchpad's pixel deltas use it.
const PIXELS_PER_NOTCH: f32 = 100.;

/// A GPUI button as WebView2's events, its virtual key while held, and the data that tells the X buttons apart.
struct Button {
    button: MouseButton,
    down: COREWEBVIEW2_MOUSE_EVENT_KIND,
    up: COREWEBVIEW2_MOUSE_EVENT_KIND,
    double: COREWEBVIEW2_MOUSE_EVENT_KIND,
    keys: COREWEBVIEW2_MOUSE_EVENT_VIRTUAL_KEYS,
    data: i32,
}

impl Button {
    fn of(button: MouseButton) -> Option<&'static Self> {
        BUTTONS.iter().find(|row| row.button == button)
    }
}

/// Extend with a row per button.
const BUTTONS: [Button; 5] = [
    Button {
        button: MouseButton::Left,
        down: COREWEBVIEW2_MOUSE_EVENT_KIND_LEFT_BUTTON_DOWN,
        up: COREWEBVIEW2_MOUSE_EVENT_KIND_LEFT_BUTTON_UP,
        double: COREWEBVIEW2_MOUSE_EVENT_KIND_LEFT_BUTTON_DOUBLE_CLICK,
        keys: COREWEBVIEW2_MOUSE_EVENT_VIRTUAL_KEYS_LEFT_BUTTON,
        data: 0,
    },
    Button {
        button: MouseButton::Right,
        down: COREWEBVIEW2_MOUSE_EVENT_KIND_RIGHT_BUTTON_DOWN,
        up: COREWEBVIEW2_MOUSE_EVENT_KIND_RIGHT_BUTTON_UP,
        double: COREWEBVIEW2_MOUSE_EVENT_KIND_RIGHT_BUTTON_DOUBLE_CLICK,
        keys: COREWEBVIEW2_MOUSE_EVENT_VIRTUAL_KEYS_RIGHT_BUTTON,
        data: 0,
    },
    Button {
        button: MouseButton::Middle,
        down: COREWEBVIEW2_MOUSE_EVENT_KIND_MIDDLE_BUTTON_DOWN,
        up: COREWEBVIEW2_MOUSE_EVENT_KIND_MIDDLE_BUTTON_UP,
        double: COREWEBVIEW2_MOUSE_EVENT_KIND_MIDDLE_BUTTON_DOUBLE_CLICK,
        keys: COREWEBVIEW2_MOUSE_EVENT_VIRTUAL_KEYS_MIDDLE_BUTTON,
        data: 0,
    },
    Button {
        button: MouseButton::Navigate(NavigationDirection::Back),
        down: COREWEBVIEW2_MOUSE_EVENT_KIND_X_BUTTON_DOWN,
        up: COREWEBVIEW2_MOUSE_EVENT_KIND_X_BUTTON_UP,
        double: COREWEBVIEW2_MOUSE_EVENT_KIND_X_BUTTON_DOUBLE_CLICK,
        keys: COREWEBVIEW2_MOUSE_EVENT_VIRTUAL_KEYS_X_BUTTON1,
        data: 1,
    },
    Button {
        button: MouseButton::Navigate(NavigationDirection::Forward),
        down: COREWEBVIEW2_MOUSE_EVENT_KIND_X_BUTTON_DOWN,
        up: COREWEBVIEW2_MOUSE_EVENT_KIND_X_BUTTON_UP,
        double: COREWEBVIEW2_MOUSE_EVENT_KIND_X_BUTTON_DOUBLE_CLICK,
        keys: COREWEBVIEW2_MOUSE_EVENT_VIRTUAL_KEYS_X_BUTTON2,
        data: 2,
    },
];

/// WebView2's virtual keys for the modifiers and the button held.
fn virtual_keys(
    modifiers: Modifiers,
    held: Option<MouseButton>,
) -> COREWEBVIEW2_MOUSE_EVENT_VIRTUAL_KEYS {
    let button = held
        .and_then(Button::of)
        .map_or(COREWEBVIEW2_MOUSE_EVENT_VIRTUAL_KEYS_NONE, |row| row.keys);
    // (held, key) pairs; extend with a row per modifier WebView2 takes.
    [
        (modifiers.shift, COREWEBVIEW2_MOUSE_EVENT_VIRTUAL_KEYS_SHIFT),
        (
            modifiers.control,
            COREWEBVIEW2_MOUSE_EVENT_VIRTUAL_KEYS_CONTROL,
        ),
    ]
    .into_iter()
    .filter(|(held, _)| *held)
    .fold(button, |keys, (_, key)| {
        COREWEBVIEW2_MOUSE_EVENT_VIRTUAL_KEYS(keys.0 | key.0)
    })
}
