//! What Windows and Linux share. A player is a thread that owns the OS's engine and hears [`Order`]s, from the app and
//! from the engine's callbacks, in order; the app reads a [`Snapshot`] the thread keeps. Short sounds go to one output
//! thread, which opens the output at the first sound and closes it after a while of silence.

use std::sync::mpsc::{self, Receiver, RecvTimeoutError, Sender, SyncSender};
use std::sync::{Arc, Mutex, MutexGuard, OnceLock, PoisonError};
use std::time::{Duration, Instant};

use futures_channel::oneshot;
use parallax::gpui::{App, Task};

use crate::backend;
use crate::{AudioSource, Error, Events, PlayerEvent, PlayerOptions, PlayerState};

/// How often a playing player reads the engine's position.
const REFRESH: Duration = Duration::from_millis(200);
/// How long the output stays open with nothing to play.
const IDLE: Duration = Duration::from_secs(5);

/// What a player's thread hears.
pub(crate) enum Order {
    Play,
    Pause,
    Stop,
    Seek(Duration),
    Volume(f32),
    Speed(f32),
    Looping(bool),
    Heard(Heard),
    End,
}

/// What an engine's callbacks say.
pub(crate) enum Heard {
    Loaded,
    Ended,
    /// Waits for the network, or no longer does.
    Stalled(bool),
    /// The position or the duration changed.
    #[cfg_attr(
        target_os = "linux",
        expect(dead_code, reason = "GStreamer says `Loaded` again instead")
    )]
    Moved,
    Failed(Error),
}

/// The OS's player of one source. Made, used and dropped on the player's thread.
pub(crate) trait Engine: Sized + 'static {
    /// The engine stays paused while its buffer fills only if told to.
    const PAUSES_TO_BUFFER: bool;

    /// Opens the source and starts loading it, paused. Its callbacks send to `orders`.
    fn open(source: AudioSource, orders: Sender<Order>) -> Result<Self, Error>;
    fn run(&mut self, playing: bool) -> Result<(), Error>;
    fn seek(&mut self, to: Duration) -> Result<(), Error>;
    fn set_speed(&mut self, speed: f32) -> Result<(), Error>;
    fn set_volume(&mut self, volume: f32) -> Result<(), Error>;
    fn position(&self) -> Option<Duration>;
    fn duration(&self) -> Option<Duration>;
}

/// What the app reads of a player.
struct Snapshot {
    state: PlayerState,
    failed: Option<Error>,
    /// The position at `at`.
    position: Duration,
    at: Instant,
    speed: f32,
    duration: Option<Duration>,
}

fn lock(snapshot: &Mutex<Snapshot>) -> MutexGuard<'_, Snapshot> {
    // Plain values: what a panic left is still whole.
    snapshot.lock().unwrap_or_else(PoisonError::into_inner)
}

/// The main thread's end of a player.
pub(crate) struct Player {
    orders: Sender<Order>,
    now: Arc<Mutex<Snapshot>>,
}

impl Drop for Player {
    fn drop(&mut self) {
        // The engine's callbacks hold senders too, so the channel never closes by itself. Failing: the thread is gone.
        self.orders.send(Order::End).ok();
    }
}

impl Player {
    pub(crate) fn open(
        source: AudioSource,
        _: PlayerOptions,
        events: Events,
        cx: &mut App,
    ) -> Task<Result<Self, Error>> {
        let (orders, inbox) = mpsc::channel();
        let (opened, opening) = oneshot::channel();
        let now = Arc::new(Mutex::new(Snapshot {
            state: PlayerState::Loading,
            failed: None,
            position: Duration::ZERO,
            at: Instant::now(),
            speed: 1.0,
            duration: None,
        }));
        let (shared, callbacks) = (now.clone(), orders.clone());
        let spawned = std::thread::Builder::new()
            .name("parallax-audio-player".into())
            .spawn(move || match backend::Engine::open(source, callbacks) {
                // Nobody waits: the player was dropped, and its `End` is in the inbox.
                Ok(engine) => {
                    opened.send(Ok(())).ok();
                    Thread::new(engine, events, shared).run(&inbox);
                }
                Err(error) => {
                    opened.send(Err(error)).ok();
                }
            });
        // Made before the wait, so that dropping the task ends the thread.
        let player = Self { orders, now };
        cx.background_executor().spawn(async move {
            spawned.map_err(|error| Error::Os(error.to_string()))?;
            opening
                .await
                .map_err(|_| Error::Os("the player's thread ended".into()))??;
            Ok(player)
        })
    }

