//! A player's GStreamer pipeline, on a thread of its own: starting GStreamer, opening a source and changing a
//! pipeline's state can all wait. Everything reaches it as a [`Change`], the pipeline's own messages included, in
//! order and without locks.
//!
//! Ported from jazzfool/iced_video_player src/video.rs @ a822ce08757c949a5e49298e63c5ad2e16c2bd3c. Copyright
//! jazzfool. MIT OR Apache-2.0 (taken under Apache-2.0), see third_party/iced-video-player/LICENSE.

use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError, Weak};
use std::time::Duration;

use parallax::gpui::Size;
use parallax_inlay::InlayEventSender;
use parallax_inlay::linux::gst::{self, Change as Moved, Element, Message, Sample, State, Value};
use parallax_inlay::linux::{DmabufFormat, Frames};

use crate::{PlaybackStatus, PlaybackTime, VideoPlayerEvent, VideoPlayerProps, VideoSize};

/// What the player's thread hears.
pub enum Change {
    Props(u64, Box<VideoPlayerProps>),
    /// Seconds.
    Seek(f64),
    /// The compositor can't show the GPU's own pictures after all.
    Refused,
    /// From the pipeline of this number.
    Heard(u32, Message),
}

/// What wakes the view that shows a player.
pub enum Wake {
    /// The video's size, or how it fits, is another: the view wants its place again.
    Place,
    Refused,
}

/// A view, to whatever makes its pictures.
#[derive(Clone)]
pub struct Screen {
    pub frames: Frames,
    pub wake: async_channel::Sender<Wake>,
}

/// Where a player's pictures go: from GStreamer's streaming threads to the view, if one shows it.
#[derive(Default)]
pub struct Stage {
    /// Held while a picture is copied.
    scene: Mutex<Scene>,
    /// The last picture's, as it is to be shown. Apart, so a frame of the app's never waits for a copy. Set only with
    /// `scene` held.
    size: Mutex<Option<Size<f64>>>,
}

#[derive(Default)]
struct Scene {
    /// The last picture, for a view that comes later.
    picture: Option<Sample>,
    /// The views that show it. The last one has the picture; the one before gets it back.
    screens: Vec<Screen>,
}

impl Stage {
    fn scene(&self) -> MutexGuard<'_, Scene> {
        // Plain values: what a panic left is still whole.
        self.scene.lock().unwrap_or_else(PoisonError::into_inner)
    }

    pub fn size(&self) -> Option<Size<f64>> {
        *self.size.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Whether it is another.
    fn resize(&self, size: Option<Size<f64>>) -> bool {
        let mut known = self.size.lock().unwrap_or_else(PoisonError::into_inner);
        std::mem::replace(&mut *known, size) != size
    }

    pub fn join(&self, screen: Screen) {
        let mut scene = self.scene();
        scene.screens.push(screen);
        scene.hand_over();
    }

    pub fn leave(&self, screen: &Screen) {
        let mut scene = self.scene();
        let had = scene
            .screens
            .pop_if(|last| last.frames == screen.frames)
            .is_some();
        match had {
            true => scene.hand_over(),
            false => scene.screens.retain(|shown| shown.frames != screen.frames),
        }
    }

    /// The size, when it is another.
    fn show(&self, picture: Sample) -> Option<Size<f64>> {
        let size = picture.shown();
        let mut scene = self.scene();
        let sized = self.resize(size);
        if let Some(screen) = scene.screens.last() {
            picture.show(&screen.frames);
            if sized {
                screen.wake.try_send(Wake::Place).ok();
            }
        }
        scene.picture = Some(picture);
        size.filter(|_| sized)
    }

    /// Another source: the view keeps the last picture until the next one.
    fn clear(&self) {
        let mut scene = self.scene();
        scene.picture = None;
        self.resize(None);
    }
}

impl Scene {
    /// The last view has the picture from here on. Called under the lock, so no newer picture is shown before this one.
    fn hand_over(&self) {
        if let Some((picture, screen)) = self.picture.as_ref().zip(self.screens.last()) {
            picture.show(&screen.frames);
            screen.wake.try_send(Wake::Place).ok();
        }
    }
}

/// Where a source is. `Playing` and paused are the app's `playing`, and GStreamer's.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Phase {
    /// No source.
    Idle,
    /// The source did not play: `playing` set again tries it once more.
    Failed,
    Loading,
    Ready,
    /// Waits for the network.
    Buffering,
    Ended,
}

