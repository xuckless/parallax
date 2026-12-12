//! `player` and `video` on Media Foundation's Media Engine (docs/inlay-windows.md). The engine runs on a thread of its
//! own (windows/engine.rs) and presents into a swap chain of its own; the view shows that swap chain in a visual on
//! GPUI's DirectComposition device, so a frame of video costs GPUI nothing.

mod controls;
mod engine;

use std::cell::{Cell, RefCell};
use std::ffi::c_void;
use std::os::windows::io::{AsRawHandle as _, OwnedHandle};
use std::ptr::NonNull;
use std::rc::{Rc, Weak};

use ::windows::Win32::Foundation::{HANDLE, HWND};
use ::windows::core::Result as Com;
use parallax::gpui::{App, Pixels, Size, Window};
use parallax_inlay::value::{Reader, Value as _};
use parallax_inlay::wire::{Id, event};
use parallax_inlay::{Emitter, Error, Peers, RustInlay, Sight, take_props, windows};

use crate::VideoFit;
use controls::Controls;
use engine::{Change, Engine, Notice};

pub fn player(
    emitter: Emitter,
    window: &mut Window,
    cx: &mut App,
) -> Result<Rc<dyn RustInlay>, Error> {
    let hwnd = windows::hwnd("player", window)?;
    let (notices, noticed) = async_channel::unbounded();
    let engine = Engine::start(emitter, notices)
        .map_err(|error| Error::Create("player", error.to_string()))?;
    let player = Rc::new(Player {
        hwnd,
        engine,
        props: RefCell::new(crate::Player::new("")),
        picture: RefCell::default(),
        drawn: Cell::new(false),
        shown: RefCell::default(),
        controls: RefCell::default(),
    });
    let alive = Rc::downgrade(&player);
    cx.spawn(async move |_| {
        // Ends with the engine's thread, whose end of the channel it is.
        while let Ok(notice) = noticed.recv().await {
            if let Some(player) = alive.upgrade() {
                player.hear(notice);
            }
        }
    })
    .detach();
    Ok(player)
}

pub fn video(
    emitter: Emitter,
    window: &mut Window,
    _: &mut App,
) -> Result<Rc<dyn RustInlay>, Error> {
    let shown = windows::View::new("video", &emitter, window)?;
    Ok(Rc::new_cyclic(|this| View {
        this: this.clone(),
        emitter,
        shown,
        props: RefCell::default(),
        player: RefCell::default(),
        told: Cell::new(false),
        size: Cell::default(),
    }))
}

/// The main thread's end of a player.
struct Player {
    hwnd: HWND,
    engine: Engine,
    props: RefCell<crate::Player>,
    picture: RefCell<Option<Picture>>,
    /// The engine has put a frame in the swap chain, so a view that shows it has a first frame.
    drawn: Cell<bool>,
    /// The view that shows it: the last one made.
    shown: RefCell<Weak<View>>,
    controls: RefCell<Option<Controls>>,
}

/// The engine's swap chain, and the video's size in its own pixels.
struct Picture {
    swap_chain: OwnedHandle,
    size: [f64; 2],
}

impl Player {
    fn hear(&self, notice: Notice) {
        match notice {
            Notice::Picture { swap_chain, size } => {
                self.picture.replace(Some(Picture { swap_chain, size }));
                self.with_view(|view| view.show(self));
            }
            Notice::Drawn => {
                self.drawn.set(true);
                self.with_view(|view| view.tell_drawn(self));
            }
            Notice::Playing(playing) => {
                self.props.borrow_mut().playing = playing;
                self.name();
            }
        }
    }

    fn with_view(&self, tell: impl FnOnce(&View)) {
        let view = self.shown.borrow().upgrade();
        // It may show another player by now.
        if let Some(view) = view
            && view
                .player
                .borrow()
                .as_deref()
                .is_some_and(|player| std::ptr::eq(player, self))
        {
            tell(&view);
        }
    }

    /// What Windows' media overlay shows, once the app names what plays.
    fn name(&self) {
        if let Err(error) = self.try_name() {
            log::warn!("inlay-video: no media controls: {error}");
        }
    }

    fn try_name(&self) -> Com<()> {
        let props = self.props.borrow();
        let mut controls = self.controls.borrow_mut();
        if props.title.is_empty() && props.artist.is_empty() && controls.is_none() {
            return Ok(());
        }
        let controls = match &mut *controls {
            Some(controls) => controls,
            none => none.insert(Controls::new(self.hwnd, &self.engine)?),
        };
        controls.set(&props.title, &props.artist, props.playing)
    }
}

impl RustInlay for Player {
    fn view(&self) -> Option<NonNull<c_void>> {
        None
    }

    fn apply(&self, mask: u64, from: &mut Reader, _: &Peers) {
        if take_props!(
            from,
            mask,
            self.props.borrow_mut(),
            [
                source, playing, muted, volume, rate, looped, background, headers, drm, title,
                artist, time_every,
            ]
        )
        .is_none()
        {
            log::error!("inlay-video: player's props do not decode");
            return;
        }
        // Another source: the views wait for its first frame with what they show.
        if mask & 1 != 0 {
            self.drawn.set(false);
        }
        self.engine
            .tell(Change::Props(mask, Box::new(self.props.borrow().clone())));
        self.name();
    }