    fn send(&self, order: Order) -> Result<(), Error> {
        if let Some(error) = &lock(&self.now).failed {
            return Err(error.clone());
        }
        self.orders
            .send(order)
            .map_err(|_| Error::Os("the player's thread ended".into()))
    }

    pub(crate) fn play(&self) -> Result<(), Error> {
        self.send(Order::Play)
    }

    pub(crate) fn pause(&self) -> Result<(), Error> {
        self.send(Order::Pause)
    }

    pub(crate) fn stop(&self) -> Result<(), Error> {
        self.send(Order::Stop)
    }

    pub(crate) fn seek(&self, to: Duration) -> Result<(), Error> {
        self.send(Order::Seek(to))
    }

    pub(crate) fn set_volume(&self, volume: f32) -> Result<(), Error> {
        self.send(Order::Volume(volume))
    }

    pub(crate) fn set_speed(&self, speed: f32) -> Result<(), Error> {
        self.send(Order::Speed(speed))
    }

    pub(crate) fn set_looping(&self, looping: bool) -> Result<(), Error> {
        self.send(Order::Looping(looping))
    }

    pub(crate) fn position(&self) -> Duration {
        let now = lock(&self.now);
        let position = match now.state {
            PlayerState::Playing => now.position + now.at.elapsed().mul_f32(now.speed),
            _ => now.position,
        };
        now.duration
            .map_or(position, |duration| position.min(duration))
    }

    pub(crate) fn duration(&self) -> Option<Duration> {
        lock(&self.now).duration
    }

    pub(crate) fn state(&self) -> PlayerState {
        lock(&self.now).state
    }
}

#[derive(Clone, Copy, PartialEq)]
enum Load {
    Loading,
    Loaded,
    Ended,
    Failed,
}

/// What the app asked for. `Start`: not played yet, or stopped.
#[derive(Clone, Copy, PartialEq)]
enum Want {
    Start,
    Play,
    Pause,
}

struct Thread<E> {
    engine: E,
    events: Events,
    now: Arc<Mutex<Snapshot>>,
    load: Load,
    want: Want,
    stalled: bool,
    looping: bool,
    speed: f32,
    /// A seek asked for before the source had loaded.
    pending: Option<Duration>,
}

impl<E: Engine> Thread<E> {
    fn new(engine: E, events: Events, now: Arc<Mutex<Snapshot>>) -> Self {
        Self {
            engine,
            events,
            now,
            load: Load::Loading,
            want: Want::Start,
            stalled: false,
            looping: false,
            speed: 1.0,
            pending: None,
        }
    }

    fn state(&self) -> PlayerState {
        match (self.load, self.want) {
            (Load::Failed, _) => PlayerState::Failed,
            (Load::Loading, _) => PlayerState::Loading,
            (Load::Ended, _) => PlayerState::Ended,
            (Load::Loaded, Want::Start) => PlayerState::Ready,
            (Load::Loaded, Want::Pause) => PlayerState::Paused,
            (Load::Loaded, Want::Play) if self.stalled => PlayerState::Buffering,
            (Load::Loaded, Want::Play) => PlayerState::Playing,
        }
    }

    fn run(mut self, inbox: &Receiver<Order>) {
        self.say(PlayerEvent::StateChanged(PlayerState::Loading));
        loop {
            let order = match self.state() {
                PlayerState::Playing => match inbox.recv_timeout(REFRESH) {
                    Ok(order) => Some(order),
                    Err(RecvTimeoutError::Timeout) => None,
                    Err(RecvTimeoutError::Disconnected) => return,
                },
                _ => match inbox.recv() {
                    Ok(order) => Some(order),
                    Err(_) => return,
                },
            };
            let mut moved_to = None;
            match order {
                Some(Order::End) => return,
                Some(order) => {
                    if let Order::Seek(to) = order {
                        moved_to = Some(to);
                    } else if matches!(order, Order::Stop) {
                        moved_to = Some(Duration::ZERO);
                    }
                    if let Err(error) = self.hear(order) {
                        log::warn!("audio-playback: {error}");
                    }
                }
                None => {}
            }
            self.refresh(moved_to);
        }
    }