/// Which way up the picture goes to the view.
#[derive(Clone, Copy, PartialEq)]
enum Turn {
    /// As it was decoded.
    None,
    /// As the source says. GStreamer turns it in the app's memory, so only for sources that say so.
    Source,
}

/// A source's pipeline. Dropped, it stops.
struct Pipeline {
    play: Element,
    /// Tells its messages from a past one's.
    number: u32,
    /// Percent of GStreamer's buffer.
    filled: i32,
    kind: Kind,
}

#[derive(Clone, Copy, PartialEq)]
enum Kind {
    Stored,
    /// Never paused for its buffer, nor sought in.
    Live,
}

impl Drop for Pipeline {
    fn drop(&mut self) {
        // Waits for its threads, so no picture comes after.
        self.play.state(State::Null);
    }
}

struct Engine {
    event_sender: InlayEventSender,
    stage: Arc<Stage>,
    formats: Vec<DmabufFormat>,
    inbox: Weak<Sender<Change>>,
    props: VideoPlayerProps,
    phase: Phase,
    turn: Turn,
    pipeline: Option<Pipeline>,
    /// Pipelines made so far.
    count: u32,
    /// Where to go once the source has loaded.
    start: Option<Duration>,
}

pub fn run(
    event_sender: InlayEventSender,
    stage: Arc<Stage>,
    formats: Vec<DmabufFormat>,
    inbox: Weak<Sender<Change>>,
    changes: &Receiver<Change>,
) {
    let mut engine = Engine {
        event_sender,
        stage,
        formats,
        inbox,
        props: VideoPlayerProps::default(),
        phase: Phase::Idle,
        turn: Turn::None,
        pipeline: None,
        count: 0,
        start: None,
    };
    loop {
        let change = match engine.tick() {
            Some(every) => match changes.recv_timeout(every) {
                Err(RecvTimeoutError::Timeout) => {
                    engine.tell_time();
                    continue;
                }
                change => change.ok(),
            },
            None => changes.recv().ok(),
        };
        match change {
            None => return,
            Some(Change::Props(mask, props)) => engine.set(mask, *props),
            Some(Change::Seek(at)) => {
                // Below 0 is the start. NaN is nowhere (`max` would make it 0), and neither is what `try_from` refuses.
                if !at.is_nan()
                    && let Ok(at) = Duration::try_from_secs_f64(at.max(0.))
                {
                    engine.seek(at);
                }
            }
            Some(Change::Refused) => {
                if !engine.formats.is_empty() {
                    log::warn!("inlay-video: the compositor refused a picture; copying them");
                    engine.formats.clear();
                    engine.again();
                }
            }
            Some(Change::Heard(number, message)) => {
                let current = engine.pipeline.as_ref().map(|pipeline| pipeline.number);
                if current == Some(number) {
                    engine.heard(message);
                }
            }
        }
    }
}

impl Engine {
    /// The view keeps its placeholder.
    fn fail(&mut self, why: &str) {
        self.start = self.position().or(self.start);
        self.pipeline = None;
        self.phase = Phase::Failed;
        VideoPlayerEvent::PlaybackFailed(why.to_owned().into()).send_to_app(&self.event_sender);
        self.stop();
    }

    /// It stopped by itself: `playing` set again is then a change.
    fn stop(&mut self) {
        if std::mem::take(&mut self.props.playing) {
            VideoPlayerEvent::PlayingChangedBySystem(false).send_to_app(&self.event_sender);
        }
    }

    /// `Phase` × what the app is told.
    fn enter(&mut self, phase: Phase) {
        self.phase = phase;
        let status = match phase {
            Phase::Idle | Phase::Failed => return,
            Phase::Loading => PlaybackStatus::Loading,
            Phase::Ready => PlaybackStatus::Ready,
            Phase::Buffering => PlaybackStatus::Buffering,
            Phase::Ended => PlaybackStatus::Ended,
        };
        VideoPlayerEvent::PlaybackStatusChanged(status).send_to_app(&self.event_sender);
    }

