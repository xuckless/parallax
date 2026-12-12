//! `player` and `video` on the system's GStreamer (docs/inlay-linux.md). A player's pipeline runs on a thread of its
//! own (linux/engine.rs) and hands its pictures straight to the view that shows it, so a frame of video costs GPUI
//! nothing.

mod engine;

use std::cell::{Cell, RefCell};
use std::ffi::c_void;
use std::ptr::NonNull;
use std::rc::{Rc, Weak};
use std::sync::Arc;

use parallax::gpui::{App, Bounds, Pixels, Point, Size, Window, point, px, size};
use parallax_inlay::linux::{self, Told, Worker, gst};
use parallax_inlay::value::{Reader, Value as _};
use parallax_inlay::wire::{Id, event};
use parallax_inlay::{Emitter, Error, Peers, RustInlay, Sight, take_props};

use crate::VideoFit;
use engine::{Change, Screen, Stage, Wake};

pub fn player(
    emitter: Emitter,
    window: &mut Window,
    cx: &mut App,
) -> Result<Rc<dyn RustInlay>, Error> {
    gst::available().map_err(|missing| {
        log::error!("inlay-video: no GStreamer on this system: {missing}");
        Error::Unsupported("player")
    })?;
    // A player without a picture would go on as if it showed one.
    linux::shows(window, cx).map_err(|why| {
        log::error!("inlay-video: {why}");
        Error::Unsupported("player")
    })?;
    let stage = Arc::<Stage>::default();
    let engine = {
        let formats = linux::gpu(window, cx).map_or_else(Vec::new, |gpu| gpu.formats);
        let stage = stage.clone();
        Worker::new("parallax-video", cx, move |changes, inbox| {
            engine::run(emitter, stage, formats, inbox, &changes);
        })
    };
    Ok(Rc::new(Player {
        engine: engine.map_err(|error| Error::Create("player", error))?,
        stage,
        props: RefCell::new(crate::Player::new("")),
    }))
}

pub fn video(
    emitter: Emitter,
    window: &mut Window,
    cx: &mut App,
) -> Result<Rc<dyn RustInlay>, Error> {
    let (wake, woken) = async_channel::unbounded();
    let refused = wake.clone();
    let shown = linux::View::new(window, cx, move |told| match told {
        Told::Drawn => emitter.emit(event::DRAWN, Vec::new()),
        // GStreamer's clock paces the pictures.
        Told::Next => {}
        Told::Refused => {
            refused.try_send(Wake::Refused).ok();
        }
    })
    .map_err(Error::Attach)?;
    let view = Rc::new(View {
        screen: Screen {
            frames: shown.frames(),
            wake,
        },
        shown,
        props: RefCell::default(),
        player: RefCell::default(),
        part: Cell::new(WHOLE),
    });
    let alive = Rc::downgrade(&view);
    window
        .spawn(cx, async move |cx| {
            while let Ok(wake) = woken.recv().await {
                let Some(view) = alive.upgrade() else {
                    return;
                };
                match wake {
                    Wake::Place => drop(cx.update(|window, _| window.refresh())),
                    Wake::Refused => {
                        if let Some(player) = view.player.borrow().upgrade() {
                            player.engine.send(Change::Refused);
                        }
                    }
                }
            }
        })
        .detach();
    Ok(view)
}

/// The main thread's end of a player.
struct Player {
    engine: Worker<Change>,
    stage: Arc<Stage>,
    props: RefCell<crate::Player>,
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
            return log::error!("inlay-video: player's props do not decode");
        }
        let props = Box::new(self.props.borrow().clone());
        self.engine.send(Change::Props(mask, props));
    }

    fn command(&self, index: u16, from: &mut Reader, _: &Peers) {
        // `seek`, the only one.
        match (index, f64::take(from)) {
            (0, Some(at)) => self.engine.send(Change::Seek(at)),
            _ => log::error!("inlay-video: player's command {index} does not decode"),
        }
    }
}

struct View {
    screen: Screen,
    shown: linux::View,
    props: RefCell<Props>,
    /// Its object owns it: a view waiting in the pool must not keep it playing.
    player: RefCell<Weak<Player>>,
    /// The part of the picture that shows, as fractions.
    part: Cell<Bounds<f32>>,
}

/// `video`'s props, in the spec's order.
#[derive(Default)]
struct Props {
    player: Id,
    fit: VideoFit,
    auto_picture_in_picture: bool,
}

impl View {
    /// The player's view before this one gets the picture back.
    fn let_go(&self) {
        if let Some(player) = self.player.take().upgrade() {
            player.stage.leave(&self.screen);
        }
    }
}

impl Drop for View {
    fn drop(&mut self) {
        self.let_go();
    }
}

impl RustInlay for View {
    fn view(&self) -> Option<NonNull<c_void>> {
        Some(self.shown.proxy())
    }

    fn attached(&self, view: &parallax::gpui::NativeView) {
        self.shown.attached(view);
        self.shown.part(self.part.get());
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
            return log::error!("inlay-video: video's props do not decode");
        }
        // Props come after the frame that asked for the place they change.
        self.screen.wake.try_send(Wake::Place).ok();
        if mask & 1 == 0 {
            return;
        }
        self.let_go();
        if let Some(next) = peers.get::<Player>(self.props.borrow().player) {
            self.player.replace(Rc::downgrade(&next));
            next.stage.join(self.screen.clone());
        }
    }

    fn command(&self, _: u16, _: &mut Reader, _: &Peers) {
        log::warn!("inlay-video: Wayland has no picture in picture for an app's own video");
    }

    /// Far: it goes to the pool, and its next inlay sends all of its props.
    fn sight(&self, sight: Sight) {
        self.shown.sight(sight);
        if sight == Sight::Far {
            self.let_go();
        }
    }

    fn renew(&self) {
        self.shown.renew();
    }

    fn place(&self, room: Size<Pixels>) -> Bounds<Pixels> {
        let video = self
            .player
            .borrow()
            .upgrade()
            .and_then(|player| player.stage.size());
        let (place, part) = fit(self.props.borrow().fit, room, video);
        if self.part.replace(part) != part {
            self.shown.part(part);
        }
        place
    }
}

/// All of a picture.
const WHOLE: Bounds<f32> = Bounds {
    origin: point(0., 0.),
    size: size(1., 1.),
};

/// Where in `room` the view goes, and which part of the picture it shows. All of both until the video's size is known.
fn fit(
    fit: VideoFit,
    room: Size<Pixels>,
    video: Option<Size<f64>>,
) -> (Bounds<Pixels>, Bounds<f32>) {
    let whole = Bounds::new(Point::default(), room);
    let (width, height) = (f32::from(room.width), f32::from(room.height));
    let Some(video) = video.filter(|_| width > 0. && height > 0.) else {
        return (whole, WHOLE);
    };
    // The picture's width to the room's, at the same height.
    let ratio = (video.width / video.height) as f32 * height / width;
    // The share of each axis the narrower of the two takes of the other, centred.
    let share = |of: Size<f32>| {
        Bounds::new(
            point((1. - of.width) / 2., (1. - of.height) / 2.),
            size(of.width, of.height),
        )
    };
    match fit {
        VideoFit::Fill => (whole, WHOLE),
        VideoFit::Contain => {
            let share = share(size(ratio.min(1.), ratio.recip().min(1.)));
            let place = Bounds::new(
                point(px(share.origin.x * width), px(share.origin.y * height)),
                size(px(share.size.width * width), px(share.size.height * height)),
            );
            (place, WHOLE)
        }
        VideoFit::Cover => (whole, share(size(ratio.recip().min(1.), ratio.min(1.)))),
    }
}