    fn hear(&mut self, order: Order) -> Result<(), Error> {
        // A failed player does nothing more.
        if self.load == Load::Failed {
            return Ok(());
        }
        match order {
            Order::Play => {
                self.want = Want::Play;
                if self.load == Load::Ended {
                    self.load = Load::Loaded;
                    self.engine.seek(Duration::ZERO)?;
                }
                self.apply()
            }
            Order::Pause => {
                if self.want == Want::Play {
                    self.want = Want::Pause;
                }
                self.apply()
            }
            Order::Stop => {
                self.want = Want::Start;
                self.pending = None;
                if self.load == Load::Loading {
                    return Ok(());
                }
                self.load = Load::Loaded;
                self.apply()?;
                self.engine.seek(Duration::ZERO)
            }
            Order::Seek(to) => match self.load {
                Load::Loading => {
                    self.pending = Some(to);
                    Ok(())
                }
                Load::Ended => {
                    (self.load, self.want) = (Load::Loaded, Want::Pause);
                    self.engine.seek(to)
                }
                Load::Loaded | Load::Failed => self.engine.seek(to),
            },
            Order::Volume(volume) => self.engine.set_volume(volume),
            Order::Speed(speed) => {
                self.speed = speed;
                match self.load {
                    Load::Loading => Ok(()),
                    _ => self.engine.set_speed(speed),
                }
            }
            Order::Looping(looping) => {
                self.looping = looping;
                Ok(())
            }
            Order::Heard(heard) => self.heard(heard),
            Order::End => Ok(()),
        }
    }

    fn heard(&mut self, heard: Heard) -> Result<(), Error> {
        match heard {
            Heard::Loaded if self.load == Load::Loading => {
                self.load = Load::Loaded;
                if self.speed != 1.0 {
                    self.engine.set_speed(self.speed)?;
                }
                if let Some(to) = self.pending.take() {
                    self.engine.seek(to)?;
                }
                self.apply()
            }
            Heard::Loaded | Heard::Moved => Ok(()),
            Heard::Ended if self.looping => {
                self.engine.seek(Duration::ZERO)?;
                self.apply()
            }
            Heard::Ended => {
                (self.load, self.want) = (Load::Ended, Want::Pause);
                self.engine.run(false)
            }
            Heard::Stalled(stalled) => {
                self.stalled = stalled;
                self.apply()
            }
            Heard::Failed(error) => {
                self.load = Load::Failed;
                lock(&self.now).failed = Some(error.clone());
                self.say(PlayerEvent::Failed(error));
                self.engine.run(false)
            }
        }
    }

    fn apply(&mut self) -> Result<(), Error> {
        if self.load != Load::Loaded {
            return Ok(());
        }
        let waits = E::PAUSES_TO_BUFFER && self.stalled;
        self.engine.run(self.want == Want::Play && !waits)
    }

    /// Brings the snapshot up to date and tells what changed. `moved_to`: where the app just sent it, which the engine
    /// may not say yet.
    fn refresh(&mut self, moved_to: Option<Duration>) {
        let loaded = matches!(self.load, Load::Loaded | Load::Ended);
        let duration = loaded.then(|| self.engine.duration()).flatten();
        let position = moved_to.or_else(|| match self.load {
            Load::Loaded => self.engine.position(),
            Load::Ended => duration,
            Load::Loading | Load::Failed => None,
        });
        let state = self.state();
        let (was, known) = {
            let mut now = lock(&self.now);
            // Without the engine's word, the position goes on from what was last read.
            let elapsed = match now.state {
                PlayerState::Playing => now.at.elapsed().mul_f32(now.speed),
                _ => Duration::ZERO,
            };
            now.position = position.unwrap_or(now.position + elapsed);
            now.at = Instant::now();
            now.speed = self.speed;
            let known = now.duration;
            now.duration = duration.or(known);
            (std::mem::replace(&mut now.state, state), known)
        };
        if let Some(duration) = duration.filter(|_| known.is_none()) {
            self.say(PlayerEvent::DurationKnown(duration));
        }
        if was != state {
            self.say(PlayerEvent::StateChanged(state));
        }
    }