    fn set(&mut self, mask: u64, mut props: VideoPlayerProps) {
        // It may have stopped by itself since: only the app's word starts it again.
        if mask & VideoPlayerProps::PLAYING == 0 {
            props.playing = self.props.playing;
        }
        self.props = props;
        if mask
            & (VideoPlayerProps::MEDIA_ADDRESS
                | VideoPlayerProps::HTTP_HEADERS
                | VideoPlayerProps::DRM)
            != 0
        {
            (self.start, self.turn) = (None, Turn::None);
            // Stopped first: its threads may still bring a picture.
            self.pipeline = None;
            self.stage.clear();
            return self.load();
        }
        if mask & (VideoPlayerProps::MUTED | VideoPlayerProps::VOLUME) != 0 {
            self.sound();
        }
        if mask & VideoPlayerProps::PLAYBACK_RATE != 0
            && let Some(at) = self.position()
        {
            self.seek(at);
            // To and from 0 is a pause.
            self.go();
        }
        if mask & VideoPlayerProps::PLAYING != 0 {
            match self.phase {
                // Played again after its end: from the start.
                Phase::Ended if self.props.playing => self.seek(self.first()),
                Phase::Failed if self.props.playing => self.load(),
                Phase::Idle
                | Phase::Failed
                | Phase::Loading
                | Phase::Ready
                | Phase::Buffering
                | Phase::Ended => self.go(),
            }
        }
    }

    /// Opens the source in a pipeline of its own.
    fn load(&mut self) {
        self.pipeline = None;
        self.phase = Phase::Idle;
        if self.props.media_address.is_empty() {
            return;
        }
        self.enter(Phase::Loading);
        match self.open() {
            Ok(pipeline) => {
                self.pipeline = Some(pipeline);
                self.sound();
                self.go();
            }
            Err(why) => self.fail(&why),
        }
    }

    /// The same source once more, where it was.
    fn again(&mut self) {
        self.start = self.position().or(self.start);
        self.load();
    }

    fn open(&mut self) -> Result<Pipeline, String> {
        if self.props.drm.is_some() {
            return Err("protected video does not play on Linux: it has no system DRM".into());
        }
        let play = Element::launch("playbin3")?;
        // `max-buffers` and `drop`: a view that is slow to take pictures must not hold up the sound.
        let sink = Element::launch("appsink max-buffers=2 drop=true enable-last-sample=false")?;
        let formats = match self.turn {
            Turn::None => &*self.formats,
            Turn::Source => {
                let flip = Element::launch("videoflip video-direction=auto")?;
                play.plug(c"video-filter", &flip);
                &[]
            }
        };
        sink.take(&gst::caps(formats));
        let (stage, event_sender) = (self.stage.clone(), self.event_sender.clone());
        sink.pictures(move |picture| {
            if let Some(Size { width, height }) = stage.show(picture) {
                VideoPlayerEvent::VideoSizeChanged(VideoSize { width, height })
                    .send_to_app(&event_sender);
            }
        });
        play.plug(c"video-sink", &sink);
        self.count += 1;
        let (number, inbox) = (self.count, self.inbox.clone());
        play.listen(move |message| {
            // Gone: the player is.
            if let Some(inbox) = inbox.upgrade() {
                inbox.send(Change::Heard(number, message)).ok();
            }
        });
        if !self.props.http_headers.is_empty() {
            let headers = self.props.http_headers.iter();
            play.headers(
                headers
                    .map(|header| (header.name.to_string(), header.value.to_string()))
                    .collect(),
            );
        }
        play.set(c"uri", Value::Text(&gst::uri(&self.props.media_address)?));
        Ok(Pipeline {
            play,
            number,
            filled: 100,
            kind: Kind::Stored,
        })
    }

    fn sound(&self) {
        if let Some(Pipeline { play, .. }) = &self.pipeline {
            play.set(c"volume", Value::Double(self.props.volume.clamp(0., 1.)));
            // After the volume: for some reason gstreamer unmutes when changing volume?
            play.set(c"mute", Value::Bool(self.props.muted));
        }
    }

    /// GStreamer has no speed 0.
    fn moving(&self) -> bool {
        self.props.playing && self.props.playback_rate != 0.
    }

    /// Plays or pauses, as the app and the source's phase want.
    fn go(&mut self) {
        let state = match self.phase {
            Phase::Ready | Phase::Ended if self.moving() => State::Playing,
            Phase::Idle
            | Phase::Failed
            | Phase::Loading
            | Phase::Ready
            | Phase::Buffering
            | Phase::Ended => State::Paused,
        };
        let Some(pipeline) = &mut self.pipeline else {
            return;
        };
        match pipeline.play.state(state) {
            // Its message says why.
            Moved::Failed | Moved::Async | Moved::Done => {}
            Moved::Live => {
                // It has no first picture until it plays, nor anything to wait for.
                pipeline.kind = Kind::Live;
                if self.phase == Phase::Loading {
                    self.enter(Phase::Ready);
                    self.go();
                }
            }
        }
    }