    fn command(&self, index: u16, from: &mut Reader, _: &Peers) {
        // `seek`, the only one.
        match (index, f64::take(from)) {
            (0, Some(at)) => self.engine.tell(Change::Seek(at)),
            _ => log::error!("inlay-video: player's command {index} does not decode"),
        }
    }
}

struct View {
    this: Weak<View>,
    emitter: Emitter,
    /// Holds the engine's swap chain, placed by [`Fit`].
    shown: windows::View,
    props: RefCell<Props>,
    player: RefCell<Option<Rc<Player>>>,
    /// Its inlay knows it has drawn. A pooled view's next inlay asks again.
    told: Cell<bool>,
    /// Device px.
    size: Cell<[f64; 2]>,
}

/// `video`'s props, in the spec's order.
#[derive(Default)]
struct Props {
    player: Id,
    fit: VideoFit,
    auto_picture_in_picture: bool,
}

impl View {
    /// `player` shows here from now on.
    fn attach(&self, player: &Player) {
        player.shown.replace(self.this.clone());
        self.show(player);
    }

    /// Shows `player`'s swap chain, once it has one.
    fn show(&self, player: &Player) {
        let shown = (|| {
            let picture = player.picture.borrow();
            let Some(picture) = &*picture else {
                return Ok(());
            };
            let handle = HANDLE(picture.swap_chain.as_raw_handle());
            self.shown.show_handle(handle)?;
            self.place(player, picture)
        })()
        .and_then(|()| self.shown.commit());
        if let Err(error) = shown {
            log::error!("inlay-video: cannot show the player: {error}");
        }
    }

    fn tell_drawn(&self, player: &Player) {
        if player.drawn.get() && !self.told.replace(true) {
            self.emitter.emit(event::DRAWN, Vec::new());
        }
    }

    /// Fits the picture into the view, and has the engine scale its frames to that many pixels.
    fn place(&self, player: &Player, picture: &Picture) -> Com<()> {
        let Some(fit) = Fit::new(self.size.get(), picture.size, self.props.borrow().fit) else {
            return Ok(());
        };
        player.engine.tell(Change::Size(fit.size));
        self.shown.place(fit.offset, fit.scale)
    }
}

impl RustInlay for View {
    fn view(&self) -> Option<NonNull<c_void>> {
        self.shown.pointer()
    }

    fn apply(&self, mask: u64, from: &mut Reader, peers: &Peers) {
        if take_props!(
            from,
            mask,
            self.props.borrow_mut(),
            [player, fit, auto_picture_in_picture]
        )
        .is_none()
        {
            log::error!("inlay-video: video's props do not decode");
            return;
        }
        if mask & 1 != 0 {
            let next = peers.get::<Player>(self.props.borrow().player);
            self.player.replace(next);
            // Not the last player's picture while this one loads.
            if let Err(error) = self.shown.show(None) {
                log::error!("inlay-video: {error}");
            }
        }
        let player = self.player.borrow().clone();
        if let Some(player) = player {
            self.attach(&player);
        }
    }

    fn renew(&self) {
        self.told.set(false);
    }

    /// Follows the props in a frame's changes, and comes without any when a pooled view is shown as it was.
    fn sight(&self, sight: Sight) {
        let player = self.player.borrow().clone();
        if let Some(player) = player
            && sight != Sight::Far
        {
            // Another view may have had the player while this one was in the pool. Not in `renew`: the next inlay's
            // player is not known there, and the last one's may show elsewhere.
            if !self.told.get() {
                self.attach(&player);
            }
            self.tell_drawn(&player);
        }
    }

    /// Windows has no picture in picture for an app's own video.
    fn command(&self, _: u16, _: &mut Reader, _: &Peers) {
        log::warn!("inlay-video: Windows has no picture in picture");
    }

    fn resize(&self, size: Size<Pixels>, scale: f32) {
        self.size
            .set([size.width, size.height].map(|length| f64::from(f32::from(length) * scale)));
        let player = self.player.borrow().clone();
        // Not committed here: GPUI commits this frame's new place and clip with it.
        if let Some(player) = player
            && let Some(picture) = &*player.picture.borrow()
            && let Err(error) = self.place(&player, picture)
        {
            log::error!("inlay-video: cannot resize: {error}");
        }
    }
}

/// How a picture fills a view: its size in device px, where that goes, and the stretch over it.
struct Fit {
    size: [u32; 2],
    offset: [f32; 2],
    scale: [f32; 2],
}

impl Fit {
    /// The engine keeps the video's shape in any size it is given, so `fill` stretches the fitted picture. `None` while
    /// either has no area.
    fn new(view: [f64; 2], video: [f64; 2], fit: VideoFit) -> Option<Self> {
        if view.iter().chain(&video).any(|length| *length < 1.) {
            return None;
        }
        let [across, down] = [view[0] / video[0], view[1] / video[1]];
        let ratio = match fit {
            VideoFit::Contain | VideoFit::Fill => across.min(down),
            VideoFit::Cover => across.max(down),
        };
        let size = video.map(|length| (length * ratio).round().max(1.));
        let scale = match fit {
            VideoFit::Contain | VideoFit::Cover => [1., 1.],
            VideoFit::Fill => [view[0] / size[0], view[1] / size[1]],
        };
        let offset = [0, 1].map(|axis| ((view[axis] - size[axis] * scale[axis]) / 2.).round());
        Some(Self {
            size: size.map(|length| length as u32),
            offset: offset.map(|length| length as f32),
            scale: scale.map(|factor| factor as f32),
        })
    }
}