    fn say(&self, event: PlayerEvent) {
        // Closed: the player is being dropped.
        self.events.unbounded_send(event).ok();
    }
}

/// A short sound's samples: `f32`, interleaved.
pub(crate) struct Pcm {
    pub samples: Vec<f32>,
    pub rate: u32,
    pub channels: u16,
}

/// The most short sounds at once; the oldest goes.
pub(crate) const VOICES: usize = 32;

/// The one output for short sounds. Made, used and dropped on the output's thread.
pub(crate) trait Output: Sized + 'static {
    /// How often it is pumped.
    const TICK: Duration;

    fn open() -> Result<Self, Error>;
    fn play(&mut self, sound: Arc<Pcm>, volume: f32) -> Result<(), Error>;
    /// Keeps it fed. Whether a sound still plays.
    fn pump(&mut self) -> Result<bool, Error>;
}

struct Shot {
    sound: Arc<Pcm>,
    volume: f32,
    done: SyncSender<Result<(), Error>>,
}

#[derive(Clone)]
pub(crate) struct Short(Arc<Pcm>);

impl Short {
    pub(crate) fn load(bytes: Arc<[u8]>, cx: &mut App) -> Task<Result<Self, Error>> {
        cx.background_executor()
            .spawn(async move { backend::decode(&bytes).map(|sound| Self(Arc::new(sound))) })
    }

    /// Waits for the output's answer: a moment, and the first time as long as opening the output takes.
    pub(crate) fn play(&self, volume: f32) -> Result<(), Error> {
        /// One for the process, as the output is.
        static SHOTS: OnceLock<Sender<Shot>> = OnceLock::new();
        let shots = SHOTS.get_or_init(|| {
            let (shots, inbox) = mpsc::channel();
            let spawned = std::thread::Builder::new()
                .name("parallax-audio-output".into())
                .spawn(move || output::<backend::Output>(&inbox));
            if let Err(error) = spawned {
                log::error!("audio-playback: no output thread: {error}");
            }
            shots
        });
        let (done, answer) = mpsc::sync_channel(1);
        let shot = Shot {
            sound: self.0.clone(),
            volume,
            done,
        };
        let gone = || Error::Os("the output's thread ended".into());
        shots.send(shot).map_err(|_| gone())?;
        answer.recv().map_err(|_| gone())?
    }
}

fn output<O: Output>(inbox: &Receiver<Shot>) {
    // The open output, and when it last had something to play.
    let mut open: Option<(O, Instant)> = None;
    loop {
        let shot = match open {
            None => match inbox.recv() {
                Ok(shot) => Some(shot),
                Err(_) => return,
            },
            Some(_) => match inbox.recv_timeout(O::TICK) {
                Ok(shot) => Some(shot),
                Err(RecvTimeoutError::Timeout) => None,
                Err(RecvTimeoutError::Disconnected) => return,
            },
        };
        if let Some(Shot {
            sound,
            volume,
            done,
        }) = shot
        {
            let opened = match open.take() {
                Some((output, _)) => Ok(output),
                None => O::open(),
            };
            let played = opened.and_then(|mut output| {
                // One that refuses a sound is closed; the next sound opens another.
                output.play(sound, volume)?;
                open = Some((output, Instant::now()));
                Ok(())
            });
            done.send(played).ok();
        }
        if let Some((output, heard)) = &mut open {
            match output.pump() {
                Ok(true) => *heard = Instant::now(),
                Ok(false) if heard.elapsed() < IDLE => {}
                Ok(false) => open = None,
                Err(error) => {
                    log::warn!("audio-playback: the output stopped: {error}");
                    open = None;
                }
            }
        }
    }
}