    fn position(&self) -> Option<Duration> {
        match self.phase {
            Phase::Idle | Phase::Failed | Phase::Loading => None,
            Phase::Ready | Phase::Buffering | Phase::Ended => {
                self.pipeline.as_ref()?.play.position()
            }
        }
    }

    /// Where playing starts over: at the end when it goes backwards.
    fn first(&self) -> Duration {
        match &self.pipeline {
            Some(pipeline) if self.props.playback_rate < 0. => {
                pipeline.play.duration().unwrap_or_default()
            }
            Some(_) | None => Duration::ZERO,
        }
    }

    /// Goes to `at`, and on at the app's speed.
    fn seek(&mut self, at: Duration) {
        match self.phase {
            Phase::Idle => return,
            Phase::Failed | Phase::Loading => return self.start = Some(at),
            Phase::Ready | Phase::Buffering | Phase::Ended => {}
        }
        let Some(pipeline) = &self.pipeline else {
            return;
        };
        let rate = match self.props.playback_rate {
            0. => 1.,
            rate => rate,
        };
        if pipeline.kind == Kind::Live || !pipeline.play.seek(at, rate) {
            return log::warn!("inlay-video: this source cannot go to {at:?} at speed {rate}");
        }
        if self.phase == Phase::Ended {
            self.enter(Phase::Ready);
            self.go();
        }
    }

    fn heard(&mut self, message: Message) {
        match message {
            Message::Failed(why) => self.fail(&why),
            Message::Ended if self.props.looping => self.seek(self.first()),
            Message::Ended => {
                self.enter(Phase::Ended);
                self.tell_time();
                self.stop();
            }
            Message::Settled => match self.phase {
                Phase::Loading => self.loaded(),
                // A seek while paused.
                Phase::Ready | Phase::Buffering | Phase::Ended => self.tell_time(),
                Phase::Idle | Phase::Failed => {}
            },
            Message::Buffering(filled) => {
                let Some(pipeline) = &mut self.pipeline else {
                    return;
                };
                pipeline.filled = filled;
                match (self.phase, pipeline.kind) {
                    (Phase::Ready, Kind::Stored) if filled < 100 => self.enter(Phase::Buffering),
                    (Phase::Buffering, _) if filled >= 100 => self.enter(Phase::Ready),
                    _ => return,
                }
                self.go();
            }
            Message::Turned(how) => {
                if how != "rotate-0" && self.turn == Turn::None {
                    self.turn = Turn::Source;
                    self.again();
                }
            }
        }
    }

    fn loaded(&mut self) {
        let filled = self
            .pipeline
            .as_ref()
            .is_none_or(|pipeline| pipeline.filled >= 100);
        self.enter(match filled {
            true => Phase::Ready,
            false => Phase::Buffering,
        });
        match self.start.take() {
            Some(at) => self.seek(at),
            // Its speed is a seek's.
            None if self.props.playback_rate != 1. => self.seek(self.first()),
            None => {}
        }
        self.tell_time();
        self.go();
    }

    /// How long to wait for a change before `time` is due.
    fn tick(&self) -> Option<Duration> {
        let every = self.props.seconds_between_time_updates;
        // A frame at the least; `try_from` also refuses a NaN.
        (self.phase == Phase::Ready && self.moving() && every > 0.)
            .then(|| Duration::try_from_secs_f64(every.max(1. / 60.)).ok())
            .flatten()
    }

    fn tell_time(&self) {
        let Some(Pipeline { play, .. }) = &self.pipeline else {
            return;
        };
        let at = play.position().unwrap_or_default().as_secs_f64();
        let duration = play.duration().unwrap_or_default().as_secs_f64();
        let buffered = play.buffered().map_or(at, |share| share * duration).max(at);
        let time = PlaybackTime {
            position_seconds: at,
            duration_seconds: duration,
            buffered_seconds: buffered,
        };
        VideoPlayerEvent::PlaybackTimeUpdated(time).send_to_app(&self.event_sender);
    }
}
