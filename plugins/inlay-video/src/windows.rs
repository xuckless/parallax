//! `player` and `video` on Media Foundation's Media Engine (docs/inlay-windows.md). The engine runs on a thread of its
//! own (windows/engine.rs) and presents into a swap chain of its own; the view shows that swap chain in a visual on
//! GPUI's DirectComposition device, so a frame of video costs GPUI nothing.

mod controls;
mod engine;

use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::ffi::c_void;
use std::os::windows::io::{AsRawHandle as _, OwnedHandle};
use std::ptr::NonNull;
use std::rc::{Rc, Weak};

use ::windows::Win32::Foundation::{HANDLE, HWND};
use ::windows::core::Result as Com;
use parallax::gpui::{App, Global, Pixels, Size, Window};
use parallax_inlay::value::{Reader, Value as _};
use parallax_inlay::wire::{Id, event};
use parallax_inlay::{Emitter, Error, Peers, RustInlay, Sight, take_props, windows};

use crate::VideoFit;
use controls::Controls;
use engine::{Change, Engine, Notice};

/// The player that has a window's media controls, by its `HWND`. A GPUI global because Windows has one set of controls a
/// window and tells every listener of them, so the players of a window must know of each other. Set by the first player.
#[derive(Clone, Default)]
struct Owners(Rc<RefCell<HashMap<usize, Weak<Player>>>>);

impl Global for Owners {}

pub fn player(
    emitter: Emitter,
    window: &mut Window,
    cx: &mut App,
) -> Result<Rc<dyn RustInlay>, Error> {
    let hwnd = windows::hwnd("player", window)?;
    let (notices, noticed) = async_channel::unbounded();
    let engine = Engine::start(emitter, notices)
        .map_err(|error| Error::Create("player", error.to_string()))?;
    let owners = cx.default_global::<Owners>().clone();
    let player = Rc::new_cyclic(|this| Player {
        this: this.clone(),
        owners,
        hwnd,
        engine,
        props: RefCell::new(crate::Player::new("")),
        picture: RefCell::default(),
        drawn: Cell::new(false),
        views: RefCell::default(),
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
    this: Weak<Player>,
    owners: Owners,
    hwnd: HWND,
    engine: Engine,
    props: RefCell<crate::Player>,
    picture: RefCell<Option<Picture>>,
    /// The engine has put a frame in the swap chain, so a view that shows it has a first frame.
    drawn: Cell<bool>,
    /// The views that show it. The last one has the picture; the one before gets it back.
    views: RefCell<Vec<Weak<View>>>,
    /// While it is the window's owner of them.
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
                self.name(playing);
            }
        }
    }

    fn with_view(&self, tell: impl FnOnce(&View)) {
        let view = self.views.borrow().last().and_then(Weak::upgrade);
        if let Some(view) = view {
            tell(&view);
        }
    }

    /// What Windows' media overlay shows, once the app names what plays. Of the players with a name, the one that `began`
    /// to play last has it.
    fn name(&self, began: bool) {
        if let Err(error) = self.try_name(began) {
            log::warn!("inlay-video: no media controls: {error}");
        }
    }

    fn try_name(&self, began: bool) -> Com<()> {
        let props = self.props.borrow();
        if self.controls.borrow().is_none() {
            if props.title.is_empty() && props.artist.is_empty() {
                return Ok(());
            }
            let mut owners = self.owners.0.borrow_mut();
            let owner = owners.entry(self.hwnd.0 as usize).or_default();
            if let Some(past) = owner.upgrade() {
                if !began {
                    return Ok(());
                }
                past.controls.take();
            }
            let controls = Controls::new(self.hwnd, &self.engine)?;
            self.controls.replace(Some(controls));
            *owner = self.this.clone();
        }
        let controls = self.controls.borrow();
        let Some(controls) = &*controls else {
            return Ok(());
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
        // Another name on one that plays is another start: the next title of a list.
        let began = mask & (1 << 1 | 1 << 9 | 1 << 10) != 0 && self.props.borrow().playing;
        self.name(began);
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
    /// `player` shows here from now on, and no more where it did.
    fn take(&self, player: Rc<Player>) {
        player.with_view(View::clear);
        player.views.borrow_mut().push(self.this.clone());
        self.show(&player);
        self.player.replace(Some(player));
    }

    /// Lets its player go: a view in the pool must not keep one playing.
    fn let_go(&self) {
        let Some(player) = self.player.take() else {
            return;
        };
        let had = self.has(&player);
        player
            .views
            .borrow_mut()
            .retain(|view| !view.ptr_eq(&self.this));
        self.clear();
        if had {
            player.with_view(|view| {
                view.show(&player);
                view.tell_drawn(&player);
            });
        }
    }

    /// Not in another view made later.
    fn has(&self, player: &Player) -> bool {
        let views = player.views.borrow();
        views.last().is_some_and(|last| last.ptr_eq(&self.this))
    }

    fn clear(&self) {
        if let Err(error) = self.shown.show(None).and_then(|()| self.shown.commit()) {
            log::error!("inlay-video: {error}");
        }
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
            self.let_go();
            if let Some(next) = peers.get::<Player>(self.props.borrow().player) {
                self.take(next);
            }
            return;
        }
        let player = self.player.borrow().clone();
        if let Some(player) = player.filter(|player| self.has(player)) {
            self.show(&player);
        }
    }

    fn leave(&self) {
        self.let_go();
    }

    fn renew(&self) {
        self.told.set(false);
    }

    /// Follows the props in a frame's changes. Far: it goes to the pool, and its next inlay sends all of its props.
    fn sight(&self, sight: Sight) {
        if sight == Sight::Far {
            return self.let_go();
        }
        let player = self.player.borrow().clone();
        if let Some(player) = player.filter(|player| self.has(player)) {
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
        if let Some(player) = player.filter(|player| self.has(player))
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
